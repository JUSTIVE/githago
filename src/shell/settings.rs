//! The Settings page (docs/design/settings.md): a list of its pages on
//! the leading side (Appearance, Repositories, Git, GitHub) and the chosen
//! page beside it, one at a time, over the content area right of the rail.
//! Every change applies at once and is saved; Escape, ⌘W, Close settings
//! or a tab press leave.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::time::Duration;

use nsh_base::theme;
use nsh_core::prelude::*;

use crate::git::PullStrategy;
use crate::github::SignIn;
use crate::keymap::CommandId;
use crate::prefs::{Prefs, prefs};
use crate::settings::{AUTO_FETCH_MINUTES, Appearance, AuthorDisplay, GraphColors, Page};
use crate::store::Load;
use crate::ui::controls::{
    Size, Tone, Variant, after_delay, avatar, button, choice, command_line, glide, page_list, radio, remote_row, repository_row, setting,
    setting_bound, settings_page as page, swatch, swatch_auto, swatch_custom, switch, tool_button, with_hint,
};
use crate::ui::icons::{Icon, icon};
use crate::ui::theme::zpx;
use crate::ui::theme::{self as t, motion, typography::Type, zoom};
use crate::workspace::{Repo, Workspace, workspace};

/// The list's width, beside the page.
const PAGES_W: f32 = 200.0;

/// A page's glyph in the list.
fn glyph(page: Page) -> Icon {
    match page {
        Page::Appearance => Icon::Sun,
        Page::Repositories => Icon::Folder,
        Page::Git => Icon::Branch,
        Page::GitHub => Icon::Github,
        Page::Shortcuts => Icon::Keyboard,
    }
}

/// The page. It opens on the page last shown, and each time it is opened
/// (⌘, again included) the list's row of that page takes the keyboard:
/// ↑ and ↓ move between pages, Tab goes into the page.
pub fn settings_page() -> impl IntoElement {
    let prefs = prefs();
    let ws = workspace();
    // Settings' own dialog (Add remote), over the page: the shown
    // repository's, whose layer under Settings stands down meanwhile.
    let prompt_moves = super::prompt::PromptMotion::new();
    // Settings owns Escape while shown: the newest binding wins, and the
    // repository's handlers also stand down (`Prefs::shown`). A dialog
    // open over it closes first.
    on_key("escape", move |_| {
        // A shortcut being recorded is Escape's own (Settings ▸ Shortcuts).
        if prefs.recording.get_untracked() {
            return;
        }
        if let Some(store) = ws.current().map(|r| r.store)
            && (prompt_moves.leaving(store) || prompt_moves.close(store))
        {
            return;
        }
        prefs.close();
    });
    let arrive = motion().entering(motion::fade());
    let band = view()
        .h(zpx(t::TOOLBAR_H))
        .flex_shrink_0()
        .flex_row()
        .items_center()
        .justify_end()
        .px(zpx(12.0))
        .window_drag(true)
        .child(with_hint(tool_button(Icon::Close, "Close settings", move || prefs.close()), "Close settings (Esc)"));
    let list = view()
        .w(zpx(PAGES_W))
        .flex_shrink_0()
        .px(zpx(12.0))
        .pt(zpx(8.0))
        .child(Type::Eyebrow.apply(text("SETTINGS")).px(zpx(8.0)).pb(zpx(8.0)))
        .child(page_list(
            "Settings pages",
            Page::ALL.into_iter().map(|p| (glyph(p), p.title())).collect(),
            move || prefs.page.get().index(),
            move |i| prefs.show_page(Page::ALL[i]),
            Some(prefs.opens),
        ))
        // The build's version (semver, Cargo.toml), under the pages.
        .child(view().flex_1())
        .child(
            Type::Meta
                .apply(text(concat!("githago ", env!("CARGO_PKG_VERSION"))))
                .text_color(move || theme().muted_foreground)
                .tabular_nums()
                .px(zpx(8.0))
                .pb(zpx(16.0))
                .label(concat!("Version ", env!("CARGO_PKG_VERSION"))),
        );
    // The chosen page, made again (cross-fading in, at once under reduced
    // motion) when another is chosen, scrolled to its top.
    let shown = dynamic(move || {
        let chosen = prefs.page.get();
        untracked(|| {
            let arrive = motion().entering(motion::fade());
            let body = match chosen {
                Page::Appearance => appearance(prefs),
                Page::Repositories => repositories(prefs, ws),
                Page::Git => git(prefs, ws),
                Page::GitHub => github(prefs),
                Page::Shortcuts => super::shortcuts::shortcuts(prefs),
            };
            scroll()
                .flex_1()
                .bind_motion(&arrive)
                .child(view().w_full().max_w(zpx(560.0 + 64.0)).px(zpx(32.0)).pt(zpx(8.0)).pb(zpx(48.0)).child(body))
                .into_element()
        })
    });
    view()
        .absolute()
        .top(px(0.0))
        .bottom(px(0.0))
        .left(px(0.0))
        .right(px(0.0))
        .bg(move || theme().background)
        .role(AccessibilityRole::Group)
        .label("Settings")
        .bind_motion(&arrive)
        .child(band)
        .child(view().flex_1().min_h(px(0.0)).flex_row().child(list).child(view().flex_1().min_w(px(0.0)).child(shown)))
        .child(dynamic(move || match ws.current() {
            Some(repo) => untracked(|| super::prompt::prompt_layer(repo.store, prompt_moves, move || prefs.shown.get())).into_element(),
            None => view().into_element(),
        }))
}

/// A broken file or a failed save, under the title.
fn note(prefs: Prefs) -> impl IntoElement {
    let message = move || prefs.note.with(|n| n.as_ref().map(crate::settings::Note::message));
    when(
        move || message().is_some(),
        move || {
            let arrive = motion().entering(motion::rise());
            Type::Meta.apply(text(move || SharedString::from(message().unwrap_or_default()))).mt(zpx(8.0)).bind_motion(&arrive)
        },
    )
}

/// What Zoom says of its keys, written from the three zoom commands' first
/// keys (tracked): the ones that have one.
fn zoom_description() -> SharedString {
    let key = crate::prefs::shortcut_label;
    let steps: Vec<String> = [CommandId::ZoomIn, CommandId::ZoomOut].into_iter().filter_map(key).collect();
    let steps = match steps.as_slice() {
        [a, b] => Some(format!("{a} and {b} step through these")),
        [a] => Some(format!("{a} steps through these")),
        _ => None,
    };
    let actual = key(CommandId::ActualSize).map(|a| format!("{a} is 100%"));
    let rest: Vec<String> = steps.into_iter().chain(actual).collect();
    let words = "Makes everything in the window larger or smaller.";
    if rest.is_empty() { words.into() } else { format!("{words} {}.", rest.join("; ")).into() }
}

fn appearance(prefs: Prefs) -> View {
    let selected = move || {
        let chosen = prefs.get(|s| s.appearance);
        Appearance::ALL.iter().position(|a| *a == chosen).unwrap_or(0)
    };
    let looks = choice(
        "Appearance",
        Appearance::ALL
            .into_iter()
            .map(|a| {
                let glyph = match a {
                    Appearance::Light => Icon::Sun,
                    Appearance::Dark => Icon::Moon,
                    Appearance::System => Icon::Laptop,
                };
                (Some(glyph), a.name(), a.name())
            })
            .collect(),
        selected,
        move |i| prefs.update(|s| s.appearance = Appearance::ALL[i]),
        None,
    );
    let zoom_mode = choice(
        "Zoom",
        zoom::LABELS.into_iter().map(|l| (None, l, l)).collect(),
        move || prefs.get(|s| zoom::index(s.zoom)),
        move |i| prefs.zoom_to(zoom::STEPS[i]),
        None,
    );
    let author_selected = move || {
        let chosen = prefs.get(|s| s.author_display);
        AuthorDisplay::ALL.iter().position(|a| *a == chosen).unwrap_or(0)
    };
    let author_mode = choice(
        "Author column",
        AuthorDisplay::ALL.into_iter().map(|a| (None, a.name(), a.name())).collect(),
        author_selected,
        move |i| prefs.update(|s| s.author_display = AuthorDisplay::ALL[i]),
        None,
    );
    let colors_selected = move || {
        let chosen = prefs.get(|s| s.graph_colors);
        GraphColors::ALL.iter().position(|a| *a == chosen).unwrap_or(0)
    };
    let colors_mode = choice(
        "Graph colors",
        GraphColors::ALL.into_iter().map(|a| (None, a.name(), a.hint())).collect(),
        colors_selected,
        move |i| prefs.update(|s| s.graph_colors = GraphColors::ALL[i]),
        None,
    );
    let stashes = switch(
        "Stashes in history",
        Some("Show each stash as a row off the commit it was made on."),
        move || prefs.get(|s| s.history_stashes),
        move |on| prefs.update(|s| s.history_stashes = on),
    );
    let worktrees = switch(
        "Worktree changes in history",
        Some("Show uncommitted changes in your other worktrees as rows off the commit each is on."),
        move || prefs.get(|s| s.history_worktrees),
        move |on| prefs.update(|s| s.history_worktrees = on),
    );
    page(
        "Appearance",
        note(prefs),
        [
            view().child(looks),
            setting_bound("Zoom", zoom_description, zoom_mode),
            setting("Author column", Some("How authors appear in the commit history."), author_mode),
            setting("Graph colors", Some("What a color in the commit graph follows: its lane, its branch, or its author."), colors_mode),
            view().child(stashes),
            view().child(worktrees),
        ],
    )
}

fn repositories(prefs: Prefs, ws: Workspace) -> View {
    let empty = move || ws.repos.with(Vec::is_empty);
    // Each row's Remove, by repository id, and Open repository…: removing
    // a repository moves the keyboard to the next row's Remove, else the
    // previous row's, else Open repository….
    let removes: Stored<HashMap<u64, ElementRef>> = stored(HashMap::new());
    let open_ref = element_ref();
    let owner = Owner::current();
    // Two rows to a repository (its row, then its accent's), so the blocks
    // are 12 pt apart to keep each pair together.
    let list = view()
        .gap(zpx(12.0))
        .child(each(
            ws.repos,
            |r: &Repo| r.id,
            move |r, _| {
                let repo = r.get_untracked();
                repo_row(ws, repo.id, repo.store, removes, open_ref, owner)
            },
        ))
        .child(when(empty, || Type::Meta.apply(text("No repositories open."))));
    let open = view()
        .flex_row()
        .items_center()
        .gap(zpx(8.0))
        .self_start()
        .child(button("Open repository…", Variant::Default, Size::Md, move || ws.pick()).element_ref(&open_ref))
        .child(button("Clone from GitHub…", Variant::Default, Size::Md, move || ws.ask_clone()));
    let reopen = switch(
        "Reopen repositories at launch",
        Some("Opens the tabs you had when githago last quit."),
        move || prefs.get(|s| s.reopen_at_launch),
        move |on| prefs.update(|s| s.reopen_at_launch = on),
    );
    page(
        "Repositories",
        note(prefs),
        [
            setting(
                "Open repositories",
                Some("Removing one closes its tab. The folder stays where it is."),
                view().gap(zpx(8.0)).child(list).child(open),
            ),
            setting("Remotes", None, remotes(ws)),
            view().child(reopen),
        ],
    )
}

/// The shown repository's remotes (A14): each with Remove, then Add
/// remote…. Read when shown, and again after an Add or Remove.
fn remotes(ws: Workspace) -> impl IntoElement {
    let store = move || ws.current().map(|r| r.store);
    effect(move || {
        if let Some(s) = store()
            && s.loaded.get()
        {
            untracked(|| s.load_remotes());
        }
    });
    let name = move || store().map(|s| s.snapshot.with(|s| s.name.clone())).unwrap_or_default();
    let of = Type::Meta.apply(text(move || {
        SharedString::from(match store() {
            Some(_) => format!("Of {}, the repository shown.", name()),
            None => "No repository shown.".to_owned(),
        })
    }));
    // Each row's Remove, by name, and Add remote…: adding one moves the
    // keyboard to the new row's Remove; removing one, to the next row's
    // Remove, else Add remote…, once the reread has the row in or out.
    let add_ref = element_ref();
    let removes: Stored<HashMap<String, ElementRef>> = stored(HashMap::new());
    let pending: Stored<Option<RemoteFocus>> = stored(None);
    // The rows, keyed by repository and name: only an added row rises,
    // and a removed one leaves as the rest glide (the store's reread
    // carries the glide).
    let rows = move || -> Vec<(u64, String, String)> {
        let Some(repo) = ws.current() else { return Vec::new() };
        repo.store.remote().urls.with(|u| match u {
            Load::Ready(list) => list.iter().map(|(n, url)| (repo.id, n.clone(), url.clone())).collect(),
            _ => Vec::new(),
        })
    };
    effect(move || {
        let names: Vec<String> = rows().into_iter().map(|(_, n, _)| n).collect();
        let target = untracked(|| pending.with(|p| p.clone()));
        let focus = match target {
            Some(RemoteFocus::Added(name)) if names.contains(&name) => Some(Some(name)),
            Some(RemoteFocus::Removed { gone, next }) if !names.contains(&gone) => Some(next.filter(|n| names.contains(n))),
            _ => None,
        };
        let Some(focus) = focus else { return };
        pending.replace(None);
        // Once the list has the row in (or out).
        set_timeout(Duration::ZERO, move || match focus.and_then(|n| removes.with(|r| r.get(&n).copied())) {
            Some(row) => row.focus(),
            None => add_ref.focus(),
        });
    });
    let list = view().gap(zpx(4.0)).child(each(
        rows,
        |r: &(u64, String, String)| r.clone(),
        move |r, _| {
            let (_, remote, url) = r.get_untracked();
            let arrive = motion().entering(motion::rise());
            let me = element_ref();
            removes.with(|m| m.insert(remote.clone(), me));
            let gone = remote.clone();
            let mine = remote.clone();
            cleanup(move || {
                removes.with(|m| {
                    if m.get(&mine).is_some_and(|r| *r == me) {
                        m.remove(&mine);
                    }
                });
            });
            let remove_button = button("Remove", Variant::Ghost, Size::Sm, move || {
                let Some(store) = store() else { return };
                let names: Vec<String> = untracked(rows).into_iter().map(|(_, n, _)| n).collect();
                let at = names.iter().position(|n| *n == gone);
                let next = at.and_then(|at| names.get(at + 1).or_else(|| at.checked_sub(1).and_then(|i| names.get(i)))).cloned();
                let gone = gone.clone();
                confirm_remove_remote(store, gone.clone(), move || {
                    pending.replace(Some(RemoteFocus::Removed { gone: gone.clone(), next: next.clone() }));
                });
            })
            .accessibility_label(format!("Remove {remote}"))
            .disabled(move || store().is_none_or(|s| s.busy.get()))
            .element_ref(&me);
            remote_row(&remote, &url, vec![remove_button]).bind_motion(&arrive)
        },
    ));
    let status = computed(move || -> Option<Load<()>> {
        let s = store()?;
        s.remote().urls.with(|u| match u {
            Load::Ready(list) if list.is_empty() => Some(Load::Ready(())),
            Load::Ready(_) => None,
            Load::Failed(e) => Some(Load::Failed(e.clone())),
            Load::Loading => Some(Load::Loading),
        })
    });
    let note = dynamic(move || match status.get() {
        Some(Load::Ready(())) => Type::Meta.apply(text("No remotes. Add one to fetch, pull and push.")).into_element(),
        Some(Load::Failed(e)) => Type::Meta.apply(text(e)).into_element(),
        Some(Load::Loading) => after_delay(Type::Meta.apply(text("Reading…"))).into_element(),
        None => view().into_element(),
    });
    // The repository's error bar is hidden under Settings: its sentence
    // shows here.
    let error = move || store().and_then(|s| s.error.get());
    let add = button("Add remote…", Variant::Default, Size::Md, move || {
        if let Some(s) = store() {
            ask_add_remote(s, move |name| {
                pending.replace(Some(RemoteFocus::Added(name)));
            });
        }
    })
    .element_ref(&add_ref)
    .disabled(move || store().is_none_or(|s| s.busy.get() || !s.loaded.get()))
    .self_start();
    view()
        .gap(zpx(8.0))
        .child(of)
        .child(list)
        .child(note)
        .child(
            Type::Meta
                .apply(text(move || error().unwrap_or_default()))
                .text_color(move || theme().destructive)
                .style_when(move || error().is_none(), Styled::hidden),
        )
        .child(add)
}

/// Where the keyboard goes once the remotes are read again.
#[derive(Clone)]
enum RemoteFocus {
    /// The new row's Remove.
    Added(String),
    /// The next row's Remove (`next`), else Add remote…, once `gone` left.
    Removed { gone: String, next: Option<String> },
}

/// Add remote: a name (`origin` when there is none yet) and a URL, each
/// checked as it is typed, then `git remote add -- name url`. `adding`
/// hears the name as it is confirmed.
fn ask_add_remote(store: crate::store::Store, adding: impl Fn(String) + 'static) {
    let taken: Vec<String> = store.remote().urls.with_untracked(|u| match u {
        Load::Ready(list) => list.iter().map(|(n, _)| n.clone()).collect(),
        _ => Vec::new(),
    });
    let name = store.snapshot.with_untracked(|s| s.name.clone());
    let initial = if taken.is_empty() { "origin" } else { "" };
    let check_name: crate::store::Check = std::rc::Rc::new(move |n: &str| crate::operation::check_remote_name(n, &taken));
    let check_url: crate::store::FieldCheck =
        std::rc::Rc::new(|u: &str| crate::operation::check_remote_url(u).map(|n| n.map(str::to_owned)));
    store.ask(crate::store::Prompt {
        title: format!("Add a remote to {name}"),
        confirm: "Add remote",
        fields: vec![
            crate::store::PromptField::line("Name", initial),
            crate::store::PromptField { check: Some(check_url), ..crate::store::PromptField::line("URL", "") },
        ],
        on_confirm: std::rc::Rc::new(move |v: Vec<String>| {
            adding(v[0].trim().to_owned());
            store.add_remote(v[0].trim().to_owned(), v[1].clone());
        }),
        note: None,
        check: Some(check_name),
    });
}

/// Remove remote: a plain alert (nothing on the server or on local
/// branches is lost) naming what leaves. `removing` runs as it is
/// confirmed.
fn confirm_remove_remote(store: crate::store::Store, remote: String, removing: impl Fn() + 'static) {
    if store.busy.get_untracked() {
        return;
    }
    let prefix = format!("{remote}/");
    let (branches, tracking) = store.snapshot.with_untracked(|s| {
        let branches = s.remote.iter().filter(|r| r.name.starts_with(&prefix)).count();
        let tracking: Vec<String> =
            s.local.iter().filter(|r| r.upstream.as_deref().is_some_and(|u| u.starts_with(&prefix))).map(|r| r.name.clone()).collect();
        (branches, tracking)
    });
    let mut description = match branches {
        0 => String::new(),
        1 => "Its 1 remote branch leaves the sidebar. ".to_owned(),
        n => format!("Its {n} remote branches leave the sidebar. "),
    };
    if !tracking.is_empty() {
        let names = match tracking.as_slice() {
            [one] => one.clone(),
            [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
            [] => String::new(),
        };
        let _ = write!(description, "{names} {} tracking it. ", if tracking.len() == 1 { "stops" } else { "stop" });
    }
    description.push_str("Nothing on the server changes.");
    spawn(async move {
        let alert = nsh_base::alert_dialog()
            .title(format!("Remove remote {remote}?"))
            .description(description)
            .cancel("cancel", "Cancel")
            .action("ok", "Remove");
        if matches!(alert.show().await, Ok(r) if r.action.as_deref() == Some("ok")) {
            removing();
            store.remove_remote(remote);
        }
    });
}

fn repo_row(
    ws: Workspace,
    id: u64,
    store: crate::store::Store,
    removes: Stored<HashMap<u64, ElementRef>>,
    open: ElementRef,
    owner: Owner,
) -> impl IntoElement {
    let dir = store.dir.with(|d| d.clone());
    let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let arrive = motion().entering(motion::rise());
    let reveal = {
        let dir = dir.clone();
        button("Reveal in Finder", Variant::Ghost, Size::Sm, move || drop(reveal_path(dir.clone())))
            .accessibility_label(format!("Reveal {name} in Finder"))
    };
    let me = element_ref();
    removes.with(|r| r.insert(id, me));
    let remove = button("Remove", Variant::Ghost, Size::Sm, move || {
        let ids = ws.repos.with_untracked(|r| r.iter().map(|r| r.id).collect::<Vec<_>>());
        let at = ids.iter().position(|i| *i == id);
        let next = at.and_then(|at| ids.get(at + 1).or_else(|| at.checked_sub(1).and_then(|i| ids.get(i))).copied());
        let target = next.and_then(|n| removes.with(|r| r.get(&n).copied())).unwrap_or(open);
        removes.with(|r| r.remove(&id));
        // The row goes and the rows below glide up; its tab leaves with it.
        glide(motion::BASE);
        ws.close(id);
        // Once the list has dropped the row, the keyboard keeps its place.
        // The timer is the list's: this row's owner goes with the row.
        owner.run(|| set_timeout(Duration::ZERO, move || target.focus()));
    })
    .element_ref(&me)
    .accessibility_label(format!("Remove {name}"));
    let prefs = prefs();
    let accent = move || prefs.accent_for(store);
    view()
        .bind_motion(&arrive)
        .child(repository_row(&name, &dir, accent, vec![reveal, remove]))
        .child(accent_row(prefs, store, &name, &dir))
}

/// A repository's accent, under its row: Auto and the hues its name is
/// offered (`Accent::offered`) as one radio group, then the custom colour
/// swatch and its popover (§3.8), then the choice in words. A pick applies
/// at once (and recolours the app too when it is the repository shown);
/// so does each change of the custom colour as it is dragged or typed.
fn accent_row(prefs: Prefs, store: crate::store::Store, name: &str, dir: &std::path::Path) -> impl IntoElement {
    let resolved = t::Accent::auto(name);
    let picked = move || store.dir.with(|d| prefs.get(|s| s.repo_accents.get(d.to_string_lossy().as_ref()).copied()));
    let choose = {
        let dir = dir.to_path_buf();
        move |a: Option<t::Accent>| prefs.set_repo_accent(&dir, a)
    };
    let auto_id = format!("swatch-auto-{name}");
    let auto = swatch_auto(resolved, &auto_id, move || picked().is_none(), {
        let choose = choose.clone();
        move || choose(None)
    });
    // The name's own hues (Accent::offered), and a hue picked before
    // these were offered, so a choice never disappears. A custom colour
    // has its own swatch, after the group.
    let mut offered = t::Accent::offered(name);
    if let Some(p) = untracked(picked)
        && p != resolved
        && !matches!(p, t::Accent::Custom(_))
        && !offered.contains(&p)
    {
        offered.push(p);
    }
    let swatches = offered.into_iter().map({
        let choose = choose.clone();
        move |a| {
            swatch(a, move || picked() == Some(a), {
                let choose = choose.clone();
                move || choose(Some(a))
            })
            .into_element()
        }
    });
    let custom = move || match picked() {
        Some(t::Accent::Custom(c)) => Some(c),
        _ => None,
    };
    // Opened with no colour of its own yet: the one shown now, as the
    // light appearance draws it.
    let seed = move || {
        let c = picked().unwrap_or(resolved).swatch().light.to_rgb();
        [c.r, c.g, c.b].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
    };
    let open = signal(false);
    // The scene `settings-repos-custom` opens it once the shot's window
    // has settled (sooner, the harness's own press as it starts closes it
    // as a press outside).
    #[cfg(debug_assertions)]
    if super::scene::custom_popover() {
        let name = name.to_owned();
        set_timeout(Duration::from_millis(3000), move || {
            if super::scene::opens_custom(&name) {
                open.set(true);
            }
        });
    }
    let custom_id = format!("swatch-custom-{name}");
    let custom_swatch = swatch_custom(&custom_id, custom, seed, move |c| choose(Some(t::Accent::Custom(c))), open);
    let words = move || {
        SharedString::from(match picked() {
            Some(t::Accent::Custom(c)) => format!("Custom · {}", t::Accent::Custom(c).saved()),
            Some(a) => a.name().to_owned(),
            None => format!("Auto · {}", resolved.name()),
        })
    };
    // Under the name: the monogram's width and the gap after it.
    view()
        .flex_row()
        .items_center()
        .mt(zpx(4.0))
        .ml(zpx(t::size::SM + 8.0))
        .child(
            nsh_base::radio_group()
                .accessibility_label(format!("Accent of {name}"))
                .test_id(&format!("accent-group-{name}"))
                .flex_row()
                .items_center()
                .gap(zpx(8.0))
                .flex_shrink_0()
                .child(auto)
                .children(swatches.collect::<Vec<_>>()),
        )
        .child(view().ml(zpx(8.0)).flex_shrink_0().child(custom_swatch))
        .child(Type::Meta.apply(text(words)).truncate().min_w(px(0.0)).ml(zpx(12.0)).accessibility_elements_hidden(true))
}

fn git(prefs: Prefs, ws: Workspace) -> View {
    let pull = move || prefs.get(|s| s.pull);
    let radios = nsh_base::radio_group().accessibility_label("Pull").gap(zpx(12.0)).self_start().children(
        PullStrategy::ALL
            .into_iter()
            .map(|p| radio(p.name(), p.description(), move || pull() == p, move || prefs.update(|s| s.pull = p)).into_element())
            .collect::<Vec<_>>(),
    );
    let every = move || prefs.get(|s| s.auto_fetch_minutes);
    let fetch = choice(
        "Fetch automatically",
        vec![(None, "Off", "Off"), (None, "5 min", "5 minutes"), (None, "15 min", "15 minutes"), (None, "30 min", "30 minutes")],
        move || AUTO_FETCH_MINUTES.iter().position(|m| *m == every()).unwrap_or(0),
        move |i| prefs.update(|s| s.auto_fetch_minutes = AUTO_FETCH_MINUTES[i]),
        None,
    );
    let status = when(move || every().is_some(), move || fetch_status(ws));
    page(
        "Git",
        note(prefs),
        [
            setting("Pull", None, radios),
            setting(
                "Fetch automatically",
                Some("Fetches the shown repository in the background. Skipped while another git command runs."),
                view().gap(zpx(8.0)).child(fetch).child(status),
            ),
            setting("Git", None, git_value(prefs)),
        ],
    )
}

/// The shown repository's background fetch: when it last fetched, or why
/// it could not. Updated once a minute, with no motion.
fn fetch_status(ws: Workspace) -> impl IntoElement {
    let tick = signal(0_u64);
    set_interval(Duration::from_secs(60), move || tick.update(|n| *n += 1));
    let arrive = motion().entering(motion::rise());
    let line = move || -> (SharedString, bool) {
        tick.get();
        let Some(repo) = ws.current() else { return ("No repository shown".into(), false) };
        let store = repo.store;
        let name = store.snapshot.with(|s| s.name.clone());
        if let Some(why) = store.remote().fetch_note.get() {
            return (format!("{name} · Couldn't fetch: {why}").into(), true);
        }
        match store.remote().last_fetch.get() {
            None => (format!("{name} · Not fetched yet").into(), false),
            Some(at) => {
                let minutes = nsh_core::time::now().saturating_duration_since(at).as_secs() / 60;
                let ago = match minutes {
                    0 => "just now".to_owned(),
                    1 => "1 minute ago".to_owned(),
                    n => format!("{n} minutes ago"),
                };
                (format!("{name} · Last fetched {ago}").into(), false)
            }
        }
    };
    view()
        .flex_row()
        .items_center()
        .gap(zpx(4.0))
        .bind_motion(&arrive)
        .child(icon(Icon::Alert, 12.0).text_color(move || theme().destructive).style_when(move || !line().1, Styled::hidden))
        .child(Type::Meta.apply(text(move || line().0)).flex_1().min_w(px(0.0)).number_of_lines(1))
}

fn git_value(prefs: Prefs) -> impl IntoElement {
    dynamic(move || match prefs.git.get() {
        Load::Loading => after_delay(Type::Meta.apply(text("Checking…"))).into_element(),
        Load::Ready(Some(git)) => {
            let path = git.path.clone().unwrap_or_default();
            let arrive = motion().entering(motion::fade());
            view()
                .gap(zpx(2.0))
                .label(format!("{}, {path}", sentence(&git.version)))
                .bind_motion(&arrive)
                .child(Type::Body.apply(text(git.version.clone())))
                .child(Type::Mono.apply(text(path)).selectable(true))
                .into_element()
        }
        Load::Ready(None) | Load::Failed(_) => view()
            .gap(zpx(8.0))
            .child(
                view()
                    .gap(zpx(4.0))
                    .child(Type::Body.apply(text("Git wasn't found")))
                    .child(Type::Meta.apply(text("githago runs the git on your PATH. Install Xcode's command line tools:"))),
            )
            .child(command_line("xcode-select --install"))
            .into_element(),
    })
}

/// "git version 2.47.1" as a screen reader starts a sentence.
fn sentence(line: &str) -> String {
    let mut chars = line.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

fn github(prefs: Prefs) -> View {
    let again =
        move || button("Check again", Variant::Ghost, Size::Sm, move || prefs.check_sign_in()).disabled(move || prefs.checking.get());
    let ask = move |command: &'static str| view().flex_row().items_center().gap(zpx(8.0)).child(command_line(command)).child(again());
    let body = dynamic(move || {
        let arrive = motion().entering(motion::fade());
        let content = match prefs.sign_in.get() {
            Load::Loading => return after_delay(Type::Meta.apply(text("Checking…"))).into_element(),
            Load::Ready(SignIn::Accounts(accounts)) if accounts.iter().any(|a| a.valid) => view()
                .gap(zpx(8.0))
                .children(accounts.into_iter().filter(|a| a.valid).map(|a| {
                    view()
                        .flex_row()
                        .items_center()
                        .gap(zpx(8.0))
                        .min_h(zpx(28.0))
                        .label(format!("Signed in to {} as {}", a.host, a.login))
                        .child(avatar(&a.login, &a.login, 20.0, Tone::Tint))
                        .child(Type::Body.apply(text(a.login.clone())).font_weight(FontWeight::MEDIUM).truncate().min_w(px(0.0)))
                        .child(Type::Meta.apply(text(a.host.clone())))
                }))
                .child(Type::Meta.apply(text("githago uses the GitHub CLI's sign-in. It never sees a token."))),
            Load::Ready(SignIn::Accounts(accounts)) => {
                let login = accounts.first().map(|a| a.login.clone()).unwrap_or_default();
                view().gap(zpx(8.0)).child(Type::Body.apply(text(format!("Sign-in for {login} has expired")))).child(ask("gh auth login"))
            }
            Load::Ready(SignIn::Missing) => view()
                .gap(zpx(8.0))
                .child(
                    view()
                        .gap(zpx(4.0))
                        .child(Type::Body.apply(text("GitHub CLI not installed")))
                        .child(Type::Meta.apply(text("Install it, then sign in."))),
                )
                .child(ask("brew install gh")),
            Load::Ready(SignIn::SignedOut) | Load::Failed(_) => view()
                .gap(zpx(8.0))
                .label("Not signed in to GitHub")
                .child(view().gap(zpx(4.0)).child(Type::Body.apply(text("Not signed in"))).child(
                    Type::Meta.apply(text("Pull requests and issues come from the GitHub CLI. Run this in Terminal, then check again.")),
                ))
                .child(ask("gh auth login")),
        };
        content.bind_motion(&arrive).into_element()
    });
    // Asking again: the last answer stays, dimmed, until the new one.
    page(
        "GitHub",
        note(prefs),
        [setting(
            "Account",
            None,
            view()
                .transition_opacity()
                .duration(motion::FAST)
                .opacity(move || if prefs.checking.get() { 0.55_f32 } else { 1.0 })
                .child(body),
        )],
    )
}
