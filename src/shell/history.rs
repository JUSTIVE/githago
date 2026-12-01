//! The middle pane: the history, one row per commit (its graph, refs,
//! summary, author, date and id), with the work in progress on top while
//! the tree has changes. Each row's graph is one canvas.

use std::f32::consts::TAU;
use std::time::Duration;

use nsh_base::theme;
use nsh_core::canvas::{LineCap, LineJoin};
use nsh_core::prelude::*;

use crate::git::{Change, DiffSource, RefKind};
use crate::graph::{self, Row, Seg};
use crate::store::{Store, store};
use crate::ui::controls::{self, RefKind as ChipKind, Size, Tone, Variant, avatar_bound, empty_state, ref_chip, skeleton, skeleton_bar};
use crate::ui::icons::{Icon, icon};
use crate::ui::theme::{self as t, graph as g, motion, size, typography::Type};

const AVATAR: f32 = 20.0;
const AUTHOR_W: f32 = 28.0;
const DATE_W: f32 = 80.0;
const ID_W: f32 = 64.0;
/// Between the message, author, date and id columns.
const GAP: f32 = 12.0;
/// Between the chips and the summary (`gap_2`).
const CHIP_GAP: f32 = 8.0;
/// Chips shown before `+N`.
const MAX_CHIPS: usize = 2;

/// `YYYY-MM-DD` of a Unix time, in UTC.
pub fn format_date(secs: i64) -> String {
    // Howard Hinnant's days-to-civil.
    let z = secs.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// What one history row shows, computed once per row (a memo): its
/// bindings read fields of it.
#[derive(Clone, PartialEq, Default)]
struct RowInfo {
    id: SharedString,
    row: Row,
    summary: SharedString,
    initials: SharedString,
    hue: usize,
    date: SharedString,
    short: SharedString,
    chips: Vec<crate::git::Decoration>,
    head: bool,
    label: SharedString,
}

fn row_info(store: Store, index: usize) -> Option<RowInfo> {
    let row = store.rows.with(|r| r.get(index).copied())?;
    store.snapshot.with(|s| {
        let c = s.commits.get(index)?;
        let chips = c.decorations(&s.remote);
        let head = c.is_head();
        let date = format_date(c.time);
        // Every name at the commit, as git spells them.
        let names = c
            .refs
            .iter()
            .filter(|r| *r != "HEAD" && !r.ends_with("/HEAD"))
            .map(|r| r.strip_prefix("HEAD -> ").or_else(|| r.strip_prefix("tag: ")).unwrap_or(r))
            .collect::<Vec<_>>();
        let mut label = format!("{}, {}, {date}, commit {}", c.summary, c.author, c.short_id());
        if row.is_merge() {
            label.push_str(", merge");
        }
        if head {
            label.push_str(", HEAD");
        }
        for n in names {
            label.push_str(", ");
            label.push_str(n);
        }
        Some(RowInfo {
            id: c.id.clone().into(),
            row,
            summary: c.summary.clone().into(),
            initials: controls::initials(&c.author).into(),
            hue: controls::hue_of(&c.email),
            date: date.into(),
            short: c.short_id().to_owned().into(),
            chips,
            head,
            label: label.into(),
        })
    })
}

/// The row of the commit HEAD is at, and its lane.
fn head_at(store: Store) -> Option<(usize, usize)> {
    let at = store.snapshot.with(|s| s.commits.iter().position(crate::git::Commit::is_head))?;
    store.rows.with(|r| r.get(at).map(|r| (at, r.lane as usize)))
}

fn stroke_path(mut p: Painter, start: graph::P, segs: &[Seg]) -> Painter {
    let pt = |(x, y): graph::P| Point::new(px(x), px(y));
    p = p.begin_path().move_to(start.0, start.1);
    for seg in segs {
        p = match *seg {
            Seg::Line((x, y)) => p.line_to(x, y),
            Seg::Cubic(a, b, to) => p.bezier_curve_to(pt(a), pt(b), pt(to)),
        };
    }
    p.stroke()
}

/// One row's graph: the ref line, the lanes, the curves, then the node.
fn paint(info: &RowInfo, lanes: usize, wip_above: bool) -> Painter {
    let merge = info.row.is_merge();
    let geo = g::geometry(lanes, info.head, merge);
    let lane = info.row.lane as usize;
    let (x, m) = (geo.x(lane), geo.mid());
    let ink = move |i: usize| color(t::lane(i));
    let mut p = Painter::new().line_cap(LineCap::Round).line_join(LineJoin::Round);
    if !info.chips.is_empty() {
        // Under everything: the lanes to its right cross it. It ends where
        // the chips begin, just past the row's last lane.
        p = p
            .begin_path()
            .move_to(x + geo.edge, m)
            .line_to(g::chips_at(lanes, &info.row, info.head), m)
            .stroke_color(ink(lane))
            .line_width(g::REF_LINE)
            .stroke();
    }
    p = p.line_width(g::LINE);
    for s in graph::strokes(&info.row, geo) {
        p = stroke_path(p.stroke_color(ink(s.lane)), s.start, &s.segs);
    }
    if wip_above {
        // The work in progress hangs off HEAD: dashed, in the muted ink.
        p = p
            .line_dash(&[px(g::DASH), px(g::DASH)])
            .stroke_color(color(theme().muted_foreground))
            .begin_path()
            .move_to(x, 0.0)
            .line_to(x, m - geo.edge)
            .stroke()
            .line_dash(&[]);
    }
    let r = g::mark(geo.pitch, merge) / 2.0;
    p = if merge {
        let stroke = g::merge_line(geo.pitch);
        p.begin_path().arc(x, m, r - stroke / 2.0, 0.0, TAU).line_width(stroke).stroke_color(ink(lane)).stroke()
    } else {
        p.begin_path().arc(x, m, r, 0.0, TAU).fill_color(ink(lane)).fill()
    };
    if info.head {
        p = p
            .begin_path()
            .arc(x, m, g::head_ring(geo.pitch, merge), 0.0, TAU)
            .line_width(g::HEAD_RING)
            .stroke_color(color(theme().foreground))
            .stroke();
    }
    p
}

/// The work in progress's graph: a hollow muted ring in HEAD's column,
/// and, when HEAD is the first row, a dashed line down to it.
fn paint_wip(lanes: usize, head: Option<(usize, usize)>) -> Painter {
    let geo = g::geometry(lanes, false, false);
    let lane = head.map_or(0, |(_, l)| l);
    let (x, m) = (geo.x(lane), geo.mid());
    let r = g::node(geo.pitch) / 2.0;
    let muted = color(theme().muted_foreground);
    let mut p = Painter::new()
        .line_cap(LineCap::Round)
        .line_width(g::LINE)
        .stroke_color(muted)
        .begin_path()
        .arc(x, m, r - g::LINE / 2.0, 0.0, TAU)
        .stroke();
    if head.is_some_and(|(at, _)| at == 0) {
        p = p.line_dash(&[px(g::DASH), px(g::DASH)]).begin_path().move_to(x, m + r).line_to(x, t::ROW_H).stroke();
    }
    p
}

/// The first row: the work in progress, with how many files changed how.
fn wip_row(store: Store) -> impl IntoElement {
    let counts = computed(move || {
        store.snapshot.with(|s| {
            let mut c = (0usize, 0usize, 0usize);
            for f in s.unstaged.iter().chain(&s.staged) {
                match f.change {
                    Change::Added | Change::Untracked => c.1 += 1,
                    Change::Deleted => c.2 += 1,
                    _ => c.0 += 1,
                }
            }
            c
        })
    });
    let head = computed(move || head_at(store));
    let selected = move || store.selected.get().is_none();
    let label = move || {
        let (m, a, d) = counts.get();
        let mut parts = vec!["Work in progress".to_owned()];
        for (n, what) in [(m, "modified"), (a, "added"), (d, "deleted")] {
            if n > 0 {
                parts.push(format!("{n} {what}"));
            }
        }
        SharedString::from(parts.join(", "))
    };
    let count = move |glyph: Icon, tone: fn() -> AdaptiveColor, n: fn((usize, usize, usize)) -> usize| {
        view()
            .flex_row()
            .items_center()
            .gap_1()
            .style_when(move || n(counts.get()) == 0, Styled::hidden)
            .child(icon(glyph, 12.0).text_color(tone))
            .child(Type::Meta.apply(text(move || n(counts.get()).to_string())).tabular_nums())
    };
    view()
        .h(px(t::ROW_H))
        .flex_shrink_0()
        .flex_row()
        .items_center()
        .role(AccessibilityRole::Button)
        .label(label)
        .accessibility_state(move || AccessibilityState { selected: selected(), ..AccessibilityState::default() })
        .focusable(false)
        .on_press(move || store.select(None))
        .transition_colors()
        .duration(motion::FAST)
        .hover(|s| s.bg(move || theme().muted))
        .active(|s| s.bg(move || theme().secondary))
        .relative()
        .child(controls::selection_fill(selected, || false))
        .child(
            canvas(move || paint_wip(store.lanes.get(), head.get()))
                .w(move || px(g::width(store.lanes.get())))
                .h(px(t::ROW_H))
                .flex_shrink_0()
                .overflow_hidden()
                .accessibility_elements_hidden(true),
        )
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .flex_row()
                .items_center()
                .gap_3()
                .child(Type::Body.apply(text("Work in progress")).truncate())
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .child(count(Icon::Pencil, t::modified, |c| c.0))
                        .child(count(Icon::Plus, t::added, |c| c.1))
                        .child(count(Icon::Minus, t::deleted, |c| c.2)),
                ),
        )
}

/// The chips of a row: two at most, then `+N`, at most half the column;
/// what does not fit is clipped at the column's edge, never run into the
/// summary.
fn chips_view(chips: &[crate::git::Decoration], lane: usize, selected: impl Fn() -> bool + Copy + 'static) -> View {
    let kind = |k: RefKind| match k {
        RefKind::Local => ChipKind::Local,
        RefKind::Remote => ChipKind::Remote,
        RefKind::Tag => ChipKind::Tag,
    };
    let more = chips.len().saturating_sub(MAX_CHIPS);
    view()
        .flex_row()
        .items_center()
        .gap_1()
        .flex_shrink(1.0)
        .min_w(px(0.0))
        .max_w(percentage(0.5))
        .overflow_hidden()
        .when(chips.is_empty(), Styled::hidden)
        .children(chips.iter().take(MAX_CHIPS).map(|d| ref_chip(kind(d.kind), &d.name, lane, d.head, d.remote_too, selected)))
        .when(more > 0, |v| v.child(Type::Meta.apply(text(format!("+{more}"))).flex_shrink_0()))
}

fn commit_row(store: Store, at: Position, list_focused: Signal<bool>) -> impl IntoElement {
    let info = computed(move || row_info(store, at.index()));
    let field = move |f: fn(&RowInfo) -> SharedString| move || info.with(|i| i.as_ref().map(f).unwrap_or_default());
    let chips = computed(move || info.with(|i| i.as_ref().map(|i| (i.chips.clone(), i.row.lane as usize)).unwrap_or_default()));
    let wip_above = computed(move || at.index() == 0 && store.change_count() > 0);
    // One memo per row: a new selection reruns the bindings of the row it
    // leaves and the row it lands on, not every binding of every row.
    let is_selected = computed(move || store.selected_row.get() == Some(at.index()));
    let selected = move || is_selected.get();
    // Where the message column starts: on the graph past the row's last
    // lane when it has chips, after the graph column otherwise.
    let start = computed(move || {
        let lanes = store.lanes.get();
        info.with(|i| match i {
            Some(i) if !i.chips.is_empty() => g::chips_at(lanes, &i.row, i.head),
            _ => g::width(lanes),
        })
    });

    // The first read's first rows come in as a wave; a commit the user
    // just made drops out of the work in progress. Nothing else moves.
    let index = untracked(|| at.index());
    let arrive = if store.wave() && index < motion::STAGGER_ROWS {
        motion().entering(
            motion::enter(motion::BASE, Easing::EaseOut, &[(MotionChannel::Opacity, 0.0), (MotionChannel::TranslateY, motion::RISE)])
                .timing(|t| t.delay(motion::STAGGER * index as f32)),
        )
    } else {
        motion()
    };
    effect(move || {
        let Some(id) = info.with(|i| i.as_ref().map(|i| i.id.clone())) else { return };
        if untracked(|| at.index()) == 0 && untracked(|| store.landed(&id)) {
            arrive.play(motion::enter(
                motion::BASE,
                Easing::EaseOut,
                &[(MotionChannel::Opacity, 0.0), (MotionChannel::TranslateY, -motion::SLIDE)],
            ));
        }
    });

    view()
        .h(px(t::ROW_H))
        .flex_row()
        .items_center()
        .pr(px(GAP))
        .bind_motion(&arrive)
        .role(AccessibilityRole::Button)
        .label(field(|i| i.label.clone()))
        .accessibility_state(move || AccessibilityState { selected: selected(), ..AccessibilityState::default() })
        .focusable(false)
        .on_press(move || store.select_row(Some(at.index())))
        .on_context_menu(move |e: &ContextMenuEvent| {
            if let Some(commit) = store.commit_at(at.index()) {
                store.select(Some(commit.id.clone()));
                super::commit_menu::open(store, commit, e.page_position);
            }
        })
        .transition_colors()
        .duration(motion::FAST)
        .hover(|s| s.bg(move || theme().muted))
        .active(|s| s.bg(move || theme().secondary))
        .relative()
        .child(controls::selection_fill(selected, move || list_focused.get()))
        // The graph lies under the row's leading edge, the column's full
        // width; the chips sit on it past the row's last lane (where it
        // draws nothing), and the summary starts after the column, or after
        // the chips when they reach further.
        .child(
            canvas(move || {
                let lanes = store.lanes.get();
                let wip = wip_above.get();
                info.with(|i| i.as_ref().map_or_else(Painter::new, |i| paint(i, lanes, wip && i.head)))
            })
            .absolute()
            .top(px(0.0))
            .left(px(0.0))
            .w(move || px(g::width(store.lanes.get())))
            .h(px(t::ROW_H))
            .overflow_hidden()
            .accessibility_elements_hidden(true),
        )
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .flex_row()
                .items_center()
                .gap_2()
                .ml(move || px(start.get()))
                .child(dynamic(move || {
                    let reach = (g::width(store.lanes.get()) - start.get() - CHIP_GAP).max(0.0);
                    chips.with(|(c, lane)| chips_view(c, *lane, selected).min_w(px(reach))).into_element()
                }))
                .child(Type::Body.apply(text(field(|i| i.summary.clone()))).flex_1().min_w(px(0.0)).truncate()),
        )
        .child(
            avatar_bound(field(|i| i.initials.clone()), move || info.with(|i| i.as_ref().map_or(0, |i| i.hue)), AVATAR, Tone::Tint)
                .ml(px(GAP + (AUTHOR_W - AVATAR) / 2.0))
                .mr(px((AUTHOR_W - AVATAR) / 2.0)),
        )
        .child(Type::Meta.apply(text(field(|i| i.date.clone()))).tabular_nums().text_right().w(px(DATE_W)).ml(px(GAP)).flex_shrink_0())
        .child(Type::Mono.apply(text(field(|i| i.short.clone()))).text_right().w(px(ID_W)).ml(px(GAP)).flex_shrink_0())
}

/// Twelve rows of bars while the first read runs: a disc and a line on
/// lane 0, a summary bar of varying length and a date.
fn skeleton_rows() -> impl IntoElement {
    skeleton(view().children((0..12).map(|i| {
        let width = [0.55, 0.4, 0.7, 0.5, 0.62, 0.45][i % 6];
        let geo = g::geometry(1, false, false);
        view()
            .h(px(t::ROW_H))
            .flex_row()
            .items_center()
            .pr(px(GAP))
            .child(
                canvas(move || {
                    let (x, m) = (geo.x(0), geo.mid());
                    let ink = color(t::skeleton());
                    Painter::new()
                        .line_width(g::LINE)
                        .stroke_color(ink)
                        .begin_path()
                        .move_to(x, 0.0)
                        .line_to(x, t::ROW_H)
                        .stroke()
                        .fill_color(ink)
                        .begin_path()
                        .arc(x, m, 3.0, 0.0, TAU)
                        .fill()
                })
                .w(px(g::width(1)))
                .h(px(t::ROW_H))
                .flex_shrink_0(),
            )
            .child(view().flex_1().child(skeleton_bar(percentage(width))))
            .child(view().w(px(DATE_W)).ml(px(GAP)).items_end().child(skeleton_bar(px(64.0))))
            .child(view().w(px(ID_W)).ml(px(GAP)))
    })))
}

/// The list of commits: one stop of Tab, ↑ ↓ within; the selected row
/// shows a ring while it has the keyboard.
fn commit_list(store: Store) -> impl IntoElement {
    let list = element_ref();
    let focused = signal(false);
    // Asked for when the in-progress banner went with the focus in it.
    let me = element_ref();
    effect(move || {
        if store.focus().history.get() {
            me.focus();
        }
    });
    // The rows in full view, to scroll only when the selection leaves them.
    let visible = stored(None::<(usize, usize)>);
    effect(move || {
        let Some(id) = store.focus().reveal.get() else { return };
        let Some(row) = store.row_of(&id) else { return };
        let shown = visible.with(|v| v.is_some_and(|(a, b)| (a..=b).contains(&row)));
        if !shown {
            let above = visible.with(|v| v.is_some_and(|(a, _)| row < a));
            list.scroll_to_index(row as u32, percentage(if above { 0.0 } else { 1.0 }), px(0.0), !reduce_motion());
        }
    });
    let keys = KeyOptions { when: nsh_core::keymap::When::NotEditing, ..KeyOptions::default() };
    let prefs = crate::prefs::prefs();
    // Not while Settings covers the repository.
    let browsing = move || {
        !prefs.shown.get_untracked() && store.prompt.with_untracked(Option::is_none) && store.diff.with_untracked(Option::is_none)
    };
    on_key_with("down", keys, move |_| {
        if browsing() {
            store.step_selection(1);
        }
    });
    on_key_with("up", keys, move |_| {
        if browsing() {
            store.step_selection(-1);
        }
    });
    on_key_with("mod+down", keys, move |_| {
        if browsing() {
            store.select_end(true);
        }
    });
    on_key_with("mod+up", keys, move |_| {
        if browsing() {
            store.select_end(false);
        }
    });
    on_key_with("enter", keys, move |_| {
        // Only while the history has the keyboard: elsewhere Return is
        // the focused control's.
        if focused.get_untracked()
            && browsing()
            && let Some(c) = store.selected_commit.get_untracked()
        {
            store.open_diff(DiffSource::Commit { id: c.id, parent: c.parents.first().cloned(), path: None });
        }
    });
    let viewability = Viewability { item_visible_threshold: Some(Percentage(1.0)), ..Viewability::default() };
    view()
        .flex_1()
        .min_h(px(0.0))
        .focusable(true)
        .element_ref(&me)
        .role(AccessibilityRole::List)
        .label("History")
        .on_focus(move || focused.set(true))
        .on_blur(move || focused.set(false))
        .child(
            virtual_list(move || store.snapshot.with(|s| s.commits.len()), move |at| commit_row(store, at, focused))
                .keys(move || store.snapshot.with(|s| s.commits.iter().map(|c| c.id.clone()).collect::<Vec<_>>()))
                .estimated_item_size(px(t::ROW_H))
                .viewability(viewability)
                .on_viewable_items_change(move |v: &ViewableItems| {
                    visible.replace(v.viewable);
                })
                // Near the end of a history cut at its page: the next page.
                .on_load_more(move || store.load_more())
                .footer(older_commits(store))
                .element_ref(&list)
                .flex_1(),
        )
}

/// Under the last row while older commits may follow: a quiet line that
/// the next page is coming (it loads as the list nears its end).
fn older_commits(store: Store) -> impl IntoElement {
    let more = computed(move || store.snapshot.with(|s| s.more));
    view()
        .h(px(t::ROW_H))
        .flex_row()
        .items_center()
        .pl(move || px(g::width(store.lanes.get())))
        .style_when(move || !more.get(), Styled::hidden)
        .child(Type::Meta.apply(text("Loading older commits…")))
}

/// What the history pane shows.
#[derive(Clone, Copy, PartialEq)]
enum Shows {
    Loading,
    Failed,
    Empty,
    Commits,
}

pub fn history() -> impl IntoElement {
    let store = store();
    // The wave belongs to the first read only.
    effect(move || {
        if store.loaded.get() {
            set_timeout(
                Duration::from_millis((motion::STAGGER * motion::STAGGER_ROWS as f32 + motion::SLOWER) as u64),
                move || {
                    store.end_wave();
                },
            );
        }
    });
    let shows = computed(move || match (store.loaded.get(), store.load_error.with(Option::is_some)) {
        (false, false) => Shows::Loading,
        (false, true) => Shows::Failed,
        (true, _) if store.snapshot.with(|s| s.commits.is_empty()) => Shows::Empty,
        _ => Shows::Commits,
    });
    view()
        .flex_1()
        .min_w(px(0.0))
        .bg(move || theme().background)
        .child(when(move || store.loaded.get() && store.change_count() > 0, move || wip_row(store)))
        .child(dynamic(move || {
            let shows = shows.get();
            untracked(|| match shows {
                Shows::Loading => view().flex_1().label("Loading history").child(skeleton_rows()).into_element(),
                Shows::Failed => empty_state(
                    "Couldn't read this repository",
                    Type::Title,
                    "Git's message is in the bar above.",
                    Some(controls::button("Try again", Variant::Default, Size::Md, move || store.dismiss_error()).into_element()),
                )
                .into_element(),
                Shows::Empty => empty_state(
                    "No commits yet",
                    Type::Title,
                    "Stage files and write a summary to make the first commit.",
                    None,
                )
                .into_element(),
                Shows::Commits => commit_list(store).into_element(),
            })
        }))
        .min_h(px(size::LIST_ROW))
}

#[cfg(test)]
mod tests {
    use super::format_date;

    #[test]
    fn dates() {
        assert_eq!(format_date(0), "1970-01-01");
        assert_eq!(format_date(951_782_400), "2000-02-29");
        assert_eq!(format_date(1_796_049_487), "2026-11-30");
    }
}
