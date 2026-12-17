//! The repository tabs: a vertical strip down the window's left edge, one
//! tab per open repository (its mark, name and branch), and a button to
//! open another. The window's controls sit at its top. One fill marks the
//! shown tab and slides to the next one shown. The strip folds to the
//! tabs' marks (docs/design/rail.md), and Open repository first offers the
//! repositories opened recently.

use std::rc::Rc;
use std::time::Duration;

use nsh_base::{CommandItem, button, theme};
use nsh_core::{element::desktop::title_bar, prelude::*};

use crate::keymap::CommandId;
use crate::prefs::{Prefs, hinted, prefs};
use crate::store::{Store, slide};
use crate::ui::controls::{
    PaletteGlyph, PaletteRow, PaletteRows, RailFold, Size, Variant, button as ui_button, field_error, flat_input, focus_ring, fold_toggle,
    glide, hint_if, icon_button, monogram, rail_item, recents_card, tilde,
};
use crate::ui::icons::{Icon, icon};
use crate::ui::theme::zpx;
use crate::ui::theme::{self as t, motion, radius, size, typography::Type};
use crate::workspace::{Recent, Repo, Workspace, workspace};

/// A tab's height, and the gap between tabs.
const TAB_H: f32 = 44.0;
const TAB_GAP: f32 = 2.0;
/// The shown tab's mark and words, a little larger than the others'.
const ACTIVE_MARK: f32 = 1.12;
const ACTIVE_WORDS: f32 = 1.05;

/// The rail's fold, following Settings' `rail_collapsed`: folding, the
/// words fade out (`FAST`), then the rail narrows (a `BASE` glide of the
/// window's layout, the toolbar and panes reflowing with it); unfolding,
/// it widens, then the words fade in. At once under reduced motion.
pub fn fold(prefs: Prefs) -> RailFold {
    let want = computed(move || prefs.get(|s| s.rail_collapsed));
    let start = untracked(|| want.get());
    let fold = RailFold { narrow: signal(start), labels: signal(!start) };
    // Each change of mind; a step still waiting for an older one lets go.
    let step = stored(0_u64);
    effect(move || {
        let collapsed = want.get();
        untracked(|| {
            let n = step.with(|s| {
                *s += 1;
                *s
            });
            if fold.narrow.get() == collapsed && fold.labels.get() != collapsed {
                return;
            }
            let current = move || step.with(|s| *s) == n;
            if reduce_motion() {
                batch(|| {
                    fold.narrow.set(collapsed);
                    fold.labels.set(!collapsed);
                });
            } else if collapsed {
                fold.labels.set(false);
                set_timeout(Duration::from_millis(motion::FAST as u64), move || {
                    if current() {
                        glide(motion::BASE);
                        fold.narrow.set(true);
                    }
                });
            } else {
                if fold.narrow.get() {
                    glide(motion::BASE);
                    fold.narrow.set(false);
                }
                set_timeout(Duration::from_millis(motion::BASE as u64), move || {
                    if current() {
                        fold.labels.set(true);
                    }
                });
            }
        });
    });
    fold
}

/// The rail's width now: the tabs' marks alone while folded.
pub fn width(fold: RailFold) -> f32 {
    t::zf(if fold.narrow.get() { t::RAIL_COLLAPSED_W } else { t::RAIL_W })
}

/// Where the toolbar's content may start, from the rail's trailing edge:
/// past the window's controls, which sit over the rail's top and, while
/// it is folded, over the toolbar's leading end (tracked).
pub fn toolbar_lead(fold: Option<RailFold>, pad: f32) -> f32 {
    let controls = title_bar().left.0.max(t::TRAFFIC_LIGHTS_W);
    let rail = fold.map_or(t::zf(t::RAIL_W), width);
    (controls - rail).max(pad)
}

fn tab(ws: Workspace, prefs: Prefs, fold: RailFold, id: u64, store: Store) -> impl IntoElement {
    #[cfg(debug_assertions)]
    crate::rail_probe::record("tab", format!("tab {id} made"));
    let name = store.dir.with(|d| d.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
    // While Settings is shown no tab is selected.
    let active = move || ws.active.get() == Some(id) && !prefs.shown.get();
    let changed = move || store.change_count() > 0;
    let branch = move || if store.loaded.get() { store.head_name().to_string() } else { String::new() };
    let label = name.clone();
    // Folded, the name and branch are not shown: the label and the hint
    // say them.
    let spoken = move || {
        let mut l = label.clone();
        let b = branch();
        if fold.narrow.get() && !b.is_empty() {
            l.push_str(", on ");
            l.push_str(&b);
        }
        if changed() {
            l.push_str(", has changes");
        }
        SharedString::from(l)
    };
    let hinted = {
        let name = name.clone();
        move || {
            let b = branch();
            SharedString::from(if b.is_empty() { name.clone() } else { format!("{name} · {b}") })
        }
    };
    let fade = if reduce_motion() { 0.0 } else { motion::FAST };
    let grow = if reduce_motion() { 0.0 } else { motion::BASE };
    view().tooltip(hint_if(hinted, move || fold.narrow.get())).child(
        // The button's own box, for a middle click (it closes the tab, as
        // its × does, which folded is not shown): a button takes no aux
        // click itself.
        view()
            .mx(zpx(8.0))
            .on_aux_click(move |e: &AuxClickEvent| {
                if e.button == AuxClickButton::Middle {
                    ws.close(id);
                }
            })
            .child(
                button()
                    .cursor_pointer()
                    .on_press(move || {
                        // A press on a tab leaves Settings for it, the active one too.
                        prefs.leave();
                        ws.show(id);
                    })
                    .role(AccessibilityRole::Tab)
                    .accessibility_label(move || Some(spoken()))
                    .selected(active)
                    .group()
                    .relative()
                    .flex_row()
                    .items_center()
                    .gap(zpx(8.0))
                    .h(zpx(TAB_H))
                    .px(zpx(8.0))
                    .rounded(radius::md)
                    .transition_colors()
                    .duration(motion::INSTANT)
                    .hover(move |s| {
                        // The shown tab has no hover fill of its own: the selection's
                        // shows through (docs/design/rail-first-show.md §3).
                        s.bg(move || if active() { AdaptiveColor::TRANSPARENT } else { t::rail_hover() })
                    })
                    .focus_visible(focus_ring)
                    .child(
                        view()
                            .relative()
                            .flex_shrink_0()
                            // The shown tab's mark is a little larger (docs/design/rail.md §3).
                            .scale(move || if active() { ACTIVE_MARK } else { 1.0 })
                            .transition_transform()
                            .duration(grow)
                            .child(monogram(&name, move || prefs.accent_for(store), size::SM))
                            .child(
                                // Folded, the work in progress is a dot on the mark.
                                view()
                                    .absolute()
                                    .top(zpx(-3.0))
                                    .right(zpx(-3.0))
                                    .size(zpx(10.0))
                                    .rounded_full()
                                    .bg(t::modified)
                                    .border_2()
                                    .border_color(t::rail)
                                    .accessibility_elements_hidden(true)
                                    .transition_opacity()
                                    .duration(fade)
                                    .opacity(move || if changed() && !fold.labels.get() { 1.0_f32 } else { 0.0 }),
                            ),
                    )
                    .child(
                        fold.words(
                            view()
                                .gap(zpx(2.0))
                                // Its words too, from their leading edge.
                                .origin_left()
                                .scale(move || if active() { ACTIVE_WORDS } else { 1.0 })
                                .transition_transform()
                                .duration(grow)
                                .child(
                                    Type::Body
                                        .apply(text(name.clone()))
                                        .truncate()
                                        .style_with(move |s| if active() { s.font_weight(FontWeight::MEDIUM) } else { s }),
                                )
                                .child(
                                    view()
                                        .flex_row()
                                        .items_center()
                                        .gap(zpx(4.0))
                                        .text_color(t::rail_muted)
                                        // A tab not shown yet has not been read: no branch
                                        // until it is.
                                        .transition_opacity()
                                        .duration(fade)
                                        .opacity(move || if store.loaded.get() { 1.0_f32 } else { 0.0 })
                                        .child(icon(Icon::Branch, 12.0))
                                        .child(Type::Meta.apply(text(move || store.head_name())).truncate().min_w(px(0.0)))
                                        .child(
                                            // The work in progress, as a dot.
                                            view()
                                                .size(zpx(6.0))
                                                .ml(zpx(2.0))
                                                .flex_shrink_0()
                                                .rounded_full()
                                                .bg(t::modified)
                                                .accessibility_elements_hidden(true)
                                                .style_when(move || !changed(), Styled::hidden),
                                        ),
                                ),
                        )
                        .flex_1(),
                    )
                    .child(
                        // Close, shown on the tab under the pointer or the keyboard;
                        // folded, ⌘W closes it.
                        icon_button(Icon::Close, "Close repository", move || ws.close(id))
                            .opacity(0.0)
                            .transition_opacity()
                            .duration(motion::INSTANT)
                            .group_hover(|s| s.opacity(1.0))
                            .group_focus_visible(|s| s.opacity(1.0))
                            .focus_visible(|s| s.opacity(1.0))
                            .style_when(move || fold.narrow.get(), Styled::hidden),
                    ),
            ),
    )
}

/// Debug builds only: the fill's `y` on every frame from this aim until
/// the slide's end and 100 ms more (`rail_probe`).
#[cfg(debug_assertions)]
fn sample(y: AnimatedValue, index: usize, to: f32) {
    crate::rail_probe::record("target", format!("tab at {index}, to {to:.1}"));
    spawn(async move {
        loop {
            next_frame().await;
            let v = y.value().await;
            crate::rail_probe::record("y", format!("{v:.2}"));
            if !crate::rail_probe::within(f64::from(motion::BASE) + 100.0) {
                break;
            }
        }
    });
}

/// The shown tab's fill: one view behind the tabs, sliding to the tab
/// shown (instant under reduced motion). It fades out while Settings is
/// shown, whose rail row takes the selection.
fn selection(ws: Workspace, prefs: Prefs) -> impl IntoElement {
    #[cfg(debug_assertions)]
    crate::rail_probe::record("mount", "selection made");
    let at = computed(move || {
        let active = ws.active.get()?;
        ws.repos.with(|r| r.iter().position(|r| r.id == active))
    });
    let pitch = || t::zf(TAB_H) + t::zf(TAB_GAP);
    let y_start = |at: Option<usize>| at.map_or(0.0, |i| i as f32 * pitch());
    let y = animated_value(untracked(|| y_start(at.get())));
    let at_zoom = stored(untracked(t::z));
    // Where the fill was last aimed.
    let aimed = stored(untracked(|| y_start(at.get())));
    effect(move || {
        let zoom = t::z();
        let Some(i) = at.get() else { return };
        let to = i as f32 * pitch();
        let from = aimed.replace(to);
        // A zoom step moves the fill with the tabs, not along a glide.
        if reduce_motion() || (at_zoom.replace(zoom) - zoom).abs() > f32::EPSILON {
            y.set(to);
            slide::done(slide::current());
        } else if (to - from).abs() < 0.5 {
            // The fill does not move (a tab closed, the next one in its
            // place): no slide, nothing to wait for.
            slide::done(slide::current());
        } else {
            // The first read of a tab just shown waits for this end, or for
            // the frame the fill is within a point of it: the rest moves
            // less than a pixel. Counted from where the fill really starts
            // to move, not from the press: the UI thread takes up the
            // press's commit first (docs/design/rail-first-show.md §9).
            let slid = slide::current();
            let end = y.timing(to, motion::BASE, Easing::EaseInOut);
            spawn(async move {
                let _ = end.await;
                slide::done(slid);
            });
            if slid != 0 {
                spawn(async move {
                    while slide::current() == slid {
                        next_frame().await;
                        if (to - y.value().await).abs() < 1.0 {
                            break;
                        }
                    }
                    slide::done(slid);
                });
            }
        }
        #[cfg(debug_assertions)]
        sample(y, i, to);
    });
    view()
        .absolute()
        .top(px(0.0))
        .left(zpx(8.0))
        .right(zpx(8.0))
        .h(zpx(TAB_H))
        .rounded(radius::md)
        // The fill is its own child, so its colour can ease on a switch
        // while the pill itself fades with Settings (one transition each).
        .child(
            view()
                .absolute()
                .inset(px(0.0))
                .rounded(radius::md)
                .bg(t::rail_selection)
                .transition_colors()
                .duration(if reduce_motion() { 0.0 } else { motion::RECOLOUR })
                .ease_in_out(),
        )
        .accessibility_elements_hidden(true)
        .bind_translate_y(&y)
        .transition_opacity()
        .duration(if reduce_motion() { 0.0 } else { motion::FAST })
        .opacity(move || if prefs.shown.get() { 0.0_f32 } else { 1.0 })
        .style_when(move || at.get().is_none(), Styled::hidden)
}

/// What choosing a row of the Open repository step does.
#[derive(Clone)]
enum Pick {
    Recent(Recent),
    Folder,
    Clone,
}

/// What a query shows: the rows, their side table, what each does and
/// whether nothing matched.
type Rows = (Vec<CommandItem>, PaletteRows, Vec<(SharedString, Pick)>, bool);

/// The step's rows for `query`: the recent repositories it matches, in
/// the order they were opened (newest first), then Choose folder….
fn recent_rows(query: &str, recents: &[Recent], accent_of: &dyn Fn(&std::path::Path, &str) -> t::Accent) -> Rows {
    let q = query.trim();
    let mut items = Vec::new();
    let mut table = std::collections::HashMap::new();
    let mut picks = Vec::new();
    for r in recents {
        let name = r.dir.file_name().map_or_else(|| r.dir.display().to_string(), |n| n.to_string_lossy().into_owned());
        let path = tilde(&r.dir);
        let ranges = if q.is_empty() {
            Vec::new()
        } else if let Some((_, ranges)) = crate::palette::score(q, &name) {
            ranges
        } else if crate::palette::score(q, &path).is_some() {
            Vec::new()
        } else {
            continue;
        };
        let accent = accent_of(&r.dir, &name);
        let id: SharedString = format!("recent:{}", r.dir.display()).into();
        items.push(CommandItem::new(id.clone(), name.clone()).group("RECENT"));
        table.insert(
            id.clone(),
            PaletteRow {
                glyph: PaletteGlyph::Monogram(name, accent),
                ranges,
                detail: path.into(),
                trailing: if r.tab.is_some() { "Open".into() } else { SharedString::default() },
                verb: if r.tab.is_some() { "Show".into() } else { "Open".into() },
                ..PaletteRow::default()
            },
        );
        picks.push((id, Pick::Recent(r.clone())));
    }
    let none = items.is_empty() && !q.is_empty();
    let id: SharedString = "choose:".into();
    items.push(CommandItem::new(id.clone(), "Choose folder…"));
    table.insert(id.clone(), PaletteRow { glyph: PaletteGlyph::Icon(Icon::Folder), verb: "Choose".into(), ..PaletteRow::default() });
    picks.push((id, Pick::Folder));
    let clone_id: SharedString = "clone:".into();
    items.push(CommandItem::new(clone_id.clone(), "Clone from GitHub…"));
    table.insert(clone_id.clone(), PaletteRow { glyph: PaletteGlyph::Icon(Icon::Github), verb: "Clone".into(), ..PaletteRow::default() });
    picks.push((clone_id, Pick::Clone));
    (items, PaletteRows(Rc::new(table)), picks, none)
}

/// A query's rows, compared by identity.
#[derive(Clone)]
struct Answered(Rc<Rows>);

impl PartialEq for Answered {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// The Open repository step: the recent repositories in a card beside
/// the rail's Open repository row (`at`), its bottom with the row's,
/// growing from it as it opens. A press outside or Escape closes it; the
/// keyboard goes back to the row.
fn recents_step(ws: Workspace, prefs: Prefs, at: ElementRef) -> impl IntoElement {
    let recents = ws.recents.get_untracked().unwrap_or_default();
    let query = signal(String::new());
    let answer = computed(move || Answered(Rc::new(recent_rows(&query.get(), &recents, &|dir, name| prefs.accent_of(dir, name)))));
    let items = computed(move || answer.with(|a| a.0.0.clone()));
    let rows = signal(PaletteRows::default());
    effect(move || {
        let table = answer.with(|a| a.0.1.clone());
        rows.set(table);
    });
    let close = move || {
        ws.close_recents();
        at.focus();
    };
    let choose = move |id: SharedString| {
        let pick = answer.with_untracked(|a| a.0.2.iter().find(|(i, _)| *i == id).map(|(_, p)| p.clone()));
        let Some(pick) = pick else { return };
        ws.close_recents();
        match pick {
            Pick::Recent(r) => {
                prefs.leave();
                match r.tab.filter(|id| ws.get(*id).is_some()) {
                    Some(id) => ws.show(id),
                    None => ws.open_recent(r.dir),
                }
            }
            Pick::Folder => {
                at.focus();
                ws.pick();
            }
            Pick::Clone => {
                ws.ask_clone();
            }
        }
    };
    let none = computed(move || answer.with(|a| a.0.3));
    let empty = move || none.get().then(|| SharedString::from(format!("No recent repository matches “{}”", query.get().trim())));
    // It grows from the row, at once under reduced motion.
    let arrive = if reduce_motion() {
        motion()
    } else {
        motion().entering(motion::enter(
            motion::FAST,
            Easing::EaseOut,
            &[(MotionChannel::Opacity, 0.0), (MotionChannel::Scale, motion::ENTER), (MotionChannel::TranslateX, -motion::slide())],
        ))
    };
    overlay()
        .anchor(&at)
        .placement(Placement::Right)
        .align(Align::End)
        .offset(zpx(8.0))
        .margin(zpx(8.0))
        .on_press_outside(move |_: &Point<Points>| ws.close_recents())
        .on_cancel(close)
        .child(view().bind_motion(&arrive).child(recents_card(query, items, rows, empty, choose, close)))
}

pub fn rail() -> impl IntoElement {
    let ws = workspace();
    let prefs = prefs();
    let fold = use_context::<RailFold>().unwrap_or_else(|| self::fold(prefs));
    // ⌘1 … ⌘9, ⌘O and ⌘W are the menu bar's (shell::menu_bar).
    // Settings closed by Escape, ⌘W or its Close: the keyboard comes back
    // to its row (nsh cannot say what had it before).
    let back = element_ref();
    let open_at = element_ref();
    let clone_at = element_ref();
    let seen = stored(untracked(|| prefs.closes.get()));
    effect(move || {
        let n = prefs.closes.get();
        if seen.replace(n) != n {
            back.focus();
        }
    });
    let stepping = move || ws.recents.with(Option::is_some);
    let cloning = move || ws.cloning.get();
    let collapsed = move || prefs.get(|s| s.rail_collapsed);
    view()
        .w(move || px(width(fold)))
        .flex_shrink_0()
        .overflow_hidden()
        .bg(t::rail)
        // A switch eases the rail into the new repository's hue.
        .transition_colors()
        .duration(if reduce_motion() { 0.0 } else { motion::RECOLOUR })
        .ease_in_out()
        .pt(move || title_bar().top.max(px(t::zf(t::TOOLBAR_H))))
        .window_drag(true)
        .child(
            Type::Eyebrow
                .apply(text("REPOSITORIES"))
                .text_color(t::rail_muted)
                .transition_colors()
                .duration(if reduce_motion() { 0.0 } else { motion::RECOLOUR })
                .ease_in_out()
                .number_of_lines(1)
                .px(zpx(16.0))
                .pb(zpx(8.0))
                .opacity(move || if fold.labels.get() { 1.0_f32 } else { 0.0 })
                .transition_opacity()
                .duration(if reduce_motion() { 0.0 } else { motion::FAST })
                .accessibility_elements_hidden(move || fold.narrow.get()),
        )
        .child(scroll().flex_1().child(view().relative().gap(zpx(TAB_GAP)).child(selection(ws, prefs)).child(each(
            ws.repos,
            |r: &Repo| r.id,
            move |r, _| {
                let repo = r.get_untracked();
                tab(ws, prefs, fold, repo.id, repo.store)
            },
        ))))
        .child(rail_item(
            Icon::Plus,
            "Open repository",
            move || SharedString::from(hinted("Open repository", CommandId::OpenRepository)),
            stepping,
            fold,
            open_at,
            move || ws.ask_open(),
        ))
        .child(
            rail_item(
                Icon::Github,
                "Clone from GitHub",
                || SharedString::from("Clone from GitHub"),
                cloning,
                fold,
                clone_at,
                move || ws.ask_clone(),
            )
            .mt(zpx(TAB_GAP)),
        )
        .child(
            rail_item(
                Icon::Settings,
                "Settings",
                || SharedString::from("Settings (⌘,)"),
                move || prefs.shown.get(),
                fold,
                back,
                move || prefs.open(),
            )
            .mt(zpx(TAB_GAP)),
        )
        .child(view().flex_row().px(zpx(16.0)).mt(zpx(4.0)).mb(zpx(12.0)).child(fold_toggle(
            collapsed,
            || crate::prefs::shortcut_label(CommandId::ToggleRail),
            move || prefs.update(|s| s.rail_collapsed = !s.rail_collapsed),
        )))
        .child(when(stepping, move || recents_step(ws, prefs, open_at)))
}

/// Modal dialog for cloning a repository from GitHub (`owner/repo` or URL)
/// into a chosen local folder and opening it immediately.
pub fn clone_dialog() -> impl IntoElement {
    let ws = workspace();
    let prefs = prefs();
    let source = signal(String::new());
    let parent = signal(crate::workspace::default_clone_parent());
    let running = signal(false);
    let error = signal(None::<String>);
    let input_ref = element_ref();
    set_timeout(Duration::ZERO, move || input_ref.focus());

    let parsed = computed(move || source.with(|s| crate::workspace::normalize_clone_source(s)));
    let destination = computed(move || {
        let (_, name) = parsed.get()?;
        Some(parent.with(|p| p.join(name)))
    });
    let can_clone = move || !running.get() && parsed.with(Option::is_some);

    let close = move || {
        if !running.get_untracked() {
            ws.close_clone();
        }
    };
    on_key("escape", move |_| close());

    let start_clone = Rc::new(move || {
        if running.get_untracked() {
            return;
        }
        let Some((url, name)) = parsed.get_untracked() else {
            error.set(Some("Enter owner/repo or a valid git URL.".to_owned()));
            return;
        };
        let dest = parent.with_untracked(|p| p.join(&name));
        running.set(true);
        error.set(None);
        spawn(async move {
            let dest_clone = dest.clone();
            let result =
                blocking(move || crate::workspace::clone_repository(&url, &dest_clone)).await.unwrap_or_else(|e| Err(e.to_string()));
            running.set(false);
            match result {
                Ok(()) => {
                    ws.close_clone();
                    prefs.leave();
                    ws.open(dest);
                }
                Err(e) => {
                    error.set(Some(e));
                }
            }
        });
    });

    let choose_folder = move || {
        if running.get_untracked() {
            return;
        }
        spawn(async move {
            if let Ok(Some(mut paths)) = pick_paths(nsh_core::file_dialog::OpenDialog::folders()).await
                && let Some(dir) = paths.pop()
            {
                parent.set(dir);
            }
        });
    };

    let enter_clone = start_clone.clone();
    let click_clone = start_clone.clone();

    let scrim = motion().entering(motion::fade());
    let card = motion().entering(motion::enter(
        motion::FAST,
        Easing::EaseOut,
        &[(MotionChannel::Opacity, 0.0), (MotionChannel::Scale, motion::ENTER)],
    ));

    view()
        .absolute()
        .top(px(0.0))
        .bottom(px(0.0))
        .left(px(0.0))
        .right(px(0.0))
        .items_center()
        .justify_center()
        .bg(move || theme().foreground.opacity(0.22))
        .bind_motion(&scrim)
        .on_press(close)
        .child(
            view()
                .w(zpx(440.0))
                .p(zpx(20.0))
                .gap(zpx(12.0))
                .rounded(radius::lg)
                .bg(move || theme().popover)
                .border_1()
                .border_color(move || theme().border)
                .role(AccessibilityRole::Dialog)
                .label("Clone from GitHub")
                .bind_motion(&card)
                .cursor_pointer()
                .on_press(|| {})
                .child(Type::Title.apply(text("Clone from GitHub")))
                .child(
                    view().gap(zpx(6.0)).child(Type::Meta.apply(text("Repository (owner/repo or URL)"))).child(
                        flat_input("owner/repo or https://github.com/owner/repo")
                            .value(move || source.get())
                            .on_change(move |v: &str| {
                                error.set(None);
                                source.set(v.to_owned());
                            })
                            .on_submit(move |_: &str| enter_clone())
                            .disabled(move || running.get())
                            .element_ref(&input_ref),
                    ),
                )
                .child(
                    view()
                        .gap(zpx(6.0))
                        .child(Type::Meta.apply(text("Destination folder")))
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .gap(zpx(8.0))
                                .child(
                                    Type::Body
                                        .apply(text(move || SharedString::from(tilde(&parent.get()))))
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .truncate()
                                        .px(zpx(8.0))
                                        .py(zpx(4.0))
                                        .rounded(radius::md)
                                        .bg(move || theme().secondary),
                                )
                                .child(ui_button("Choose…", Variant::Default, Size::Md, choose_folder).disabled(move || running.get())),
                        )
                        .child(
                            Type::Meta
                                .apply(text(move || {
                                    SharedString::from(destination.get().map(|d| format!("Clones into {}", tilde(&d))).unwrap_or_default())
                                }))
                                .truncate()
                                .style_when(move || destination.with(Option::is_none), Styled::hidden),
                        ),
                )
                .child(field_error(move || error.get()))
                .child(
                    view()
                        .flex_row()
                        .justify_end()
                        .gap(zpx(8.0))
                        .mt(zpx(4.0))
                        .child(ui_button("Cancel", Variant::Ghost, Size::Md, close).disabled(move || running.get()))
                        .child(
                            ui_button(
                                move || SharedString::from(if running.get() { "Cloning…" } else { "Clone" }),
                                Variant::Primary,
                                Size::Md,
                                move || click_clone(),
                            )
                            .disabled(move || !can_clone()),
                        ),
                ),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn auto(_: &std::path::Path, name: &str) -> t::Accent {
        t::Accent::auto(name)
    }

    fn recent(dir: &str, tab: Option<u64>) -> Recent {
        Recent { dir: dir.into(), tab }
    }

    #[test]
    fn the_step_filters_by_name_or_path_and_ends_with_choose_folder() {
        let list = [recent("/w/alpha", Some(3)), recent("/w/beta", None), recent("/other/gamma", None)];
        let (items, rows, picks, none) = recent_rows("", &list, &auto);
        let labels: Vec<&str> = items.iter().map(|i| i.label.as_ref()).collect();
        assert_eq!(labels, ["alpha", "beta", "gamma", "Choose folder…", "Clone from GitHub…"]);
        assert!(!none);
        assert_eq!(rows.0[&items[0].id].trailing.as_ref(), "Open", "already open: marked");
        assert_eq!(rows.0[&items[1].id].trailing.as_ref(), "");
        assert!(matches!(picks.last(), Some((_, Pick::Clone))));
        let (items, rows, _, _) = recent_rows("bet", &list, &auto);
        assert_eq!(items.iter().map(|i| i.label.as_ref()).collect::<Vec<_>>(), ["beta", "Choose folder…", "Clone from GitHub…"]);
        assert!(!rows.0[&items[0].id].ranges.is_empty(), "the name's match is lit");
        let (items, _, _, _) = recent_rows("other", &list, &auto);
        assert_eq!(
            items.iter().map(|i| i.label.as_ref()).collect::<Vec<_>>(),
            ["gamma", "Choose folder…", "Clone from GitHub…"],
            "by its path"
        );
        let (items, _, _, none) = recent_rows("zzqx", &list, &auto);
        assert!(none);
        assert_eq!(items.iter().map(|i| i.label.as_ref()).collect::<Vec<_>>(), ["Choose folder…", "Clone from GitHub…"]);
    }
}
