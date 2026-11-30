//! The app's styled controls, flat and quiet: fills instead of borders,
//! no shadows, one accent. Features compose these; they never style
//! `nsh_base` controls themselves.

use nsh_base::{button, input, theme};
use nsh_core::{element::StyleRefinement, prelude::*};

use super::icons::{Icon, icon};
use super::theme as t;

fn focus_ring(s: StyleRefinement) -> StyleRefinement {
    s.outline(px(2.0)).outline_color(move || theme().ring)
}

/// A toolbar action: a glyph over a small caption, no frame; a soft fill
/// under the pointer.
pub fn tool_button(glyph: Icon, label: &'static str, on_press: impl Fn() + 'static) -> nsh_base::ButtonElement {
    button()
        .on_press(on_press)
        .accessibility_label(label)
        .items_center()
        .justify_center()
        .gap(px(3.0))
        .px_2()
        .h(px(42.0))
        .min_w(px(44.0))
        .rounded(move || theme().radius)
        .text_color(move || theme().foreground)
        .hover(|s| s.bg(move || theme().secondary))
        .active(|s| s.opacity(0.6))
        .focus_visible(focus_ring)
        .disabled_style(|s| s.opacity(0.35))
        .child(icon(glyph, 18.0))
        .child(text(label).text_size(px(10.5)).text_color(move || theme().muted_foreground))
}

/// A small square button holding one glyph.
pub fn icon_button(glyph: Icon, label: &'static str, on_press: impl Fn() + 'static) -> nsh_base::ButtonElement {
    button()
        .on_press(on_press)
        .accessibility_label(label)
        .items_center()
        .justify_center()
        .size(px(24.0))
        .rounded(move || theme().radius)
        .text_color(move || theme().muted_foreground)
        .hover(|s| s.bg(move || theme().secondary).text_color(move || theme().foreground))
        .active(|s| s.opacity(0.6))
        .focus_visible(focus_ring)
        .disabled_style(|s| s.opacity(0.35))
        .child(icon(glyph, 15.0))
}

/// [`icon_button`] that says it is working: while `busy` holds, its glyph
/// turns (a half turn per [`t::motion::SPIN_HALF_TURN`], linear) and
/// screen readers hear `busy_label` ("Refreshing") instead of `label`.
/// When `busy` ends the glyph eases on to the next half turn and rests;
/// `glyph` must look the same turned by 180° (the refresh arrows do). Under reduced motion the
/// glyph does not turn; it takes the accent while busy instead. It stays
/// pressable while busy.
pub fn busy_icon_button(
    glyph: Icon,
    label: &'static str,
    busy_label: &'static str,
    busy: impl Fn() -> bool + Copy + 'static,
    on_press: impl Fn() + 'static,
) -> nsh_base::ButtonElement {
    let angle = animated_value(0.0);
    let spin = Animation::timing(&angle, 180.0, Timing::new(t::motion::SPIN_HALF_TURN, Easing::Linear)).looped(None);
    effect(move || {
        let on = busy();
        if on && !reduce_motion() {
            // Each turn runs 0 → 180 from where it started: start at 0
            // (the same look as 180, where a settle ends).
            angle.set(0.0);
            spin.start();
        } else {
            spin.stop();
            // Ease on to the next half turn, where the glyph looks as at rest.
            let at = angle.value();
            spawn(async move {
                let at = at.await.rem_euclid(180.0);
                if at > 0.5 && !busy() {
                    let ms = (t::motion::SPIN_HALF_TURN * (180.0 - at) / 180.0).min(t::motion::BASE);
                    angle.timing(180.0, ms, Easing::EaseOut).await;
                }
                if !busy() || reduce_motion() {
                    angle.set(0.0);
                }
            });
        }
    });
    button()
        .on_press(on_press)
        .accessibility_label(move || Some(SharedString::from(if busy() { busy_label } else { label })))
        .items_center()
        .justify_center()
        .size(px(24.0))
        .rounded(move || theme().radius)
        .text_color(move || theme().muted_foreground)
        .hover(|s| s.bg(move || theme().secondary).text_color(move || theme().foreground))
        .active(|s| s.opacity(0.6))
        .focus_visible(focus_ring)
        .disabled_style(|s| s.opacity(0.35))
        .child(
            icon(glyph, 15.0)
                .bind_transform(nsh_core::TransformKind::Rotate, &angle)
                .style_with(move |s| if busy() && reduce_motion() { s.text_color(move || theme().primary) } else { s }),
        )
}

/// A text button: `primary` is filled with the accent, the other a quiet
/// grey fill. Neither has a border.
pub fn text_button(label: impl IntoReactive<SharedString>, primary: bool, on_press: impl Fn() + 'static) -> nsh_base::ButtonElement {
    button()
        .on_press(on_press)
        .flex_row()
        .items_center()
        .justify_center()
        .gap_1p5()
        .h(px(26.0))
        .px_2p5()
        .rounded(move || theme().radius)
        .when(primary, |b| b.bg(move || theme().primary))
        .when(!primary, |b| b.bg(move || theme().secondary))
        .hover(|s| s.opacity(0.88))
        .active(|s| s.opacity(0.7))
        .focus_visible(focus_ring)
        .disabled_style(|s| s.opacity(0.4))
        .child(
            text(label)
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .when(primary, |t| t.text_color(move || theme().primary_foreground))
                .when(!primary, |t| t.text_color(move || theme().foreground)),
        )
}

/// One of a few choices (Path / Tree): the chosen one on a soft fill.
pub fn segment(glyph: Icon, label: &'static str, selected: impl Fn() -> bool + Copy + 'static, on_press: impl Fn() + 'static) -> impl IntoElement {
    button()
        .on_press(on_press)
        .selected(selected)
        .flex_row()
        .items_center()
        .gap_1p5()
        .h(px(24.0))
        .px_2p5()
        .rounded(move || theme().radius)
        .style_with(move |s| {
            if selected() {
                s.bg(move || theme().secondary).text_color(move || theme().foreground)
            } else {
                s.text_color(move || theme().muted_foreground)
            }
        })
        .hover(|s| s.text_color(move || theme().foreground))
        .focus_visible(focus_ring)
        .child(icon(glyph, 14.0))
        .child(text(label).text_sm())
}

/// A collapsible group of the sidebar: a small upper-case title and a
/// count, no rule under it. The body stays mounted and hides when closed.
pub fn section(
    glyph: Icon,
    title: &'static str,
    count: impl Fn() -> usize + 'static,
    open: Signal<bool>,
    body: impl IntoElement,
) -> View {
    view()
        .pb_1()
        .child(
            button()
                .on_press(move || open.update(|o| *o = !*o))
                .accessibility_label(title)
                .flex_row()
                .items_center()
                .gap_1p5()
                .h(px(30.0))
                .px_3()
                .text_color(move || theme().muted_foreground)
                .hover(|s| s.text_color(move || theme().foreground))
                .focus_visible(focus_ring)
                .child(icon(glyph, 13.0))
                .child(
                    text(title)
                        .flex_1()
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .letter_spacing(px(0.7)),
                )
                .child(text(move || count().to_string()).text_size(px(11.0)).tabular_nums())
                .child(when(open, || icon(Icon::ChevronDown, 11.0)).otherwise(|| icon(Icon::ChevronRight, 11.0))),
        )
        .child(view().style_when(move || !open.get(), |s| s.hidden()).child(body))
}

/// A row of the sidebar's lists; the current one on a soft fill.
pub fn sidebar_row(glyph: Icon, label: impl IntoReactive<SharedString>, current: bool) -> View {
    view()
        .flex_row()
        .items_center()
        .gap_1p5()
        .h(px(26.0))
        .mx_1p5()
        .pl(px(22.0))
        .pr_2()
        .rounded(move || theme().radius)
        .when(current, |v| v.bg(move || theme().sidebar_accent))
        .hover(|s| s.bg(move || theme().sidebar_accent))
        .child(icon(glyph, 13.0).text_color(move || theme().muted_foreground))
        .child(
            text(label)
                .flex_1()
                .min_w(px(0.0))
                .truncate()
                .text_sm()
                .when(current, |t| t.font_weight(FontWeight::MEDIUM)),
        )
}

/// A text field: a grey fill, framed in the accent only while focused.
pub fn field(placeholder: &'static str, value: Signal<String>) -> nsh_base::Input {
    flat_input(placeholder).value(move || value.get()).on_change(move |text: &str| value.set(text.to_owned()))
}

/// [`field`]'s look on an input the caller wires.
pub fn flat_input(placeholder: &'static str) -> nsh_base::Input {
    input()
        .placeholder(placeholder)
        .placeholder_color(|| color(theme().muted_foreground))
        .caret_color(|| color(theme().primary))
        .h(px(28.0))
        .px_2()
        .text_sm()
        .rounded(move || theme().radius)
        .bg(move || theme().secondary)
        .border_1()
        .border_color(move || theme().secondary)
        .focus(|s| s.border_color(move || theme().ring).bg(move || theme().background))
}

/// A round badge of a person's initials, in a color of their e-mail.
pub fn avatar(name: &str, email: &str, size: f32) -> View {
    let initials: String = name.split_whitespace().filter_map(|w| w.chars().next()).take(2).collect::<String>().to_uppercase();
    let hue = email.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b))) as usize;
    view()
        .size(px(size))
        .flex_shrink_0()
        .rounded_full()
        .items_center()
        .justify_center()
        .bg(move || t::lane(hue))
        .child(text(initials).text_size(px(size * 0.42)).font_weight(FontWeight::SEMIBOLD).text_color(move || theme().primary_foreground))
}

/// A rounded square of a name's first letter, in a color of the name: a
/// repository's mark in the tabs.
pub fn monogram(name: &str, size: f32) -> View {
    let letter: String = name.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().collect()).unwrap_or_default();
    let hue = name.bytes().fold(11u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b))) as usize;
    view()
        .size(px(size))
        .flex_shrink_0()
        .rounded(px(size * 0.28))
        .items_center()
        .justify_center()
        .bg(move || t::lane(hue))
        .child(text(letter).text_size(px(size * 0.5)).font_weight(FontWeight::SEMIBOLD).text_color(move || theme().primary_foreground))
}

/// A column header label of the history table.
pub fn column_label(label: &'static str) -> Text {
    text(label).text_size(px(11.0)).letter_spacing(px(0.5)).text_color(move || theme().muted_foreground)
}
