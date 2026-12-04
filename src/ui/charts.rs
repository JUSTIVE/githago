//! Charts (docs/design/insights.md): a bar chart and a heatmap, drawn on
//! a canvas in the lane colours, flat (no gradient, no shadow), with what
//! they show in words for screen readers.

use std::rc::Rc;

use nsh_base::theme;
use nsh_core::prelude::*;

use super::controls::focus_ring;
use super::theme::zpx;
use super::theme::{self as t, motion, radius, typography::Type};

/// The series' colour: the first lane's.
fn series() -> AdaptiveColor {
    t::lane(0)
}

/// A bar chart `height` tall across its parent: one bar per count, the
/// tallest at full height, on a hairline baseline. `grow` (0 to 1) raises
/// the bars from the baseline; the bar under the pointer is `hovered`,
/// the others fade back while one is. ← and → (Home, End) step it from
/// the keyboard once the chart has focus. `spoken` names each bar for
/// screen readers (one element per bar over the canvas), and `summary` is
/// the chart's own name.
pub fn bar_chart(
    counts: Rc<[usize]>,
    spoken: Rc<[SharedString]>,
    summary: SharedString,
    height: f32,
    grow: AnimatedValue,
    hovered: Signal<Option<usize>>,
) -> View {
    let width = signal(0.0_f32);
    let n = counts.len();
    let max = counts.iter().copied().max().unwrap_or(0).max(1);
    let drawn = counts.clone();
    view()
        .relative()
        .h(zpx(height))
        .role(AccessibilityRole::Image)
        .label(summary)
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
                if hovered.get_untracked() != Some(at) {
                    hovered.set(Some(at));
                }
            }
        })
        .on_mouse_leave(move |_: &MouseEvent| hovered.set(None))
        .focusable(n > 0)
        .focus_visible(focus_ring)
        .on_key_down(move |e: &KeyEvent| {
            let m = e.modifiers;
            if n == 0 || m.cmd || m.ctrl || m.alt {
                return;
            }
            if let Some(at) = step_bar(hovered.get_untracked(), n, &e.key) {
                hovered.set(Some(at));
            }
        })
        .on_blur(move || hovered.set(None))
        .child(
            canvas(move || paint_bars(&drawn, max, width.get(), height, hovered.get(), &grow))
                .absolute()
                .top(px(0.0))
                .bottom(px(0.0))
                .left(px(0.0))
                .right(px(0.0))
                .accessibility_elements_hidden(true),
        )
        .child(
            view()
                .absolute()
                .top(px(0.0))
                .bottom(px(0.0))
                .left(px(0.0))
                .right(px(0.0))
                .flex_row()
                .children(spoken.iter().map(|s| view().flex_1().role(AccessibilityRole::Text).label(s.clone()))),
        )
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

fn paint_bars(counts: &[usize], max: usize, width: f32, height: f32, hovered: Option<usize>, grow: &AnimatedValue) -> Painter {
    // Drawn in points at 100 % under the zoom's scale.
    let z = t::z();
    let width = width / z;
    let mut p = Painter::new().scale(z, z);
    if width <= 0.0 || counts.is_empty() {
        return p;
    }
    let base = height - 1.0;
    p = p.fill_color(color(theme().border)).fill_rect(0.0, base, width, 1.0);
    let slot = width / counts.len() as f32;
    let gap = (slot * 0.25).min(4.0);
    // A few buckets (a young repository, a short range) keep bars a bar's
    // width, centred in their slot, not one block across the chart.
    let bar = (slot - gap).clamp(1.0, BAR_MAX);
    let corner = (radius::sm().0 / z).min(bar / 2.0);
    // Raised from the baseline: drawn upward from 0, scaled by `grow`.
    p = p.save().translate(0.0, base).scale(1.0, grow);
    for (i, &c) in counts.iter().enumerate() {
        if c == 0 {
            continue;
        }
        let bh = (c as f32 / max as f32 * (base - 2.0)).max(2.0);
        let ink = match hovered {
            Some(at) if at != i => series().opacity(0.45),
            _ => series(),
        };
        let x = i as f32 * slot + (slot - bar) / 2.0;
        p = p
            .begin_path()
            .round_rect_corners(
                Bounds::new(Point::new(px(x), px(-bh)), Size::new(px(bar), px(bh))),
                Corners { top_left: px(corner), top_right: px(corner), bottom_right: px(0.0), bottom_left: px(0.0) },
            )
            .fill_color(color(ink))
            .fill();
    }
    p.restore()
}

/// The heatmap's cell and the gap between cells.
pub const CELL: f32 = 16.0;
pub const CELL_GAP: f32 = 3.0;
/// Its day labels' column.
pub const DAY_LABEL_W: f32 = 36.0;

/// A weekday by hour heatmap: seven rows of 24 cells, each the series'
/// colour as strong as its share of the busiest cell (an empty one the
/// `secondary` fill), the day's name before each row and the hours 0, 6,
/// 12 and 18 under them. `rows` says each row for screen readers.
pub fn heatmap(heat: &[[usize; 24]; 7], days: [&'static str; 7], rows: [SharedString; 7], summary: SharedString) -> View {
    let max = heat.iter().flatten().copied().max().unwrap_or(0).max(1);
    let heat = *heat;
    let pitch = CELL + CELL_GAP;
    let grid_w = 24.0 * pitch - CELL_GAP;
    let grid_h = 7.0 * pitch - CELL_GAP;
    let hours = view()
        .flex_row()
        .ml(zpx(DAY_LABEL_W))
        .mt(zpx(4.0))
        .accessibility_elements_hidden(true)
        .children([0, 6, 12, 18].map(|h| Type::Meta.apply(text(format!("{h}:00"))).tabular_nums().w(zpx(6.0 * pitch))));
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
                .child(
                    canvas(move || paint_heat(&heat, max))
                        .w(zpx(grid_w))
                        .h(zpx(grid_h))
                        .mt(zpx(CELL_GAP / 2.0))
                        .flex_shrink_0()
                        .accessibility_elements_hidden(true),
                ),
        )
        .child(hours)
}

fn paint_heat(heat: &[[usize; 24]; 7], max: usize) -> Painter {
    let z = t::z();
    let mut p = Painter::new().scale(z, z);
    let pitch = CELL + CELL_GAP;
    let r = (radius::sm().0 / z).min(3.0);
    for (d, hours) in heat.iter().enumerate() {
        for (h, &n) in hours.iter().enumerate() {
            let ink = if n == 0 { theme().secondary } else { series().opacity(0.2 + 0.8 * n as f32 / max as f32) };
            p = p
                .begin_path()
                .round_rect(Bounds::new(Point::new(px(h as f32 * pitch), px(d as f32 * pitch)), Size::new(px(CELL), px(CELL))), px(r))
                .fill_color(color(ink))
                .fill();
        }
    }
    p
}

/// An author's share, as a bar `secondary` to the end with `share` (0 to
/// 1) of it in lane `hue`'s colour, the avatar's.
pub fn share_bar(share: f32, hue: usize) -> View {
    view()
        .h(zpx(4.0))
        .rounded(radius::sm)
        .bg(move || theme().secondary)
        .overflow_hidden()
        .accessibility_elements_hidden(true)
        .child(view().h_full().w(percentage(share.clamp(0.0, 1.0))).rounded(radius::sm).bg(move || t::lane(hue)))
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
    use super::step_bar;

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
}
