//! The command palette over the window (docs/design/finding-things.md,
//! G6): ⌘K, one field over the menu's commands, the open repositories,
//! the shown repository's branches and its recent commits. The matching
//! is `crate::palette`'s, over what the window already holds; the card is
//! `ui::controls::palette`.

use nsh_base::{CommandItem, theme};
use nsh_core::prelude::*;

use crate::actions::CommitAction;
use crate::commands::{self, Command, Item};
use crate::keymap::{self, CommandId};
use crate::palette::{self, Entry, Heading, Kind};
use crate::prefs::{Prefs, prefs};
use crate::ui::controls::{PaletteGlyph, PaletteRow, PaletteRows, palette as palette_card};
use crate::ui::icons::Icon;
use crate::ui::theme::zpx;
use crate::ui::theme::{self as t, motion};
use crate::workspace::{Workspace, workspace};

/// Whether the palette is open: a global, so the menu bar's ⌘K reaches it
/// from a listener.
#[derive(Clone, Default, PartialEq)]
pub struct PaletteShown {
    pub open: bool,
}

/// ⌘K: opens the palette, or closes it.
pub fn toggle() {
    global::<PaletteShown>().update(|p| p.open = !p.open);
}

fn close() {
    global::<PaletteShown>().update(|p| p.open = false);
}

/// Whether the palette is open (tracked).
pub fn is_open() -> bool {
    global::<PaletteShown>().with(|p| p.open)
}

/// The element the keyboard was on when the palette opened: the history
/// list, the diff's Back, the search field record themselves as they take
/// it, and it goes back there as the palette closes.
#[derive(Clone, Copy)]
pub struct LastFocus(pub Stored<Option<ElementRef>>);

/// Records `at` as the place the keyboard returns to.
pub fn remember_focus(at: ElementRef) {
    if let Some(LastFocus(last)) = use_context::<LastFocus>() {
        at.on_focus_in(move || {
            last.replace(Some(at));
        });
    }
}

/// What choosing an entry does.
#[derive(Clone, Debug)]
enum Act {
    Command(Command),
    Tab(u64),
    /// A local branch, or a remote one (checked out as its local branch,
    /// made when missing).
    Branch {
        name: String,
        remote: bool,
        target: String,
    },
    Commit(String),
    /// Search the history for the query (the HISTORY row), or a sha.
    Search(String),
}

/// An entry and what its row shows.
struct Built {
    entries: Vec<Entry>,
    acts: Vec<Act>,
    rows: Vec<PaletteRow>,
    enabled: Vec<bool>,
    shortcuts: Vec<Option<String>>,
    /// ⌘F as hints show it, for the HISTORY row.
    history_key: SharedString,
}

/// The palette's entries, read once as it opens from what the window
/// holds: the menu bar's items (its labels, shortcuts and enabled states,
/// the palette's own item left out), the tabs, and the shown repository's
/// branches and first page of commits.
fn build(ws: Workspace, prefs: Prefs) -> Built {
    let mut b = Built {
        entries: Vec::new(),
        acts: Vec::new(),
        rows: Vec::new(),
        enabled: Vec::new(),
        shortcuts: Vec::new(),
        history_key: crate::prefs::shortcut_label(CommandId::SearchHistory).unwrap_or_default().into(),
    };
    let state = super::menu_bar::state(ws, prefs);
    for menu in commands::menu_bar(&state) {
        for item in menu.items {
            let Item::Action { label, command, enabled, .. } = item else { continue };
            if command == Command::Palette {
                continue;
            }
            // The keymap's first key, as the palette shows it (a key with no
            // Command or Control too, which the menu leaves to the window).
            let key = commands::id_of(command).and_then(|id| prefs.keymap.with_untracked(|k| k.first(id)));
            let shortcut = key.and_then(keymap::Chord::single).map(keymap::binding);
            b.entries.push(Entry {
                id: format!("command:{command:?}"),
                kind: Some(Kind::Command),
                label,
                keywords: vec![menu.title.to_owned()],
                sha: None,
            });
            b.acts.push(Act::Command(command));
            b.rows.push(PaletteRow {
                detail: menu.title.into(),
                trailing: key.map(keymap::chord_label).unwrap_or_default().into(),
                ..PaletteRow::default()
            });
            b.enabled.push(enabled);
            b.shortcuts.push(shortcut);
        }
    }
    let active = ws.active.get_untracked();
    for (n, repo) in ws.repos.get_untracked().into_iter().enumerate() {
        let name = repo.store.dir.with(|d| d.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
        let shown = Some(repo.id) == active && !prefs.shown.get_untracked();
        let branch = untracked(|| repo.store.head_name()).to_string();
        let detail = match (branch.is_empty(), shown) {
            (_, true) => "shown".to_owned(),
            (true, false) => String::new(),
            (false, false) => format!("on {branch}"),
        };
        b.entries.push(Entry {
            id: format!("tab:{}", repo.store.dir.with(|d| d.display().to_string())),
            kind: Some(Kind::Repository),
            label: name.clone(),
            ..Entry::default()
        });
        b.acts.push(Act::Tab(repo.id));
        b.rows.push(PaletteRow {
            glyph: PaletteGlyph::Monogram(name, prefs.accent_for(repo.store)),
            detail: detail.into(),
            trailing: CommandId::tab(n)
                .and_then(|id| prefs.keymap.with_untracked(|k| k.first(id)))
                .map(keymap::chord_label)
                .unwrap_or_default()
                .into(),
            verb: "Show".into(),
            ..PaletteRow::default()
        });
        b.enabled.push(true);
        b.shortcuts.push(None);
    }
    let Some(store) = ws.current().map(|r| r.store) else { return b };
    let busy = store.busy.get_untracked() || !store.loaded.get_untracked();
    let waits = store.operation_untracked().map(|o| format!(" · finish or abort the {} first", o.noun()));
    let free = !busy && waits.is_none();
    // The newest page only: the palette lists no more commits than that.
    let (local, remote, commits) = store.snapshot.with_untracked(|s| {
        (s.local.clone(), s.remote.clone(), s.commits.iter().take(crate::git::HISTORY_PAGE).cloned().collect::<Vec<_>>())
    });
    for r in &local {
        let lane = r.track.lane().0;
        let mut detail = if r.is_head { "current".to_owned() } else { lane };
        if let Some(w) = &waits {
            detail.push_str(w);
        }
        b.entries.push(Entry { id: format!("branch:{}", r.name), kind: Some(Kind::Branch), label: r.name.clone(), ..Entry::default() });
        b.acts.push(Act::Branch { name: r.name.clone(), remote: false, target: r.target.clone() });
        b.rows.push(PaletteRow {
            glyph: PaletteGlyph::Icon(Icon::Branch),
            detail: detail.into(),
            verb: "Check out".into(),
            ..PaletteRow::default()
        });
        b.enabled.push(free && !r.is_head);
        b.shortcuts.push(None);
    }
    for r in &remote {
        if r.name.ends_with("/HEAD") {
            continue;
        }
        let remote_name = r.name.split('/').next().unwrap_or_default().to_owned();
        let mut detail = remote_name;
        if let Some(w) = &waits {
            detail.push_str(w);
        }
        b.entries.push(Entry { id: format!("remote:{}", r.name), kind: Some(Kind::Branch), label: r.name.clone(), ..Entry::default() });
        b.acts.push(Act::Branch { name: r.name.clone(), remote: true, target: r.target.clone() });
        b.rows.push(PaletteRow {
            glyph: PaletteGlyph::Icon(Icon::Cloud),
            detail: detail.into(),
            verb: "Check out".into(),
            ..PaletteRow::default()
        });
        b.enabled.push(free);
        b.shortcuts.push(None);
    }
    for c in &commits {
        b.entries.push(Entry {
            id: format!("commit:{}", c.id),
            kind: Some(Kind::Commit),
            label: c.summary.clone(),
            sha: Some(c.id.clone()),
            ..Entry::default()
        });
        b.acts.push(Act::Commit(c.id.clone()));
        b.rows.push(PaletteRow {
            glyph: PaletteGlyph::Icon(Icon::Commit),
            sha: Some(c.short_id().to_owned().into()),
            detail: format!("· {}", crate::git::date(c.time)).into(),
            verb: "Select".into(),
            ..PaletteRow::default()
        });
        b.enabled.push(true);
        b.shortcuts.push(None);
    }
    b
}

/// The rows a query shows: the groups' items (a RECENT item's id is its
/// entry's, prefixed `recent:` so ids stay unique), the HISTORY row last,
/// and each row's side table entry with its lit ranges; and whether
/// nothing matched (only the `history:` row shows, under the empty line).
fn rows_for(query: &str, built: &Built, recents: &[String]) -> (Vec<CommandItem>, PaletteRows, Vec<(SharedString, Act)>, bool) {
    let mut items = Vec::new();
    let mut table = std::collections::HashMap::new();
    let mut acts = Vec::new();
    let groups = palette::results(query, &built.entries, recents);
    let no_hits = groups.iter().all(|g| g.hits.is_empty());
    for g in &groups {
        let heading: SharedString = g.heading.eyebrow().into();
        for hit in &g.hits {
            let e = &built.entries[hit.entry];
            let id: SharedString = if g.heading == Heading::Recent { format!("recent:{}", e.id).into() } else { e.id.clone().into() };
            let mut item = CommandItem::new(id.clone(), e.label.clone()).group(heading.clone()).disabled(!built.enabled[hit.entry]);
            if let Some(keys) = &built.shortcuts[hit.entry] {
                item = item.shortcut(keys.clone());
            }
            items.push(item);
            table.insert(id.clone(), PaletteRow { ranges: hit.ranges.clone(), ..built.rows[hit.entry].clone() });
            acts.push((id, built.acts[hit.entry].clone()));
        }
    }
    let q = query.trim();
    if !q.is_empty() {
        let id: SharedString = "history:".into();
        let has_repo = built.acts.iter().any(|a| matches!(a, Act::Commit(_) | Act::Branch { .. }));
        items.push(CommandItem::new(id.clone(), format!("Search history for “{q}”")).group("HISTORY").disabled(!has_repo));
        table.insert(
            id.clone(),
            PaletteRow {
                glyph: PaletteGlyph::Icon(Icon::Search),
                trailing: built.history_key.clone(),
                verb: "Search".into(),
                ..PaletteRow::default()
            },
        );
        acts.push((id, Act::Search(q.to_owned())));
    }
    (items, PaletteRows(std::rc::Rc::new(table)), acts, no_hits && !query.trim().is_empty())
}

/// Carries out `act`; `id` is remembered among the recents.
fn run(ws: Workspace, prefs: Prefs, act: Act) {
    let store = ws.current().map(|r| r.store);
    match act {
        Act::Command(command) => super::menu_bar::run(ws, prefs, command),
        Act::Tab(id) => {
            prefs.leave();
            ws.show(id);
        }
        Act::Branch { name, remote, target } => {
            let Some(store) = store else { return };
            prefs.leave();
            let action = if remote {
                let local = name.split_once('/').map_or(name.as_str(), |(_, b)| b).to_owned();
                if store.snapshot.with_untracked(|s| s.local.iter().any(|r| r.name == local)) {
                    CommitAction::CheckoutBranch(local)
                } else {
                    CommitAction::CheckoutTracking(name.clone())
                }
            } else {
                CommitAction::CheckoutBranch(name.clone())
            };
            super::commit_menu::checkout(store, target, name, action);
        }
        Act::Commit(id) => {
            let Some(store) = store else { return };
            prefs.leave();
            store.leave_file();
            // A search that does not list it lets go first.
            if store.row_of(&id).is_none() {
                store.close_search();
            }
            store.select_and_reveal(&id);
            store.focus().history.set(true);
        }
        Act::Search(text) => {
            let Some(store) = store else { return };
            prefs.leave();
            store.leave_file();
            store.search_for(text);
        }
    }
}

/// The palette's layer over the whole window, rail included: the scrim
/// (`background` at 0.55, as the dialog's) and the card hanging 76 pt from
/// the window's top. It drops 8 pt into place from 0.97 while the scrim
/// fades, and leaves faster; with reduced motion, at once. ⌘K does nothing
/// while a dialog is open (the menu item is disabled then).
pub fn palette_layer() -> impl IntoElement {
    let ws = workspace();
    let prefs = prefs();
    let last = LastFocus(stored(None));
    provide_context(last);
    let shown = computed(is_open);
    // A layer stays while its exit plays.
    let showing = signal(false);
    let scrim = motion();
    let card = motion();
    let leaving = stored(false);
    effect(move || {
        if shown.get() {
            leaving.replace(false);
            showing.set(true);
            if reduce_motion() {
                return;
            }
            scrim.play(motion::enter(motion::FAST, Easing::EaseOut, &[(MotionChannel::Opacity, 0.0)]));
            card.value(MotionChannel::Opacity).set(0.0);
            card.play(motion::enter(
                motion::BASE,
                Easing::EaseOut,
                &[(MotionChannel::Opacity, 0.0), (MotionChannel::Scale, motion::ENTER), (MotionChannel::TranslateY, -motion::slide())],
            ));
        } else if untracked(|| showing.get()) {
            // The keyboard goes back where it was.
            if let Some(at) = last.0.with(|l| *l) {
                at.focus();
            }
            if reduce_motion() {
                showing.set(false);
                return;
            }
            leaving.replace(true);
            spawn(async move {
                scrim.play(motion::exit(motion::FAST, Easing::EaseIn, &[(MotionChannel::Opacity, 0.0)]));
                card.play(motion::exit(
                    motion::FAST,
                    Easing::EaseIn,
                    &[(MotionChannel::Opacity, 0.0), (MotionChannel::Scale, motion::ENTER)],
                ))
                .await;
                if leaving.replace(false) && !is_open() {
                    showing.set(false);
                }
            });
        }
    });
    when(
        move || showing.get(),
        move || {
            // Debug builds open a scene's palette with its query typed.
            #[cfg(debug_assertions)]
            let query = signal(super::scene::palette_query());
            #[cfg(not(debug_assertions))]
            let query = signal(String::new());
            let built = std::rc::Rc::new(untracked(|| build(ws, prefs)));
            let recents = prefs.palette_recent;
            let answer = {
                let built = built.clone();
                computed(move || {
                    let q = query.get();
                    let r = recents.get();
                    let (items, rows, acts, none) = rows_for(&q, &built, &r);
                    Answered(std::rc::Rc::new((items, rows, acts, none)))
                })
            };
            let items = computed(move || answer.with(|a| a.0.0.clone()));
            let rows = signal(PaletteRows::default());
            effect(move || {
                let table = answer.with(|a| a.0.1.clone());
                rows.set(table);
            });
            let choose = move |id: SharedString| {
                let act = answer.with_untracked(|a| a.0.2.iter().find(|(i, _)| *i == id).map(|(_, act)| act.clone()));
                let Some(act) = act else { return };
                let entry = id.strip_prefix("recent:").unwrap_or(&id).to_owned();
                if !entry.ends_with(':') {
                    prefs.palette_recent.update(|r| *r = palette::remember(r, &entry));
                }
                // The command runs at once, not after the exit.
                close();
                run(ws, prefs, act);
            };
            let none = computed(move || answer.with(|a| a.0.3));
            let empty = move || none.get().then(|| SharedString::from(format!("No matches for “{}”", query.get().trim())));
            let width = move || (window().width.0 - t::zf(48.0)).clamp(0.0, t::zf(t::PALETTE_W));
            let max_h =
                move || (window().height.0 - t::zf(t::PALETTE_TOP) - t::zf(48.0)).clamp(t::zf(t::PALETTE_FIELD_H), t::zf(t::PALETTE_MAX_H));
            view()
                .absolute()
                .top(px(0.0))
                .bottom(px(0.0))
                .left(px(0.0))
                .right(px(0.0))
                .items_center()
                .pointer_events(move || if leaving.with(|l| *l) || !shown.get() { PointerEvents::None } else { PointerEvents::Auto })
                .child(
                    view()
                        .absolute()
                        .top(px(0.0))
                        .bottom(px(0.0))
                        .left(px(0.0))
                        .right(px(0.0))
                        .bg(move || theme().background.opacity(0.55))
                        .bind_motion(&scrim)
                        .accessibility_elements_hidden(true)
                        .on_press(close),
                )
                .child(view().h(zpx(t::PALETTE_TOP)).flex_shrink_0())
                .child(
                    view()
                        .bind_motion(&card)
                        .accessibility_elements_hidden(move || !shown.get())
                        .child(palette_card(query, items, rows, width, max_h, empty, choose, close)),
                )
        },
    )
}

/// What a query shows: the rows, their side table, what each does and
/// whether nothing matched.
type Answer = (Vec<CommandItem>, PaletteRows, Vec<(SharedString, Act)>, bool);

/// A query's answer, compared by identity.
#[derive(Clone)]
struct Answered(std::rc::Rc<Answer>);

impl PartialEq for Answered {
    fn eq(&self, other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &other.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn built() -> Built {
        let mut b = Built {
            entries: Vec::new(),
            acts: Vec::new(),
            rows: Vec::new(),
            enabled: Vec::new(),
            shortcuts: Vec::new(),
            history_key: "⌘F".into(),
        };
        for (id, label, kind, enabled) in [
            ("command:Fetch", "Fetch", Kind::Command, true),
            ("command:PopStash", "Pop Stash", Kind::Command, false),
            ("branch:feature/login", "feature/login", Kind::Branch, true),
        ] {
            b.entries.push(Entry { id: id.into(), kind: Some(kind), label: label.into(), ..Entry::default() });
            b.acts.push(Act::Command(Command::Fetch));
            b.rows.push(PaletteRow::default());
            b.enabled.push(enabled);
            b.shortcuts.push(None);
        }
        b
    }

    #[test]
    fn the_history_row_is_last_and_recents_keep_unique_ids() {
        let b = built();
        let (items, rows, _, none) = rows_for("fe", &b, &[]);
        assert_eq!(items.last().map(|i| i.id.as_ref()), Some("history:"));
        assert!(rows.0.contains_key("history:"));
        assert!(!none);
        let (items, _, _, none) = rows_for("", &b, &["command:Fetch".into()]);
        assert!(!none, "an empty query is not a miss");
        assert_eq!(items[0].id.as_ref(), "recent:command:Fetch");
        assert!(items.iter().any(|i| i.id.as_ref() == "command:Fetch"));
        assert!(!items.iter().any(|i| i.id.as_ref() == "history:"), "no HISTORY row for an empty query");
        // A disabled command stays listed, disabled.
        let (items, _, _, _) = rows_for("pop", &b, &[]);
        assert!(items.iter().any(|i| i.label.as_ref() == "Pop Stash" && i.disabled));
        // Nothing matches: only the HISTORY row, under the empty line.
        let (items, _, _, none) = rows_for("zzqx", &b, &[]);
        assert!(none);
        assert_eq!(items.iter().map(|i| i.id.as_ref()).collect::<Vec<_>>(), ["history:"]);
    }
}
