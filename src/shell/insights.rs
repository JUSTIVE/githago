//! The Insights page (docs/design/insights.md, insights-2.md): the shown
//! repository's statistics in the history's place. A header with the name,
//! the range and scope choosers and Close; then the totals, the commits or
//! lines over time, the top contributors, the most changed files, the
//! weekday by hour activity and the branches and tags. Every bar and
//! heatmap cell says its numbers in a tip, from the pointer or the
//! keyboard. The commit numbers show at once; the lines are counted after
//! them, and each place that needs them holds a skeleton until they land.

use std::rc::Rc;
use std::time::Duration;

use nsh_base::theme;
use nsh_core::prelude::*;

use crate::lines::Changed;
use crate::shell::details::pane_header;
use crate::stats::{self, Group, Measure, Range, Reach, Stats};
use crate::store::{Lens, LinesState, Load, Store, store};
use crate::ui::charts::{self, BarChart, Heatmap, bar_chart, heatmap};
use crate::ui::controls::{
    Size, Variant, branch_row, button, empty_state, figure, figure_rich, icon_button, path_row, person_row_detail, segments, signed_hero,
    skeleton, skeleton_bar, skeleton_block, word_segment,
};
use crate::ui::icons::Icon;
use crate::ui::theme::zpx;
use crate::ui::theme::{self as t, dock, motion, typography::Type};

/// The chart's height.
const CHART_H: f32 = 160.0;
/// How many contributors are listed, and the most (Show all).
const TOP: usize = 10;
const MOST: usize = 200;
/// The content's widest: the page reads as a column, not a dashboard.
const MAX_W: f32 = 880.0;
/// How many recently active branches are listed.
const BRANCHES: usize = 5;

/// How the page's parts fit the column's width (in points at 100 %):
/// figures in two columns under 560, the contributors' lines folded into
/// their Meta line under 600, a narrower share bar under 720.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Fit {
    two_columns: bool,
    fold_lines: bool,
    share_w: f32,
}

impl Fit {
    fn of(width: f32) -> Self {
        Self { two_columns: width < 560.0, fold_lines: width < 600.0, share_w: if width < 720.0 { 120.0 } else { 160.0 } }
    }
}

/// A part that arrives in place: a fade, at once under reduced motion.
fn arrive() -> Motion {
    if reduce_motion() { motion() } else { motion().entering(motion::fade()) }
}

pub(super) fn insights_pane() -> impl IntoElement {
    let store = store();
    let insights = store.insights();
    let close = element_ref();
    super::palette::remember_focus(close);
    // Close has the keyboard as the page opens.
    effect(move || {
        insights.focus.get();
        set_timeout(Duration::ZERO, move || close.focus());
    });
    // The bars rise once, as the first statistics show.
    let grow = animated_value(0.0);
    let grown = stored(false);
    effect(move || {
        if insights.stats.with(|s| matches!(s, Load::Ready(_))) && !grown.replace(true) {
            charts::grow_bars(grow);
        }
    });
    // The column's width, in points at 100 % (wide until it is laid out).
    let width = signal(10_000.0_f32);
    let fit = computed(move || Fit::of(width.get()));
    let arrive = motion().entering(motion::fade());
    view().flex_1().min_w(px(0.0)).bind_motion(&arrive).test_id("insights").child(header(store, close)).child(
        scroll().flex_1().child(
            view()
                .px(zpx(12.0))
                .pt(zpx(20.0))
                // The end rises above the floating dock.
                .pb(zpx(dock::CLEARANCE + 16.0))
                .max_w(zpx(MAX_W))
                .on_layout(move |b: &Bounds<Points>| {
                    let w = (b.size.width.0 / t::z() - 24.0).max(0.0);
                    if (width.get_untracked() - w).abs() >= 0.5 {
                        width.set(w);
                    }
                })
                .opacity(move || if insights.reading.get() && insights.stats.with(|s| matches!(s, Load::Ready(_))) { 0.6_f32 } else { 1.0 })
                .transition_opacity()
                .duration(motion::FAST)
                .child(dynamic(move || {
                    let load = insights.stats.get();
                    untracked(|| body(store, load, grow, fit))
                })),
        ),
    )
}

/// The header: the repository's name, the range and scope, and Close.
fn header(store: Store, close: ElementRef) -> impl IntoElement {
    let insights = store.insights();
    let name = move || SharedString::from(store.snapshot.with(|s| s.name.clone()));
    let range = segments(
        "Range",
        Range::ALL.map(|r| word_segment(r.label(), move || insights.range.get() == r, move || store.set_insights_range(r)).into_element()),
    );
    let reach = segments(
        "Branches",
        Reach::ALL.map(|r| word_segment(r.label(), move || insights.reach.get() == r, move || store.set_insights_reach(r)).into_element()),
    );
    // Two bands: the name and Close, then the choosers, so neither
    // squeezes the name at the history's usual width.
    view()
        .flex_shrink_0()
        .border_b_1()
        .border_color(move || theme().border)
        .child(
            pane_header(false)
                .gap(zpx(12.0))
                .child(
                    view()
                        .flex_row()
                        .items_baseline()
                        .gap(zpx(8.0))
                        .min_w(px(0.0))
                        .flex_shrink(1.0)
                        .child(Type::Title.apply(text(name)).truncate().min_w(px(0.0)).flex_shrink(1.0).role(AccessibilityRole::Header))
                        .child(Type::Meta.apply(text("Insights")).flex_shrink_0()),
                )
                .child(view().flex_1())
                .child(icon_button(Icon::Close, "Close insights", move || store.close_insights()).element_ref(&close)),
        )
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_x(zpx(16.0))
                .gap_y(zpx(4.0))
                .px(zpx(12.0))
                .pb(zpx(8.0))
                .child(range)
                .child(reach),
        )
}

fn body(store: Store, load: Load<Rc<Stats>>, grow: AnimatedValue, fit: Memo<Fit>) -> AnyElement {
    match load {
        Load::Loading => loading().into_element(),
        Load::Failed(e) => empty_state(
            "Couldn't read the statistics",
            Type::Title,
            e,
            Some(button("Try again", Variant::Default, Size::Md, move || store.retry_insights()).into_element()),
        )
        .min_h(zpx(320.0))
        .into_element(),
        Load::Ready(s) if s.commits == 0 => {
            let none = store.snapshot.with_untracked(|s| s.commits.is_empty());
            let range = store.insights().range.get_untracked();
            let (title, hint) = if none {
                ("No commits yet".to_owned(), "Statistics show once the repository has a commit.".to_owned())
            } else {
                (format!("No commits {}", range.phrase()), "Choose a longer range to see more.".to_owned())
            };
            empty_state(title, Type::Title, hint, None).min_h(zpx(320.0)).into_element()
        }
        Load::Ready(s) => content(store, s, grow, fit).into_element(),
    }
}

/// The skeleton while the first read runs: eight figures and the chart's
/// bars.
fn loading() -> impl IntoElement {
    let heights = [0.3, 0.55, 0.4, 0.8, 0.6, 0.35, 0.7, 0.5, 0.9, 0.45, 0.65, 0.3, 0.55, 0.75, 0.4, 0.6];
    let figures = |n: usize| {
        view()
            .flex_row()
            .gap(zpx(32.0))
            .children((0..n).map(|_| view().gap(zpx(8.0)).child(skeleton_block(zpx(64.0), 24.0)).child(skeleton_bar(zpx(56.0)))))
    };
    skeleton(view().gap(zpx(32.0)).child(view().gap(zpx(20.0)).child(figures(4)).child(figures(4))).child(
        view().gap(zpx(12.0)).child(skeleton_bar(zpx(120.0))).child(
            view().h(zpx(CHART_H)).flex_row().items_end().gap(zpx(4.0)).children(heights.map(|h| skeleton_block(zpx(18.0), CHART_H * h))),
        ),
    ))
}

/// A section: its eyebrow, a line under it (Meta), then its body.
fn section(title: impl IntoReactive<SharedString>, line: impl IntoReactive<SharedString>, body: impl IntoElement) -> View {
    view()
        .gap(zpx(12.0))
        .child(Type::Eyebrow.apply(text(title)).role(AccessibilityRole::Header))
        .child(Type::Meta.apply(text(line)).number_of_lines(1))
        .child(body)
}

/// An eyebrow with a chooser at its trailing end (it wraps under it when
/// the column is narrow).
fn eyebrow_row(title: impl IntoReactive<SharedString>, chooser: impl IntoElement) -> View {
    view()
        .flex_row()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_x(zpx(16.0))
        .gap_y(zpx(4.0))
        .child(Type::Eyebrow.apply(text(title)).role(AccessibilityRole::Header))
        .child(chooser)
}

/// A column of the totals: a quarter of the width, a half when narrow.
fn cell(fit: Memo<Fit>, f: View) -> View {
    view().w(move || if fit.get().two_columns { percentage(0.5) } else { percentage(0.25) }).pr(zpx(16.0)).child(f)
}

/// The percentage `n` is of `of`, as a figure's label says: `3 %`,
/// `< 1 %`.
fn percent_text(n: usize, of: usize) -> String {
    if of == 0 || n == 0 {
        return "0 %".to_owned();
    }
    let p = (n as f64 * 100.0 / of as f64).round() as usize;
    if p == 0 { "< 1 %".to_owned() } else { format!("{p} %") }
}

/// A figure that needs the lines: a skeleton block while they are
/// counted, "–" if counting failed, else `value` from them (said with
/// `spoken`).
fn lines_figure(
    store: Store,
    label: &'static str,
    value: impl Fn(&crate::lines::Lines) -> View + Clone + 'static,
    spoken: impl Fn(&crate::lines::Lines) -> String + Clone + 'static,
) -> View {
    let lines = store.insights().lines;
    let say = move || {
        SharedString::from(match lines.get() {
            LinesState::Counting => format!("{label}, counting"),
            LinesState::Failed(_) => format!("{label}, unavailable"),
            LinesState::Ready(l) => format!("{label}, {}", spoken(&l)),
        })
    };
    figure_rich(
        dynamic(move || match lines.get() {
            LinesState::Counting => untracked(|| skeleton(skeleton_block(zpx(80.0), 24.0)).into_element()),
            LinesState::Failed(_) => untracked(|| Type::Hero.apply(text("–")).into_element()),
            LinesState::Ready(l) => untracked(|| view().bind_motion(&arrive()).child(value(&l)).into_element()),
        }),
        say,
        label,
    )
}

fn content(store: Store, s: Rc<Stats>, grow: AnimatedValue, fit: Memo<Fit>) -> View {
    // Another page of numbers: no bar or cell is under the pointer yet.
    store.insights().bar_datum.set(None);
    store.insights().cell_datum.set(None);
    let day = |d: Option<i32>| SharedString::from(d.map(stats::format_day).unwrap_or_default());
    let (commits, people, first, latest) =
        (stats::figure_number(s.commits), stats::figure_number(s.authors.len()), day(s.first), day(s.latest));
    let (commits_said, people_said) = (stats::grouped(s.commits), stats::grouped(s.authors.len()));

    // Two rows of four figures: the counts, then the span.
    let merges_label = format!("Merges · {}", percent_text(s.merges, s.commits));
    let merges_said = format!(
        "Merges, {}, {} percent",
        stats::grouped(s.merges),
        percent_text(s.merges, s.commits).trim_end_matches(" %").replace("< 1", "under 1")
    );
    let merges_n = stats::figure_number(s.merges);
    let totals = view()
        .flex_row()
        .flex_wrap()
        .gap_y(zpx(20.0))
        .child(cell(
            fit,
            figure_rich(
                Type::Hero.apply(text(commits)).tabular_nums().number_of_lines(1),
                move || format!("Commits, {commits_said}").into(),
                "Commits",
            ),
        ))
        .child(cell(
            fit,
            figure_rich(
                Type::Hero.apply(text(people)).tabular_nums().number_of_lines(1),
                move || format!("Contributors, {people_said}").into(),
                "Contributors",
            ),
        ))
        .child(cell(
            fit,
            lines_figure(store, "Lines added", |l| signed_hero("+", stats::figure_number(l.added), t::added), |l| stats::grouped(l.added)),
        ))
        .child(cell(
            fit,
            lines_figure(
                store,
                "Lines removed",
                |l| signed_hero("−", stats::figure_number(l.removed), t::deleted),
                |l| stats::grouped(l.removed),
            ),
        ))
        .child(cell(fit, figure(move || first.clone(), "First commit")))
        .child(cell(fit, figure(move || latest.clone(), "Latest commit")))
        .child(cell(
            fit,
            figure_rich(
                Type::Hero.apply(text(merges_n)).tabular_nums().number_of_lines(1),
                move || merges_said.clone().into(),
                merges_label,
            ),
        ))
        .child(cell(
            fit,
            lines_figure(
                store,
                "Files changed",
                |l| view().child(Type::Hero.apply(text(stats::figure_number(l.files))).tabular_nums().number_of_lines(1)),
                |l| stats::grouped(l.files),
            ),
        ));

    let over_time = over_time(store, &s, grow);
    let contributors = contributors(store, &s, fit);
    let changed = most_changed(store);
    let activity = activity(store, &s);
    let refs = branches_and_tags(store, &s, fit);

    view().gap(zpx(36.0)).child(totals).child(over_time).child(contributors).child(changed).child(activity).child(refs).child(
        Type::Meta
            .apply(text(
                "Authors are merged by e-mail, after the repository's .mailmap. Lines and files count commits that aren't merges; renames count as a delete and an add.",
            ))
            .text_color(move || theme().muted_foreground),
    )
}

/// Commits or Lines over time: bars by week or month, a tip on each.
fn over_time(store: Store, s: &Rc<Stats>, grow: AnimatedValue) -> View {
    let insights = store.insights();
    let (measure, lines) = (insights.measure, insights.lines);
    let datum = insights.bar_datum;
    let counts: Rc<[usize]> = s.buckets.iter().map(|b| b.count).collect();
    let spoken: Rc<[SharedString]> =
        s.buckets.iter().map(|b| SharedString::from(format!("{}: {}", s.bucket_label(b), stats::commits_text(b.count)))).collect();
    let choose = segments(
        "Measure",
        [
            word_segment("Commits", move || measure.get() == Measure::Commits, move || measure.set(Measure::Commits)).into_element(),
            word_segment("Lines", move || measure.get() == Measure::Lines, move || measure.set(Measure::Lines)).into_element(),
        ],
    );
    let title = move || SharedString::from(if measure.get() == Measure::Lines { "LINES OVER TIME" } else { "COMMITS OVER TIME" });
    // The line under the eyebrow: the chart in a sentence (the tip carries
    // the datum), or how far the count has come.
    let percent = insights.lines_percent;
    let line = {
        let s = s.clone();
        move || {
            SharedString::from(match (measure.get(), lines.get()) {
                (Measure::Commits, _) => s.chart_summary(),
                (Measure::Lines, LinesState::Ready(l)) => s.lines_summary(&l),
                (Measure::Lines, LinesState::Counting) => format!("Counting lines… {} %", percent.get()),
                (Measure::Lines, LinesState::Failed(_)) => "Couldn't count lines".to_owned(),
            })
        }
    };
    let ready = computed(move || matches!(lines.get(), LinesState::Ready(_)));
    // The chart is built once: the lines arrive into it (it reads them as
    // it paints and says its tips), so the keyboard's place in it and the
    // tip under the pointer stay as the count finishes.
    let counted: Memo<Option<Rc<crate::lines::Lines>>> = computed(move || match lines.get() {
        LinesState::Ready(l) => Some(l),
        _ => None,
    });
    let bar_lines: Memo<charts::BarLines> = computed(move || counted.with(|c| c.as_ref().map(|l| l.buckets.iter().copied().collect())));
    let chart = {
        let (sc, sm) = (s.clone(), s.clone());
        bar_chart(BarChart {
            commits: counts,
            lines: bar_lines,
            diverging: Rc::new(move || measure.get() == Measure::Lines),
            spoken,
            summary: Rc::new(move || {
                SharedString::from(match (measure.get(), counted.get()) {
                    (Measure::Lines, Some(l)) => format!("Lines over time. {}", sm.lines_summary(&l)),
                    _ => format!("Commits over time. {}", sm.chart_summary()),
                })
            }),
            height: CHART_H,
            grow,
            datum,
            tip: Rc::new(move |i| sc.bar_tip(i, measure.get(), counted.get().as_deref())),
        })
    };
    // Lines wait for the count: a skeleton of diverging bars stands in.
    let waiting = move || measure.get() == Measure::Lines && !ready.get();
    let bars =
        view().child(view().style_when(waiting, Styled::hidden).child(chart)).child(when(waiting, || lines_skeleton().into_element()));
    view().gap(zpx(12.0)).child(eyebrow_row(title, choose)).child(Type::Meta.apply(text(line)).number_of_lines(1)).child(bars)
}

/// The Lines chart while its numbers are counted: 16 diverging bars.
fn lines_skeleton() -> impl IntoElement {
    let ups = [0.3, 0.6, 0.4, 0.8, 0.5, 0.35, 0.7, 0.5, 0.9, 0.45, 0.6, 0.3, 0.55, 0.75, 0.4, 0.6];
    let mid = CHART_H / 2.0;
    skeleton(view().h(zpx(CHART_H)).flex_row().gap(zpx(4.0)).children(ups.map(|u| {
        view()
            .w(zpx(18.0))
            .flex_shrink_0()
            .child(view().h(zpx(mid)).justify_end().child(skeleton_block(zpx(18.0), (mid - 2.0) * u)))
            .child(view().h(zpx(mid)).child(skeleton_block(zpx(18.0), (mid - 2.0) * (1.0 - u) * 0.6 + 4.0)))
    })))
}

/// The top contributors: a press lists their commits in the history.
fn contributors(store: Store, s: &Rc<Stats>, fit: Memo<Fit>) -> View {
    let insights = store.insights();
    let (all, lines) = (insights.all_authors, insights.lines);
    let total = s.authors.len();
    let line = {
        move || {
            SharedString::from(if all.get() {
                if total > MOST {
                    format!("The {MOST} with the most commits, of {}", stats::grouped(total))
                } else {
                    format!("All {} authors by commits", stats::grouped(total))
                }
            } else if total > TOP {
                format!("The {TOP} with the most commits, of {}", stats::grouped(total))
            } else if total == 1 {
                "One author by commits".to_owned()
            } else {
                format!("All {total} authors by commits")
            })
        }
    };
    let rows = {
        let s = s.clone();
        dynamic(move || {
            let (everyone, state, fit) = (all.get(), lines.get(), fit.get());
            untracked(|| {
                let shown = if everyone { MOST } else { TOP };
                let counted = match &state {
                    LinesState::Ready(l) => Some(l.clone()),
                    _ => None,
                };
                let rows = view().role(AccessibilityRole::List).label("Top contributors").children(s.top(shown).iter().enumerate().map(
                    |(i, a)| {
                        let share = s.share(a);
                        let pct = (share * 100.0).round() as usize;
                        let lines_of = counted.as_ref().and_then(|l| l.authors.get(i)).copied();
                        let said_lines = lines_of
                            .map(|(x, y)| format!(", plus {} minus {} lines", stats::grouped(x), stats::grouped(y)))
                            .unwrap_or_default();
                        let spoken = format!(
                            "{}, {}, {pct} percent{said_lines}, from {} to {}. Show their commits",
                            a.name,
                            stats::commits_text(a.commits),
                            stats::format_day(a.first),
                            stats::day_age(s.now, a.latest)
                        );
                        let (name, email) = (a.name.clone(), a.email.clone());
                        // Failed lines leave the column out, as a folded row.
                        let wide = !fit.fold_lines && !matches!(state, LinesState::Failed(_));
                        person_row_detail(
                            &a.name,
                            &a.email,
                            &s.author_span(a),
                            &stats::grouped(a.commits),
                            lines_of,
                            share,
                            spoken.into(),
                            wide,
                            fit.share_w,
                            move || store.show_author(name.clone(), &email),
                        )
                    },
                ));
                let more = (total > TOP).then(|| {
                    let label = if everyone { "Show top 10".to_owned() } else { format!("Show all {}", stats::grouped(total.min(MOST))) };
                    view()
                        .ml(zpx(8.0))
                        .mt(zpx(4.0))
                        .flex_row()
                        .child(button(label, Variant::Ghost, Size::Sm, move || store.toggle_all_authors()))
                });
                view().child(rows).children(more).into_element()
            })
        })
    };
    section("TOP CONTRIBUTORS", line, rows)
}

/// Most changed: files or folders by the commits that touched them.
fn most_changed(store: Store) -> View {
    let insights = store.insights();
    let (group, lines, shown, range) = (insights.group, insights.lines, insights.changed_shown, insights.range);
    let percent = insights.lines_percent;
    let choose = segments(
        "Group",
        [
            word_segment("Files", move || group.get() == Group::Files, move || store.set_changed_group(Group::Files)).into_element(),
            word_segment("Folders", move || group.get() == Group::Folders, move || store.set_changed_group(Group::Folders)).into_element(),
        ],
    );
    let line = move || {
        let phrase = range.get().label().to_lowercase();
        SharedString::from(match lines.get() {
            LinesState::Counting => format!("Counting lines… {} %", percent.get()),
            LinesState::Failed(_) => "Couldn't count lines".to_owned(),
            LinesState::Ready(_) => format!("By the commits that touched them, {phrase}"),
        })
    };
    let rows = dynamic(move || {
        let (state, by, count) = (lines.get(), group.get(), shown.get());
        untracked(|| match state {
            LinesState::Counting => skeleton(view().children((0..5).map(|_| {
                view()
                    .h(zpx(crate::ui::theme::size::LIST_ROW))
                    .px(zpx(8.0))
                    .flex_row()
                    .items_center()
                    .gap(zpx(12.0))
                    .child(skeleton_bar(zpx(220.0)))
                    .child(view().flex_1())
                    .child(skeleton_bar(zpx(120.0)))
            })))
            .into_element(),
            LinesState::Failed(_) => view()
                .flex_row()
                .items_center()
                .gap(zpx(8.0))
                .child(Type::Meta.apply(text("Couldn't count lines")))
                .child(button("Try again", Variant::Ghost, Size::Sm, move || store.retry_lines()))
                .into_element(),
            LinesState::Ready(l) => {
                let list: &[Changed] = if by == Group::Files { &l.top_files } else { &l.top_folders };
                if list.is_empty() {
                    let phrase = range.get_untracked().phrase();
                    return Type::Meta.apply(text(format!("No files changed {phrase}"))).into_element();
                }
                let top = list[0].commits.max(1);
                let visible = count.min(list.len());
                let arrive = if reduce_motion() { motion() } else { motion().entering(motion::rise()) };
                let rows = view()
                    .role(AccessibilityRole::List)
                    .label("Most changed")
                    .children(list[..visible].iter().map(|c| changed_row(store, c, by, top)));
                let more = (list.len() > visible).then(|| {
                    view().ml(zpx(8.0)).mt(zpx(4.0)).flex_row().child(button(
                        format!("Show {} more", crate::store::CHANGED_STEP.min(list.len() - visible)),
                        Variant::Ghost,
                        Size::Sm,
                        move || store.show_more_changed(),
                    ))
                });
                view().bind_motion(&arrive).child(rows).children(more).into_element()
            }
        })
    });
    view().gap(zpx(12.0)).child(eyebrow_row("MOST CHANGED", choose)).child(Type::Meta.apply(text(line)).number_of_lines(1)).child(rows)
}

fn changed_row(store: Store, c: &Changed, by: Group, top: usize) -> AnyElement {
    let (folder, name) = match by {
        Group::Files => c.path.rsplit_once('/').map_or(("", c.path.as_str()), |(d, f)| (&c.path[..=d.len()], f)),
        Group::Folders => {
            let trimmed = c.path.trim_end_matches('/');
            match trimmed.rsplit_once('/') {
                Some((d, _)) => (&c.path[..=d.len()], &c.path[d.len() + 1..]),
                None => ("", c.path.as_str()),
            }
        }
    };
    let said = format!(
        "{}, {}, plus {} minus {} lines",
        c.path,
        stats::commits_text(c.commits),
        stats::grouped(c.added),
        stats::grouped(c.removed)
    );
    let pressable = by == Group::Files && c.exists;
    let spoken = if pressable { format!("{said}. Show its history") } else { said };
    let path = c.path.clone();
    let twin_path = c.path.clone();
    path_row(
        folder,
        name,
        (by == Group::Files && !c.exists).then_some("deleted"),
        c.commits as f32 / top as f32,
        &stats::commits_text(c.commits),
        Some((c.added, c.removed)),
        spoken.into(),
        pressable.then(|| Box::new(move || store.open_file(path.clone(), Lens::History)) as Box<dyn Fn()>),
        // A file's name flies to the file view's header as it opens.
        pressable.then(|| {
            let key = super::flight::open_key(&super::flight::repo_id(store), &twin_path, "");
            Rc::new(move |name| {
                super::flight::twin(
                    store,
                    {
                        let key = key.clone();
                        move || Some(key.clone())
                    },
                    name,
                    true,
                    || false,
                )
                .into_element()
            }) as crate::ui::controls::MakeTwin
        }),
    )
}

/// Activity: weekday by hour, a tip on each cell.
fn activity(store: Store, s: &Rc<Stats>) -> View {
    let rows: [SharedString; 7] = std::array::from_fn(|d| {
        let busiest = s.heat[d].iter().enumerate().max_by_key(|(h, n)| (**n, std::cmp::Reverse(*h))).filter(|(_, n)| **n > 0);
        SharedString::from(match busiest {
            Some((h, n)) => {
                let hours: Vec<String> =
                    s.heat[d].iter().enumerate().filter(|(_, n)| **n > 0).map(|(h, n)| format!("{h}:00 {n}")).collect();
                format!("{}: {}, most at {h}:00 ({n}). {}", stats::WEEKDAYS[d], stats::commits_text(s.day_total(d)), hours.join(", "))
            }
            None => format!("{}: no commits", stats::WEEKDAYS[d]),
        })
    });
    let days = std::array::from_fn(|d| &stats::WEEKDAYS[d][..3]);
    let datum = store.insights().cell_datum;
    let tips = s.clone();
    section(
        "ACTIVITY",
        "By weekday and hour, in each author's local time",
        heatmap(Heatmap {
            heat: s.heat,
            days,
            rows,
            summary: SharedString::from(format!("Activity by weekday and hour. {}", s.heat_summary())),
            datum,
            tip: Rc::new(move |d, h| tips.cell_tip(d, h)),
        }),
    )
    .mb(zpx(8.0))
}

/// Branches and tags: of the repository now, whatever the range. They
/// come from the snapshot's refs (every refresh reads them again), not
/// from the statistics' read; only each tip's date and author are read
/// by sha. The current branch's mark follows the snapshot's HEAD.
fn branches_and_tags(store: Store, s: &Rc<Stats>, fit: Memo<Fit>) -> View {
    let insights = store.insights();
    let (refs, now) = (insights.refs, s.now);
    let head = computed(move || store.snapshot.with(|s| s.head.clone()));
    let body = dynamic(move || {
        let (refs, head) = (refs.get(), head.get());
        untracked(|| {
            let Some(refs) = refs else {
                return skeleton(view().gap(zpx(20.0)).child(skeleton_block(zpx(240.0), 24.0)).child(skeleton_bar(zpx(180.0))))
                    .into_element();
            };
            let stale = refs.stale(now);
            let figures = view()
                .flex_row()
                .flex_wrap()
                .gap_y(zpx(20.0))
                .child(cell(
                    fit,
                    figure(
                        {
                            let n = stats::grouped(refs.local_count());
                            move || n.clone().into()
                        },
                        "Local branches",
                    ),
                ))
                .child(cell(
                    fit,
                    figure(
                        {
                            let n = stats::grouped(refs.remote);
                            move || n.clone().into()
                        },
                        "Remote branches",
                    ),
                ))
                .child(cell(
                    fit,
                    figure(
                        {
                            let n = stats::grouped(refs.tags);
                            move || n.clone().into()
                        },
                        "Tags",
                    ),
                ))
                .child(cell(
                    fit,
                    figure(
                        {
                            let n = stats::grouped(stale);
                            move || n.clone().into()
                        },
                        "Stale · 90+ days",
                    ),
                ));
            let sentence = match &refs.latest_tag {
                Some((name, time)) => format!("Latest tag {name}, {}.", stats::age(now, *time)),
                None if refs.tags > 0 => "Reading tags…".to_owned(),
                None => "No tags yet.".to_owned(),
            };
            let rows = view().role(AccessibilityRole::List).label("Recently active branches").children(
                refs.local.iter().take(BRANCHES).map(|b| {
                    let current = head.as_deref() == Some(b.name.as_str());
                    let age = stats::age(now, b.time);
                    let spoken = format!(
                        "{}, {}last commit {age} by {}. Show in history",
                        b.name,
                        if current { "current branch, " } else { "" },
                        b.author
                    );
                    let sha = b.sha.clone();
                    branch_row(&b.name, current, &b.author, &b.email, &age, spoken.into(), move || {
                        store.close_insights();
                        store.select_and_reveal(&sha);
                    })
                }),
            );
            view()
                .gap(zpx(12.0))
                .child(figures)
                .child(Type::Meta.apply(text(sentence)))
                .child(view().child(Type::Meta.apply(text("Most recently active")).mb(zpx(4.0))).child(rows))
                .into_element()
        })
    });
    view().gap(zpx(12.0)).child(eyebrow_row("BRANCHES AND TAGS", Type::Meta.apply(text("Now, whatever the range")))).child(body)
}
