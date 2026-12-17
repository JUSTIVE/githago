//! Charts (docs/design/insights.md): a bar chart and a heatmap, drawn on
//! a canvas in the repository's accent, flat (no gradient, no shadow), with what
//! they show in words for screen readers.

use std::rc::Rc;

use nsh_base::theme;
use nsh_core::prelude::*;

use super::controls::{fade_out, focus_ring};
use super::theme::zpx;
use super::theme::{self as t, motion, radius, typography::Type};
use crate::stats::Tip;

/// The series' colour: the shown repository's accent (`primary`, which
/// `theme::install_repo_accent` sets), so Insights reads as that
/// repository's, as its sidebar and rail do.
fn series() -> AdaptiveColor {
    theme().primary
}

/// Each bar's (added, removed) lines, once counted.
pub type BarLines = Option<Rc<[(usize, usize)]>>;

/// What a bar chart draws and says. `lines` is `None` while the lines
/// are counted (the chart then draws commits whatever `diverging` says;
/// the page shows a skeleton in its place); it is read as the chart
/// paints, so the chart is built once and the lines arrive into it.
pub struct BarChart {
    pub commits: Rc<[usize]>,
    /// (added, removed) per bar.
    pub lines: Memo<BarLines>,
    /// Lines (a diverging chart on a middle baseline) rather than commits.
    pub diverging: Rc<dyn Fn() -> bool>,
    /// Each bar in words, for screen readers (one element per bar).
    pub spoken: Rc<[SharedString]>,
    /// The chart's own name.
    pub summary: Rc<dyn Fn() -> SharedString>,
    pub height: f32,
    /// 0 to 1: the bars' rise from the baseline.
    pub grow: AnimatedValue,
    /// The bar under the pointer or the keyboard.
    pub datum: Signal<Option<usize>>,
    /// What its tip says.
    pub tip: Rc<dyn Fn(usize) -> Option<Tip>>,
}

/// A bar chart `height` tall across its parent: one bar per slot, on a
/// hairline baseline: at the bottom for commits (the tallest at full
/// height), in the middle for lines (added rising in `added`, removed
/// falling in `deleted`, on one scale). `grow` raises the bars from the
/// baseline; the bar under the pointer is the `datum`, the others fade
/// back while one is, and a tip says it ([`datum_tip`]). ← and → (Home,
/// End) step it from the keyboard once the chart has focus, Escape clears
/// it. Commits and Lines morph into one another.
pub fn bar_chart(c: BarChart) -> View {
    let BarChart { commits, lines, diverging, spoken, summary, height, grow, datum, tip } = c;
    let width = signal(0.0_f32);
    let n = commits.len();
    // The series morphed from and to, and how far the morph has come.
    let state = signal((untracked(|| diverging()), untracked(|| diverging())));
    let morph = signal(1.0_f32);
    let flight = stored(0_u64);
    {
        let diverging = diverging.clone();
        effect(move || {
            let to = diverging();
            let (from, shown) = state.get_untracked();
            if shown == to {
                return;
            }
            // Cut short, it starts from the series it was nearer to.
            let from = if morph.get_untracked() >= 0.5 { shown } else { from };
            if reduce_motion() {
                batch(|| {
                    state.set((to, to));
                    morph.set(1.0);
                });
            } else {
                state.set((from, to));
                tween(morph, flight);
            }
        });
    }
    let slots: Rc<Vec<ElementRef>> = Rc::new((0..n).map(|_| element_ref()).collect());
    let has_keys = signal(false);
    // Escape clears the datum (the page closes on the next one).
    effect(move || {
        if has_keys.get() && datum.with(Option::is_some) {
            let keys = KeyOptions { for_focus: true, when: nsh_core::keymap::When::Always, ..KeyOptions::default() };
            on_key_with("escape", keys, move |_| datum.set(None));
        }
    });
    let drawn = commits.clone();
    let spoken_value = {
        let tip = tip.clone();
        move || {
            datum
                .get()
                .and_then(|i| tip(i))
                .map(|t| nsh_core::AccessibilityValue { text: Some(t.spoken.into()), ..nsh_core::AccessibilityValue::default() })
        }
    };
    let max_commits = commits.iter().copied().max().unwrap_or(0).max(1);
    let max_lines = computed(move || lines.with(|l| l.as_ref().map_or(1, |l| l.iter().map(|&(a, r)| a.max(r)).max().unwrap_or(0).max(1))));
    let anchors = slots.clone();
    let tip_anchor = move || match datum.get().and_then(|i| anchors.get(i)).and_then(ElementRef::node) {
        Some(id) => nsh_core::overlay::OverlayAnchor::Node(id),
        None => nsh_core::overlay::OverlayAnchor::None,
    };
    let tip_of = move || datum.get().and_then(|i| tip(i));
    view()
        .relative()
        .h(zpx(height))
        .role(AccessibilityRole::Image)
        .label(move || summary())
        .accessibility_value(spoken_value)
        .on_layout(move |b: &Bounds<Points>| {
            let w = b.size.width.0;
            if (width.get_untracked() - w).abs() >= 0.5 {
                width.set(w);
            }
        })
        .on_mouse_move(move |e: &MouseEvent| {
            let w = width.get_untracked();
            if w > 0.0 && n > 0 {
                let at = ((e.position.x.0 / w) * n as f32).floor().clamp(0.0, (n - 1) as f32) as usize;
                if datum.get_untracked() != Some(at) {
                    datum.set(Some(at));
                }
            }
        })
        .on_mouse_leave(move |_: &MouseEvent| datum.set(None))
        .focusable(n > 0)
        .focus_visible(focus_ring)
        .on_key_down(move |e: &KeyEvent| {
            let m = e.modifiers;
            if n == 0 || m.cmd || m.ctrl || m.alt {
                return;
            }
            if let Some(at) = step_bar(datum.get_untracked(), n, &e.key) {
                datum.set(Some(at));
            }
        })
        .on_focus(move || has_keys.set(true))
        .on_blur(move || {
            has_keys.set(false);
            datum.set(None);
        })
        .child(
            canvas(move || {
                let (from, to) = state.get();
                let counted = lines.get();
                paint_bars(&Paint {
                    commits: &drawn,
                    lines: counted.as_deref(),
                    max_commits,
                    max_lines: max_lines.get(),
                    from,
                    to,
                    morph: morph.get(),
                    width: width.get(),
                    height,
                    datum: datum.get(),
                    grow: &grow,
                })
            })
            .absolute()
            .top(px(0.0))
            .bottom(px(0.0))
            .left(px(0.0))
            .right(px(0.0))
            .accessibility_elements_hidden(true),
        )
        .child(view().absolute().top(px(0.0)).bottom(px(0.0)).left(px(0.0)).right(px(0.0)).flex_row().children(
            spoken.iter().zip(slots.iter()).map(|(s, r)| view().flex_1().element_ref(r).role(AccessibilityRole::Text).label(s.clone())),
        ))
        .child(datum_tip(tip_anchor, tip_of))
}

/// Plays `morph` from 0 to 1 over `BASE` (to 1 at once under reduced
/// motion); a newer call takes over.
fn tween(morph: Signal<f32>, flight: Stored<u64>) {
    fn frame(morph: Signal<f32>, flight: Stored<u64>, id: u64, began: std::time::Instant) {
        request_animation_frame(move |at| {
            if flight.with(|f| *f) != id {
                return;
            }
            let p = (at.saturating_duration_since(began).as_secs_f32() * 1000.0 / motion::BASE).clamp(0.0, 1.0);
            // Ease in out.
            morph.set(if p < 0.5 { 2.0 * p * p } else { 1.0 - (-2.0 * p + 2.0).powi(2) / 2.0 });
            if p < 1.0 {
                frame(morph, flight, id, began);
            }
        });
    }
    let id = flight.with(|f| {
        *f += 1;
        *f
    });
    if reduce_motion() {
        morph.set(1.0);
        return;
    }
    morph.set(0.0);
    frame(morph, flight, id, nsh_core::time::now());
}

/// The bar a key moves to from `now` (none yet: → starts at the first,
/// ← at the last), among `n`.
fn step_bar(now: Option<usize>, n: usize, key: &str) -> Option<usize> {
    let last = n.checked_sub(1)?;
    Some(match (key, now) {
        ("ArrowRight", Some(i)) => (i + 1).min(last),
        ("ArrowRight", None) | ("Home", _) => 0,
        ("ArrowLeft", Some(i)) => i.saturating_sub(1),
        ("ArrowLeft", None) | ("End", _) => last,
        _ => return None,
    })
}

/// The widest a bar gets.
const BAR_MAX: f32 = 28.0;

struct Paint<'a> {
    commits: &'a [usize],
    lines: Option<&'a [(usize, usize)]>,
    max_commits: usize,
    max_lines: usize,
    /// Lines (diverging) before and after the morph.
    from: bool,
    to: bool,
    morph: f32,
    width: f32,
    height: f32,
    datum: Option<usize>,
    grow: &'a AnimatedValue,
}

/// A bar's reach above and below its baseline, and the baseline's y, in a
/// series (diverging or commits).
fn extent(p: &Paint<'_>, i: usize, diverging: bool) -> (f32, f32, f32) {
    let h = p.height;
    if diverging {
        let mid = (h / 2.0).floor();
        let (a, r) = p.lines.and_then(|l| l.get(i)).copied().unwrap_or((0, 0));
        let up = if a == 0 { 0.0 } else { (a as f32 / p.max_lines as f32 * (mid - 2.0)).max(2.0) };
        let down = if r == 0 { 0.0 } else { (r as f32 / p.max_lines as f32 * (h - mid - 3.0)).max(2.0) };
        (up, down, mid)
    } else {
        let base = h - 1.0;
        let c = p.commits.get(i).copied().unwrap_or(0);
        let up = if c == 0 { 0.0 } else { (c as f32 / p.max_commits as f32 * (base - 2.0)).max(2.0) };
        (up, 0.0, base)
    }
}

fn paint_bars(p: &Paint<'_>) -> Painter {
    // Drawn in points at 100 % under the zoom's scale.
    let z = t::z();
    let width = p.width / z;
    let mut out = Painter::new().scale(z, z);
    let n = p.commits.len();
    if width <= 0.0 || n == 0 {
        return out;
    }
    let m = p.morph.clamp(0.0, 1.0);
    let lerp = |a: f32, b: f32| a + (b - a) * m;
    // The baseline slides between the two series' as they morph.
    let (_, _, base_from) = extent(p, 0, p.from);
    let (_, _, base_to) = extent(p, 0, p.to);
    let base = lerp(base_from, base_to);
    out = out.fill_color(color(theme().border)).fill_rect(0.0, base.floor(), width, 1.0);
    let slot = width / n as f32;
    let gap = (slot * 0.25).min(4.0);
    // A few buckets (a young repository, a short range) keep bars a bar's
    // width, centred in their slot, not one block across the chart.
    let bar = (slot - gap).clamp(1.0, BAR_MAX);
    let corner = (radius::sm().0 / z).min(bar / 2.0);
    // Raised from the baseline: drawn from 0, scaled by `grow`.
    out = out.save().translate(0.0, base).scale(1.0, p.grow);
    // The series' colours change over at half way.
    let heading = if m < 0.5 { p.from } else { p.to };
    for i in 0..n {
        let (up_a, down_a, _) = extent(p, i, p.from);
        let (up_b, down_b, _) = extent(p, i, p.to);
        let (up, down) = (lerp(up_a, up_b), lerp(down_a, down_b));
        let x = i as f32 * slot + (slot - bar) / 2.0;
        let faded = p.datum.is_some_and(|d| d != i);
        let ink = |c: AdaptiveColor| if faded { c.opacity(0.45) } else { c };
        let mut part = |y: f32, h: f32, ink: AdaptiveColor, top: bool| {
            if h < 0.5 {
                return;
            }
            let (c0, c1) = if top { (corner, 0.0) } else { (0.0, corner) };
            out = std::mem::take(&mut out)
                .begin_path()
                .round_rect_corners(
                    Bounds::new(Point::new(px(x), px(y)), Size::new(px(bar), px(h))),
                    Corners { top_left: px(c0), top_right: px(c0), bottom_right: px(c1), bottom_left: px(c1) },
                )
                .fill_color(color(ink))
                .fill();
        };
        if heading {
            part(-up, up, ink(t::added()), true);
            part(0.0, down, ink(t::deleted()), false);
        } else {
            part(-up, up, ink(series()), true);
            part(0.0, down, ink(series()), false);
        }
    }
    out.restore()
}

/// The heatmap's cell and the gap between cells.
pub const CELL: f32 = 16.0;
pub const CELL_GAP: f32 = 3.0;
/// Its day labels' column.
pub const DAY_LABEL_W: f32 = 36.0;

/// What a heatmap draws and says.
pub struct Heatmap {
    pub heat: [[usize; 24]; 7],
    pub days: [&'static str; 7],
    /// Each row in words, for screen readers.
    pub rows: [SharedString; 7],
    pub summary: SharedString,
    /// The cell under the pointer or the keyboard (weekday 0 Monday, hour).
    pub datum: Signal<Option<(usize, usize)>>,
    pub tip: Rc<dyn Fn(usize, usize) -> Option<Tip>>,
}

/// A weekday by hour heatmap: seven rows of 24 cells, each the series'
/// colour as strong as its share of the busiest cell (an empty one the
/// `secondary` fill), the day's name before each row and the hours 0, 6,
/// 12 and 18 under them. The cell under the pointer or the keyboard (← →
/// by hour, ↑ ↓ by day, Home and End to a row's ends; the first arrow
/// starts at the busiest cell) is outlined and has a tip.
pub fn heatmap(h: Heatmap) -> View {
    let Heatmap { heat, days, rows, summary, datum, tip } = h;
    let max = heat.iter().flatten().copied().max().unwrap_or(0).max(1);
    let busiest =
        (0..7).flat_map(|d| (0..24).map(move |h| (d, h))).max_by_key(|&(d, h)| (heat[d][h], std::cmp::Reverse((d, h)))).unwrap_or((0, 0));
    let pitch = CELL + CELL_GAP;
    let grid_w = 24.0 * pitch - CELL_GAP;
    let grid_h = 7.0 * pitch - CELL_GAP;
    let hours = view()
        .flex_row()
        .ml(zpx(DAY_LABEL_W))
        .mt(zpx(4.0))
        .accessibility_elements_hidden(true)
        .children([0, 6, 12, 18].map(|h| Type::Meta.apply(text(format!("{h}:00"))).tabular_nums().w(zpx(6.0 * pitch))));
    let cells: Rc<Vec<ElementRef>> = Rc::new((0..168).map(|_| element_ref()).collect());
    let has_keys = signal(false);
    effect(move || {
        if has_keys.get() && datum.with(Option::is_some) {
            let keys = KeyOptions { for_focus: true, when: nsh_core::keymap::When::Always, ..KeyOptions::default() };
            on_key_with("escape", keys, move |_| datum.set(None));
        }
    });
    let anchors = cells.clone();
    let tip_anchor = move || match datum.get().and_then(|(d, h)| anchors.get(d * 24 + h)).and_then(ElementRef::node) {
        Some(id) => nsh_core::overlay::OverlayAnchor::Node(id),
        None => nsh_core::overlay::OverlayAnchor::None,
    };
    let tip_of = {
        let tip = tip.clone();
        move || datum.get().and_then(|(d, h)| tip(d, h))
    };
    let spoken_value = {
        let tip = tip.clone();
        move || {
            datum
                .get()
                .and_then(|(d, h)| tip(d, h))
                .map(|t| nsh_core::AccessibilityValue { text: Some(t.spoken.into()), ..nsh_core::AccessibilityValue::default() })
        }
    };
    let grid = view()
        .relative()
        .w(zpx(grid_w))
        .h(zpx(grid_h))
        .mt(zpx(CELL_GAP / 2.0))
        .flex_shrink_0()
        .focusable(true)
        .focus_visible(focus_ring)
        .role(AccessibilityRole::Image)
        .label("Activity by weekday and hour")
        .accessibility_value(spoken_value)
        .on_mouse_move(move |e: &MouseEvent| {
            let z = t::z();
            let h = (e.position.x.0 / (pitch * z)).floor().clamp(0.0, 23.0) as usize;
            let d = (e.position.y.0 / (pitch * z)).floor().clamp(0.0, 6.0) as usize;
            if datum.get_untracked() != Some((d, h)) {
                datum.set(Some((d, h)));
            }
        })
        .on_mouse_leave(move |_: &MouseEvent| datum.set(None))
        .on_key_down(move |e: &KeyEvent| {
            let m = e.modifiers;
            if m.cmd || m.ctrl || m.alt {
                return;
            }
            if let Some(at) = step_cell(datum.get_untracked(), busiest, &e.key) {
                datum.set(Some(at));
            }
        })
        .on_focus(move || has_keys.set(true))
        .on_blur(move || {
            has_keys.set(false);
            datum.set(None);
        })
        .child(
            canvas(move || paint_heat(&heat, max, datum.get()))
                .absolute()
                .top(px(0.0))
                .bottom(px(0.0))
                .left(px(0.0))
                .right(px(0.0))
                .accessibility_elements_hidden(true),
        )
        .children(cells.iter().enumerate().map(|(i, r)| {
            let (d, h) = (i / 24, i % 24);
            view()
                .absolute()
                .left(zpx(h as f32 * pitch))
                .top(zpx(d as f32 * pitch))
                .w(zpx(CELL))
                .h(zpx(CELL))
                .element_ref(r)
                .accessibility_elements_hidden(true)
        }))
        .child(datum_tip(tip_anchor, tip_of));
    view()
        .role(AccessibilityRole::Image)
        .label(summary)
        .child(
            view()
                .flex_row()
                .child(view().w(zpx(DAY_LABEL_W)).children(days.iter().zip(rows).map(|(d, spoken)| {
                    view()
                        .h(zpx(pitch))
                        .justify_center()
                        .role(AccessibilityRole::Text)
                        .label(spoken)
                        .child(Type::Meta.apply(text(*d)).accessibility_elements_hidden(true))
                })))
                .child(grid),
        )
        .child(hours)
}

/// The cell a key moves to from `now` (none yet: any arrow starts at
/// `busiest`).
fn step_cell(now: Option<(usize, usize)>, busiest: (usize, usize), key: &str) -> Option<(usize, usize)> {
    if !matches!(key, "ArrowLeft" | "ArrowRight" | "ArrowUp" | "ArrowDown" | "Home" | "End") {
        return None;
    }
    let Some((d, h)) = now else { return Some(busiest) };
    Some(match key {
        "ArrowLeft" => (d, h.saturating_sub(1)),
        "ArrowRight" => (d, (h + 1).min(23)),
        "ArrowUp" => (d.saturating_sub(1), h),
        "ArrowDown" => ((d + 1).min(6), h),
        "Home" => (d, 0),
        _ => (d, 23),
    })
}

/// A heatmap cell's share of the accent: 15 % for one commit up to 100 %
/// for the busiest cell, along a square root, so the quiet hours still
/// stand off the empty ones and the busy ones stand off each other (a
/// straight line left most cells of a repository with one busy hour
/// faint, docs/design/insights.md).
fn heat_alpha(n: usize, max: usize) -> f32 {
    let share = (n as f32 / max.max(1) as f32).clamp(0.0, 1.0);
    0.15 + 0.85 * share.sqrt()
}

fn paint_heat(heat: &[[usize; 24]; 7], max: usize, datum: Option<(usize, usize)>) -> Painter {
    let z = t::z();
    let mut p = Painter::new().scale(z, z);
    let pitch = CELL + CELL_GAP;
    let r = (radius::sm().0 / z).min(3.0);
    for (d, hours) in heat.iter().enumerate() {
        for (h, &n) in hours.iter().enumerate() {
            let ink = if n == 0 { theme().secondary } else { series().opacity(heat_alpha(n, max)) };
            p = p
                .begin_path()
                .round_rect(Bounds::new(Point::new(px(h as f32 * pitch), px(d as f32 * pitch)), Size::new(px(CELL), px(CELL))), px(r))
                .fill_color(color(ink))
                .fill();
        }
    }
    // The datum's cell: a 2 pt outline in the gap round it.
    if let Some((d, h)) = datum {
        let (x, y) = (h as f32 * pitch, d as f32 * pitch);
        p = p
            .begin_path()
            .round_rect(Bounds::new(Point::new(px(x - 1.0), px(y - 1.0)), Size::new(px(CELL + 2.0), px(CELL + 2.0))), px(r + 1.0))
            .line_width(2.0)
            .stroke_color(color(theme().foreground))
            .stroke();
    }
    p
}

/// The tip of a chart's datum (docs/design/insights-2.md, §2.3): a small
/// inverse card above its anchor, 6 clear of it (below when there is no
/// room above), centred on it and 8 from the window's edges. It says the
/// label, the value and up to two notes, and takes no pointer or
/// keyboard: the chart's own `datum` shows its hover or focus. It rises
/// in as it appears and fades out over INSTANT as it goes (at rest, and
/// gone at once, under reduced motion).
pub fn datum_tip(
    anchor: impl Fn() -> nsh_core::overlay::OverlayAnchor + Clone + 'static,
    tip: impl Fn() -> Option<Tip> + 'static,
) -> impl IntoElement {
    let tip = computed(tip);
    // The tip fades out over INSTANT as it goes (the commit that removes
    // it is the next one), and is gone at once under reduced motion.
    let was = stored(false);
    let last: Stored<Option<Tip>> = stored(None);
    when(
        move || {
            let on = tip.with(Option::is_some);
            if was.replace(on) && !on {
                fade_out(motion::INSTANT);
            }
            on
        },
        move || {
            let arrive = if reduce_motion() { motion() } else { motion().entering(motion::rise()) };
            overlay().anchor_to(anchor.clone()).placement(Placement::Top).align(Align::Center).offset(zpx(6.0)).margin(zpx(8.0)).child(
                view()
                    .bind_motion(&arrive)
                    .pointer_events(nsh_core::PointerEvents::None)
                    .accessibility_elements_hidden(true)
                    .test_id("datum-tip")
                    .child(dynamic(move || {
                        // Going away, it keeps the words it fades out with.
                        let now = tip.get();
                        untracked(|| {
                            if let Some(t) = &now {
                                last.with(|l| *l = Some(t.clone()));
                            }
                            match now.or_else(|| last.with(|l| l.clone())) {
                                Some(t) => tip_card(&t).into_element(),
                                None => view().into_element(),
                            }
                        })
                    })),
            )
        },
    )
}

fn tip_card(tip: &Tip) -> View {
    view()
        .px(zpx(10.0))
        .py(zpx(8.0))
        .gap(zpx(2.0))
        .rounded(radius::md)
        .bg(t::tip)
        .min_w(zpx(112.0))
        .max_w(zpx(240.0))
        .child(Type::Meta.apply(text(tip.label.clone())).text_color(t::tip_muted))
        .child(Type::Heading.apply(text(tip.value.clone())).tabular_nums().text_color(t::tip_foreground))
        .children(tip.notes.iter().take(2).map(|n| Type::Meta.apply(text(n.clone())).text_color(t::tip_muted)))
}

/// An author's share, as a bar `secondary` to the end with `share` (0 to
/// 1) of it in lane `hue`'s colour, the avatar's.
pub fn share_bar(share: f32, hue: usize) -> View {
    bar(share, move || t::lane(hue))
}

/// A path's share, as [`share_bar`] in the repository's accent (the
/// series' colour): a path has no avatar of its own.
pub fn accent_bar(share: f32) -> View {
    bar(share, series)
}

fn bar(share: f32, ink: impl Fn() -> AdaptiveColor + 'static) -> View {
    view()
        .h(zpx(4.0))
        .rounded(radius::sm)
        .bg(move || theme().secondary)
        .overflow_hidden()
        .accessibility_elements_hidden(true)
        .child(view().h_full().w(percentage(share.clamp(0.0, 1.0))).rounded(radius::sm).bg(ink))
}

/// The bars' rise on first show: from the baseline to full height over
/// `SLOW`, at once under reduced motion.
pub fn grow_bars(grow: AnimatedValue) {
    if reduce_motion() {
        grow.set(1.0);
    } else {
        drop(grow.timing(1.0, motion::SLOW, Easing::EaseOut));
    }
}

#[cfg(test)]
mod tests {
    use super::{step_bar, step_cell};

    #[test]
    fn the_keys_step_the_bars_and_stop_at_the_ends() {
        assert_eq!(step_bar(None, 5, "ArrowRight"), Some(0));
        assert_eq!(step_bar(None, 5, "ArrowLeft"), Some(4));
        assert_eq!(step_bar(Some(2), 5, "ArrowRight"), Some(3));
        assert_eq!(step_bar(Some(4), 5, "ArrowRight"), Some(4));
        assert_eq!(step_bar(Some(0), 5, "ArrowLeft"), Some(0));
        assert_eq!(step_bar(Some(2), 5, "Home"), Some(0));
        assert_eq!(step_bar(Some(2), 5, "End"), Some(4));
        assert_eq!(step_bar(Some(2), 5, "a"), None);
        assert_eq!(step_bar(None, 0, "ArrowRight"), None);
    }

    #[test]
    fn the_arrows_step_the_heatmap_from_the_busiest_cell() {
        let busy = (1, 14);
        assert_eq!(step_cell(None, busy, "ArrowLeft"), Some(busy));
        assert_eq!(step_cell(None, busy, "x"), None);
        assert_eq!(step_cell(Some((1, 14)), busy, "ArrowRight"), Some((1, 15)));
        assert_eq!(step_cell(Some((1, 23)), busy, "ArrowRight"), Some((1, 23)));
        assert_eq!(step_cell(Some((0, 0)), busy, "ArrowUp"), Some((0, 0)));
        assert_eq!(step_cell(Some((6, 5)), busy, "ArrowDown"), Some((6, 5)));
        assert_eq!(step_cell(Some((3, 5)), busy, "ArrowDown"), Some((4, 5)));
        assert_eq!(step_cell(Some((3, 5)), busy, "Home"), Some((3, 0)));
        assert_eq!(step_cell(Some((3, 5)), busy, "End"), Some((3, 23)));
    }
}
