//! The Insights page (docs/design/insights.md): the shown repository's
//! commit statistics in the history's place. A header with the name, the
//! range and scope choosers and Close; then the totals, the commits over
//! time, the top contributors and the weekday by hour activity.

use std::rc::Rc;
use std::time::Duration;

use nsh_base::theme;
use nsh_core::prelude::*;

use crate::shell::details::pane_header;
use crate::stats::{self, Range, Reach, Stats};
use crate::store::{Load, Store, store};
use crate::ui::charts::{self, bar_chart, heatmap};
use crate::ui::controls::{
    Size, Variant, button, empty_state, figure, icon_button, person_row, segments, skeleton, skeleton_bar, skeleton_block, word_segment,
};
use crate::ui::icons::Icon;
use crate::ui::theme::zpx;
use crate::ui::theme::{dock, motion, typography::Type};

/// The chart's height.
const CHART_H: f32 = 160.0;
/// How many contributors are listed.
const TOP: usize = 10;
/// The content's widest: the page reads as a column, not a dashboard.
const MAX_W: f32 = 880.0;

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
    let arrive = motion().entering(motion::fade());
    view().flex_1().min_w(px(0.0)).bind_motion(&arrive).test_id("insights").child(header(store, close)).child(
        scroll().flex_1().child(
            view()
                .px(zpx(12.0))
                .pt(zpx(20.0))
                // The end rises above the floating dock.
                .pb(zpx(dock::CLEARANCE + 16.0))
                .max_w(zpx(MAX_W))
                .opacity(move || if insights.reading.get() && insights.stats.with(|s| matches!(s, Load::Ready(_))) { 0.6_f32 } else { 1.0 })
                .transition_opacity()
                .duration(motion::FAST)
                .child(dynamic(move || {
                    let load = insights.stats.get();
                    untracked(|| body(store, load, grow))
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

fn body(store: Store, load: Load<Rc<Stats>>, grow: AnimatedValue) -> AnyElement {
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
        Load::Ready(s) => content(store, s, grow).into_element(),
    }
}

/// The skeleton while the first read runs: six figures and the chart's
/// bars.
fn loading() -> impl IntoElement {
    let heights = [0.3, 0.55, 0.4, 0.8, 0.6, 0.35, 0.7, 0.5, 0.9, 0.45, 0.65, 0.3, 0.55, 0.75, 0.4, 0.6];
    skeleton(
        view()
            .gap(zpx(32.0))
            .child(
                view()
                    .flex_row()
                    .gap(zpx(32.0))
                    .children((0..6).map(|_| view().gap(zpx(8.0)).child(skeleton_block(zpx(64.0), 24.0)).child(skeleton_bar(zpx(56.0))))),
            )
            .child(
                view().gap(zpx(12.0)).child(skeleton_bar(zpx(120.0))).child(
                    view()
                        .h(zpx(CHART_H))
                        .flex_row()
                        .items_end()
                        .gap(zpx(4.0))
                        .children(heights.map(|h| skeleton_block(zpx(18.0), CHART_H * h))),
                ),
            ),
    )
}

/// A section: its eyebrow, a line under it (Meta), then its body.
fn section(title: &'static str, line: impl IntoReactive<SharedString>, body: impl IntoElement) -> View {
    view()
        .gap(zpx(12.0))
        .child(Type::Eyebrow.apply(text(title)).role(AccessibilityRole::Header))
        .child(Type::Meta.apply(text(line)).number_of_lines(1))
        .child(body)
}

fn content(store: Store, s: Rc<Stats>, grow: AnimatedValue) -> View {
    let day = |d: Option<i32>| SharedString::from(d.map(stats::format_day).unwrap_or_default());
    let (commits, people, first, latest) = (stats::grouped(s.commits), stats::grouped(s.authors.len()), day(s.first), day(s.latest));
    // Three columns of figures: the counts over the dates and tags.
    let cell = |f: View| view().w(percentage(1.0 / 3.0)).pr(zpx(16.0)).child(f);
    let totals = view()
        .flex_row()
        .flex_wrap()
        .gap_y(zpx(20.0))
        .child(cell(figure(move || commits.clone().into(), "Commits")))
        .child(cell(figure(move || people.clone().into(), "Contributors")))
        .child(cell(figure(move || stats::grouped(store.snapshot.with(|s| s.local.len())).into(), "Branches")))
        .child(cell(figure(move || first.clone(), "First commit")))
        .child(cell(figure(move || latest.clone(), "Latest commit")))
        .child(cell(figure(move || stats::grouped(store.snapshot.with(|s| s.tags.len())).into(), "Tags")));

    // Commits over time: the line under the eyebrow says the bar under
    // the pointer, else the chart in a sentence.
    let hovered = signal(None::<usize>);
    let counts: Rc<[usize]> = s.buckets.iter().map(|b| b.count).collect();
    let spoken: Rc<[SharedString]> =
        s.buckets.iter().map(|b| SharedString::from(format!("{}: {}", s.bucket_label(b), stats::commits_text(b.count)))).collect();
    let summary = SharedString::from(format!("Commits over time. {}", s.chart_summary()));
    let line = {
        let s = s.clone();
        let spoken = spoken.clone();
        let summary = s.chart_summary();
        move || SharedString::from(hovered.get().and_then(|i| spoken.get(i).map(ToString::to_string)).unwrap_or_else(|| summary.clone()))
    };
    let chart = section("COMMITS OVER TIME", line, bar_chart(counts, spoken, summary, CHART_H, grow, hovered));

    // The top contributors: a press lists their commits in the history.
    let shown = s.top(TOP).len();
    let people_line = if s.authors.len() > shown {
        format!("The {shown} with the most commits, of {}", stats::grouped(s.authors.len()))
    } else {
        format!("{} by commits", if shown == 1 { "One author".to_owned() } else { format!("All {shown} authors") })
    };
    let rows = view().role(AccessibilityRole::List).label("Top contributors").children(s.top(TOP).iter().map(|a| {
        let share = s.share(a);
        let pct = (share * 100.0).round() as usize;
        let count = stats::grouped(a.commits);
        let spoken = format!("{}, {}, {pct} percent. Show their commits", a.name, stats::commits_text(a.commits));
        let (name, email) = (a.name.clone(), a.email.clone());
        person_row(&a.name, &a.email, &count, share, spoken.into(), move || store.show_author(name.clone(), &email))
    }));
    let contributors = section("TOP CONTRIBUTORS", people_line, rows);

    // Activity: weekday by hour.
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
    let activity = section(
        "ACTIVITY",
        "By weekday and hour, in each author's local time",
        heatmap(&s.heat, days, rows, SharedString::from(format!("Activity by weekday and hour. {}", s.heat_summary()))),
    );

    view().gap(zpx(36.0)).child(totals).child(chart).child(contributors).child(activity.mb(zpx(8.0))).child(
        Type::Meta
            .apply(text("Authors are merged by e-mail, after the repository's .mailmap."))
            .text_color(move || theme().muted_foreground),
    )
}
