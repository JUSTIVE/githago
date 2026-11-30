//! The app's styled controls. Features compose these; they never style
//! `nsh_base` controls themselves.

use nsh_base::{button, input, theme};
use nsh_core::{element::StyleRefinement, prelude::*};

use super::icons::{Icon, icon};
use super::theme as t;

fn focus_ring(s: StyleRefinement) -> StyleRefinement {
    s.outline(px(2.0)).outline_color(move || theme().ring)
}

/// A toolbar action: a caption above its glyph.
pub fn tool_button(glyph: Icon, label: &'static str, on_press: impl Fn() + 'static) -> nsh_base::ButtonElement {
    button()
        .on_press(on_press)
        .accessibility_label(label)
        .items_center()
        .justify_center()
        .gap(px(3.0))
        .px_2()
        .h(px(44.0))
        .min_w(px(46.0))
        .rounded(move || theme().radius)
        .hover(|s| s.bg(move || theme().secondary))
        .active(|s| s.opacity(0.7))
        .focus_visible(focus_ring)
        .disabled_style(|s| s.opacity(0.4))
        .child(text(label).text_xs().text_color(move || theme().muted_foreground))
        .child(icon(glyph, 20.0).text_color(move || theme().foreground))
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
        .active(|s| s.opacity(0.7))
        .focus_visible(focus_ring)
        .child(icon(glyph, 15.0))
}

/// A bordered text button. `primary` fills it with the success tone.
pub fn text_button(label: impl IntoReactive<SharedString>, primary: bool, on_press: impl Fn() + 'static) -> nsh_base::ButtonElement {
    button()
        .on_press(on_press)
        .flex_row()
        .items_center()
        .justify_center()
        .gap_1p5()
        .h(px(26.0))
        .px_2()
        .rounded(move || theme().radius)
        .border_1()
        .when(primary, |b| b.border_color(t::success).bg(t::success_soft))
        .when(!primary, |b| b.border_color(move || theme().input).bg(move || theme().background))
        .hover(|s| s.opacity(0.85))
        .active(|s| s.opacity(0.7))
        .focus_visible(focus_ring)
        .disabled_style(|s| s.opacity(0.5))
        .child(text(label).text_sm().text_color(move || theme().foreground))
}

/// One half of a two-way switch (Path / Tree).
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
        .style_with(move |s| if selected() { s.bg(t::selection()) } else { s })
        .hover(|s| s.bg(move || theme().secondary))
        .focus_visible(focus_ring)
        .child(icon(glyph, 14.0))
        .child(text(label).text_sm())
}

/// A collapsible group of the sidebar: a chevron, a glyph, an upper-case
/// title and a count. The body is kept mounted and hidden when closed.
pub fn section(
    glyph: Icon,
    title: &'static str,
    count: impl Fn() -> usize + 'static,
    open: Signal<bool>,
    body: impl IntoElement,
) -> View {
    view()
        .child(
            button()
                .on_press(move || open.update(|o| *o = !*o))
                .accessibility_label(title)
                .flex_row()
                .items_center()
                .gap_1p5()
                .h(px(32.0))
                .px_2()
                .border_b_1()
                .border_color(move || theme().border)
                .text_color(move || theme().muted_foreground)
                .hover(|s| s.bg(move || theme().secondary))
                .focus_visible(focus_ring)
                .child(when(open, || icon(Icon::ChevronDown, 12.0)).otherwise(|| icon(Icon::ChevronRight, 12.0)))
                .child(icon(glyph, 14.0))
                .child(
                    text(title)
                        .flex_1()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .letter_spacing(px(0.6))
                        .text_color(move || theme().foreground),
                )
                .child(text(move || count().to_string()).text_xs().tabular_nums().text_color(move || theme().primary)),
        )
        .child(view().style_when(move || !open.get(), |s| s.hidden()).child(body))
}

/// A row of the sidebar's lists.
pub fn sidebar_row(glyph: Icon, label: impl IntoReactive<SharedString>, current: bool) -> View {
    view()
        .flex_row()
        .items_center()
        .gap_1p5()
        .h(px(26.0))
        .pl(px(30.0))
        .pr_2()
        .when(current, |v| v.bg(move || theme().sidebar_accent))
        .hover(|s| s.bg(move || theme().secondary))
        .child(icon(glyph, 13.0).text_color(move || theme().muted_foreground))
        .child(text(label).flex_1().min_w(px(0.0)).truncate().text_sm())
}

/// A text field of the app.
pub fn field(placeholder: &'static str, value: Signal<String>) -> nsh_base::Input {
    input()
        .value(move || value.get())
        .on_change(move |text: &str| value.set(text.to_owned()))
        .placeholder(placeholder)
        .placeholder_color(|| color(theme().muted_foreground))
        .caret_color(|| color(theme().primary))
        .h(px(26.0))
        .px_2()
        .text_sm()
        .rounded(move || theme().radius)
        .border_1()
        .border_color(move || theme().input)
        .bg(move || theme().background)
        .focus(|s| s.border_color(move || theme().ring))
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

/// A column header label of the history table.
pub fn column_label(label: &'static str) -> Text {
    text(label).text_size(px(11.0)).letter_spacing(px(0.5)).text_color(move || theme().muted_foreground)
}
