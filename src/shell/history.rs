//! The middle pane: the history as a table of refs, graph, message,
//! author, date and id, with the work in progress on top.

use nsh_base::theme;
use nsh_core::prelude::*;

use crate::git::{Change, Commit};
use crate::graph::Row;
use crate::store::{Store, store};
use crate::ui::controls::{avatar, column_label, icon_button};
use crate::ui::icons::{Icon, icon};
use crate::ui::theme as t;

const REFS_W: f32 = 128.0;
const AUTHOR_W: f32 = 36.0;
const DATE_W: f32 = 96.0;
const ID_W: f32 = 76.0;
/// Lanes a row can draw; wider graphs fold into the last.
const DRAWN_LANES: usize = 8;

fn graph_w(store: Store) -> impl Fn() -> Points + Copy {
    move || px((store.lanes.get() as f32 * t::LANE_W + 8.0).max(64.0))
}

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

fn header(store: Store) -> impl IntoElement {
    view()
        .h(px(30.0))
        .flex_shrink_0()
        .flex_row()
        .items_center()
        .border_b_1()
        .border_color(move || theme().border)
        .child(column_label("BRANCH / TAG").w(px(REFS_W)).pl_3())
        .child(column_label("GRAPH").w(graph_w(store)).pl_1())
        .child(column_label("COMMIT MESSAGE").flex_1().pl_2())
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_1()
                .pr_2()
                .child(icon_button(Icon::Filter, "Filter authors", || {}))
                .child(icon_button(Icon::Clock, "Date", || {}))
                .child(icon_button(Icon::Commit, "Commit id", || {}))
                .child(icon_button(Icon::Settings, "Columns", || {})),
        )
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
    let selected = move || store.selected.get().is_none();
    view()
        .h(px(t::ROW_H))
        .flex_shrink_0()
        .flex_row()
        .items_center()
        .role(AccessibilityRole::Button)
        .label("Work in progress")
        .on_press(move || store.select(None))
        .style_with(move |s| if selected() { s.bg(t::selection()) } else { s })
        .child(view().w(px(REFS_W)))
        .child(
            view().w(graph_w(store)).h_full().items_start().justify_center().pl(px(t::LANE_W / 2.0 - 6.0)).child(
                view()
                    .size(px(12.0))
                    .rounded_full()
                    .border_2()
                    .border_dashed()
                    .border_color(move || t::lane(0)),
            ),
        )
        .child(
            view()
                .flex_1()
                .flex_row()
                .items_center()
                .gap_3()
                .pl_2()
                .child(
                    view()
                        .w(px(120.0))
                        .h(px(20.0))
                        .px_2()
                        .justify_center()
                        .rounded(move || theme().radius)
                        .bg(move || theme().secondary)
                        .child(text("// WIP").text_sm().text_color(move || theme().muted_foreground)),
                )
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .text_sm()
                        .child(icon(Icon::Pencil, 13.0).text_color(t::modified))
                        .child(text(move || counts.get().0.to_string()))
                        .child(icon(Icon::Plus, 13.0).text_color(t::added))
                        .child(text(move || counts.get().1.to_string()))
                        .child(icon(Icon::Minus, 13.0).text_color(t::deleted))
                        .child(text(move || counts.get().2.to_string())),
                ),
        )
}

/// The lanes of one row, as a fixed set of segments that the row's masks
/// show and hide: a recycled cell keeps its views.
fn graph_cell(store: Store, row: Memo<Option<Row>>) -> impl IntoElement {
    let r = move || row.get().unwrap_or_default();
    let half = t::ROW_H / 2.0;
    let center = |i: usize| i as f32 * t::LANE_W + t::LANE_W / 2.0;
    let mut cell = view().relative().w(graph_w(store)).h(px(t::ROW_H)).flex_shrink_0();
    for i in 0..DRAWN_LANES {
        let segment = |top: f32, on: fn(&Row) -> u32| {
            view()
                .absolute()
                .left(px(center(i) - 1.0))
                .top(px(top))
                .w(px(2.0))
                .h(px(half))
                .bg(move || t::lane(i))
                .style_when(move || on(&r()) & (1 << i) == 0, |s| s.hidden())
        };
        cell = cell.child(segment(0.0, |r| r.top)).child(segment(half, |r| r.bottom));
    }
    // The horizontal joining the commit to the lanes it merges or forks.
    let span = move || {
        let r = r();
        if r.links == 0 {
            return None;
        }
        let lo = r.links.trailing_zeros().min(u32::from(r.lane)) as usize;
        let hi = (31 - r.links.leading_zeros()).max(u32::from(r.lane)) as usize;
        let far = if lo < r.lane as usize { lo } else { hi };
        Some((lo.min(DRAWN_LANES - 1), hi.min(DRAWN_LANES - 1), far))
    };
    cell.child(
        view()
            .absolute()
            .top(px(half - 1.0))
            .h(px(2.0))
            .left(move || px(span().map_or(0.0, |(lo, _, _)| center(lo))))
            .w(move || px(span().map_or(0.0, |(lo, hi, _)| center(hi) - center(lo))))
            .bg(move || t::lane(span().map_or(0, |(_, _, far)| far)))
            .style_when(move || span().is_none(), |s| s.hidden()),
    )
    .child(
        view()
            .absolute()
            .top(px(half - 6.0))
            .left(move || px(center((r().lane as usize).min(DRAWN_LANES - 1)) - 6.0))
            .size(px(12.0))
            .rounded_full()
            .border_2()
            .border_color(move || theme().background)
            .bg(move || t::lane(r().lane as usize)),
    )
}

/// The branch and tag names at a commit, as one chip and a count of the rest.
fn refs_cell(commit: Memo<Option<Commit>>) -> impl IntoElement {
    let names = move || {
        commit.with(|c| {
            c.as_ref().map_or_else(Vec::new, |c| {
                c.refs
                    .iter()
                    .map(|r| r.strip_prefix("HEAD -> ").or_else(|| r.strip_prefix("tag: ")).unwrap_or(r).to_owned())
                    .filter(|r| r != "HEAD")
                    .collect::<Vec<_>>()
            })
        })
    };
    let is_head = move || commit.with(|c| c.as_ref().is_some_and(|c| c.refs.iter().any(|r| r.starts_with("HEAD"))));
    view().w(px(REFS_W)).flex_shrink_0().flex_row().items_center().gap_1().pl_2().pr_1().child(
        view()
            .flex_row()
            .items_center()
            .gap_1()
            .px_1p5()
            .h(px(20.0))
            .max_w(px(REFS_W - 12.0))
            .rounded(move || theme().radius)
            .bg(t::ref_chip)
            .text_color(t::ref_chip_ink)
            .style_when(move || names().is_empty(), |s| s.hidden())
            .child(icon(Icon::Check, 12.0).style_when(move || !is_head(), |s| s.hidden()))
            .child(text(move || names().first().cloned().unwrap_or_default()).text_sm().font_weight(FontWeight::MEDIUM).truncate().min_w(px(0.0)))
            .child(
                text(move || {
                    let n = names().len();
                    if n > 1 { format!("+{}", n - 1) } else { String::new() }
                })
                .text_xs()
                .text_color(move || theme().muted_foreground),
            ),
    )
}

fn commit_row(store: Store, at: Position) -> impl IntoElement {
    let commit = computed(move || store.commit_at(at.index()));
    let row = computed(move || store.rows.with(|r| r.get(at.index()).copied()));
    let field = move |f: fn(&Commit) -> String| move || commit.with(|c| c.as_ref().map(f).unwrap_or_default());
    let selected = move || store.selected.get() == Some(at.index());
    view()
        .h(px(t::ROW_H))
        .flex_row()
        .items_center()
        .role(AccessibilityRole::Button)
        .on_press(move || store.select(Some(at.index())))
        .on_context_menu(move |e: &ContextMenuEvent| {
            if let Some(commit) = store.commit_at(at.index()) {
                store.select(Some(at.index()));
                super::commit_menu::open(store, commit, e.page_position);
            }
        })
        .hover(|s| s.bg(move || theme().muted))
        .style_with(move |s| if selected() { s.bg(t::selection()) } else { s })
        .child(refs_cell(commit))
        .child(graph_cell(store, row))
        .child(
            text(field(|c| c.summary.clone()))
                .flex_1()
                .min_w(px(0.0))
                .pl_2()
                .truncate()
                .text_sm(),
        )
        .child(
            view().w(px(AUTHOR_W)).items_center().child(dynamic(move || {
                let (name, email) = commit.with(|c| c.as_ref().map(|c| (c.author.clone(), c.email.clone())).unwrap_or_default());
                untracked(|| avatar(&name, &email, 20.0)).into_element()
            })),
        )
        .child(
            text(field(|c| format_date(c.time)))
                .w(px(DATE_W)).pl_2()
                .text_sm()
                .tabular_nums()
                .text_color(move || theme().muted_foreground),
        )
        .child(
            text(field(|c| c.short_id().to_owned()))
                .w(px(ID_W))
                .text_sm()
                .font_family(move || theme().font_mono.clone().unwrap_or_else(|| "Menlo".into()))
                .text_color(move || theme().muted_foreground),
        )
}

pub fn history() -> impl IntoElement {
    let store = store();
    view()
        .flex_1()
        .min_w(px(0.0))
        .bg(move || theme().background)
        .child(header(store))
        .child(wip_row(store))
        .child(
            virtual_list(move || store.snapshot.with(|s| s.commits.len()), move |at| commit_row(store, at))
                .keys(move || store.snapshot.with(|s| s.commits.iter().map(|c| c.id.clone()).collect::<Vec<_>>()))
                .estimated_item_size(px(t::ROW_H))
                .flex_1(),
        )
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
