//! The app's styled controls, in Metro: flat, square, lower-case, one
//! accent. Features compose these; they never style `nsh_base` controls
//! themselves.

use nsh_base::{button, input, theme};
use nsh_core::{element::StyleRefinement, prelude::*};

use super::icons::{Icon, icon};
use super::theme as t;

/// Metro's caption size for dense desktop rows.
pub const SMALL: f32 = 13.0;
/// Body text.
pub const BODY: f32 = 14.0;

fn focus_ring(s: StyleRefinement) -> StyleRefinement {
    s.outline(px(2.0)).outline_color(move || theme().ring)
}

/// An app bar button: a glyph in a ring, its lower-case caption under it.
/// Pressed, the ring fills.
pub fn tool_button(glyph: Icon, label: &'static str, on_press: impl Fn() + 'static) -> nsh_base::ButtonElement {
    button()
        .on_press(on_press)
        .accessibility_label(label)
        .group()
        .items_center()
        .justify_center()
        .gap(px(4.0))
        .px_1()
        .min_w(px(52.0))
        .focus_visible(focus_ring)
        .disabled_style(|s| s.opacity(0.35))
        .child(
            view()
                .size(px(36.0))
                .rounded_full()
                .items_center()
                .justify_center()
                .border(px(2.0))
                .border_color(move || theme().foreground)
                .text_color(move || theme().foreground)
                .group_hover(|s| s.bg(move || theme().secondary))
                .group_active(|s| s.bg(move || theme().foreground).text_color(move || theme().background))
                .child(icon(glyph, 17.0)),
        )
        .child(text(label.to_lowercase()).text_size(px(11.0)).text_color(move || theme().foreground))
}

/// A small square button holding one glyph.
pub fn icon_button(glyph: Icon, label: &'static str, on_press: impl Fn() + 'static) -> nsh_base::ButtonElement {
    button()
        .on_press(on_press)
        .accessibility_label(label)
        .items_center()
        .justify_center()
        .size(px(26.0))
        .text_color(move || theme().muted_foreground)
        .hover(|s| s.text_color(move || theme().foreground))
        .active(|s| s.bg(move || theme().primary).text_color(move || theme().primary_foreground))
        .focus_visible(focus_ring)
        .disabled_style(|s| s.opacity(0.35))
        .child(icon(glyph, 15.0))
}

/// Metro's button: a 2-point frame and a lower-case label; pressed, it
/// fills with the accent. `primary` starts filled.
pub fn text_button(label: impl IntoReactive<SharedString>, primary: bool, on_press: impl Fn() + 'static) -> nsh_base::ButtonElement {
    let label = label.into_reactive();
    button()
        .on_press(on_press)
        .flex_row()
        .items_center()
        .justify_center()
        .h(px(28.0))
        .px_3()
        .border(px(2.0))
        .when(primary, |b| b.border_color(move || theme().primary).bg(move || theme().primary))
        .when(!primary, |b| b.border_color(move || theme().foreground))
        .active(|s| s.bg(move || theme().primary).border_color(move || theme().primary))
        .focus_visible(focus_ring)
        .disabled_style(|s| s.opacity(0.35))
        .child(
            text(move || SharedString::from(label.get().to_lowercase()))
                .text_size(px(BODY))
                .font_weight(FontWeight::SEMIBOLD)
                .when(primary, |t| t.text_color(move || theme().primary_foreground))
                .when(!primary, |t| t.text_color(move || theme().foreground)),
        )
}

/// One of a few lower-case choices, as pivot headers are: the chosen one
/// in the foreground, the others subtle.
pub fn segment(label: &'static str, selected: impl Fn() -> bool + Copy + 'static, on_press: impl Fn() + 'static) -> impl IntoElement {
    button()
        .on_press(on_press)
        .selected(selected)
        .accessibility_label(label)
        .px_1p5()
        .focus_visible(focus_ring)
        .child(
            text(label.to_lowercase())
                .text_size(px(15.0))
                .text_color(move || if selected() { theme().foreground } else { theme().muted_foreground }),
        )
}

/// A collapsible group of the sidebar: a lower-case title in the accent, as
/// a Metro group header, and a count. The body stays mounted and hides.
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
                .gap_2()
                .h(px(34.0))
                .px_3()
                .hover(|s| s.bg(move || theme().muted))
                .focus_visible(focus_ring)
                .child(icon(glyph, 14.0).text_color(move || theme().primary))
                .child(
                    text(title.to_lowercase())
                        .flex_1()
                        .text_size(px(17.0))
                        .font_weight(FontWeight::LIGHT)
                        .text_color(move || theme().primary),
                )
                .child(text(move || count().to_string()).text_size(px(SMALL)).tabular_nums().text_color(move || theme().muted_foreground))
                .child(
                    when(open, || icon(Icon::ChevronDown, 12.0))
                        .otherwise(|| icon(Icon::ChevronRight, 12.0)),
                ),
        )
        .child(view().style_when(move || !open.get(), |s| s.hidden()).child(body))
}

/// A row of the sidebar's lists; the current one has the accent's bar.
pub fn sidebar_row(glyph: Icon, label: impl IntoReactive<SharedString>, current: bool) -> View {
    view()
        .relative()
        .flex_row()
        .items_center()
        .gap_2()
        .h(px(26.0))
        .pl(px(34.0))
        .pr_3()
        .hover(|s| s.bg(move || theme().muted))
        .when(current, |v| {
            v.child(view().absolute().left(px(0.0)).top(px(3.0)).bottom(px(3.0)).w(px(4.0)).bg(move || theme().primary))
        })
        .child(icon(glyph, 13.0).text_color(move || theme().muted_foreground))
        .child(
            text(label)
                .flex_1()
                .min_w(px(0.0))
                .truncate()
                .text_size(px(BODY))
                .when(current, |t| t.font_weight(FontWeight::SEMIBOLD)),
        )
}

/// Metro's text box: a light field with dark ink, white and framed in the
/// accent while it has the focus.
pub fn field(placeholder: &'static str, value: Signal<String>) -> nsh_base::Input {
    metro_input(placeholder).value(move || value.get()).on_change(move |text: &str| value.set(text.to_owned()))
}

/// [`field`]'s look on an input the caller wires.
pub fn metro_input(placeholder: &'static str) -> nsh_base::Input {
    input()
        .placeholder(placeholder)
        .placeholder_color(|| color(t::field_ink()).opacity(0.55))
        .caret_color(|| color(theme().primary))
        .h(px(30.0))
        .px_2()
        .text_size(px(BODY))
        .text_color(t::field_ink)
        .bg(t::field)
        .border(px(2.0))
        .border_color(t::field)
        .focus(|s| s.bg(t::field_focused).border_color(move || theme().primary))
}

/// A square tile of a person's initials, in a color of their e-mail.
pub fn avatar(name: &str, email: &str, size: f32) -> View {
    let initials: String = name.split_whitespace().filter_map(|w| w.chars().next()).take(2).collect::<String>().to_uppercase();
    let hue = email.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b))) as usize;
    view()
        .size(px(size))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .bg(move || t::lane(hue))
        .child(text(initials).text_size(px(size * 0.42)).font_weight(FontWeight::SEMIBOLD).text_color(move || theme().primary_foreground))
}

/// A column header of the history table: lower-case and subtle.
pub fn column_label(label: &'static str) -> Text {
    text(label.to_lowercase()).text_size(px(SMALL)).text_color(move || theme().muted_foreground)
}
