//! The text dialog over the window: a title, a field or two, Cancel and a
//! confirm button. Return confirms (in a single-line field), Escape cancels.

use nsh_base::{input, theme};
use nsh_core::prelude::*;

use crate::store::{Prompt, Store, store};
use crate::ui::controls::text_button;

fn card(store: Store, prompt: Prompt) -> impl IntoElement {
    let values: Vec<Signal<String>> = prompt.fields.iter().map(|f| signal(f.initial.clone())).collect();
    let confirm = {
        let values = values.clone();
        let on_confirm = prompt.on_confirm.clone();
        move || {
            let got: Vec<String> = values.iter().map(|v| v.get_untracked()).collect();
            if got.first().is_some_and(|v| v.trim().is_empty()) {
                return;
            }
            store.prompt.set(None);
            on_confirm(got);
        }
    };
    let confirm = std::rc::Rc::new(confirm);
    on_key("escape", move |_| store.prompt.set(None));
    let fields = prompt.fields.iter().zip(values.iter().copied()).enumerate().map(|(i, (field, value))| {
        let submit = confirm.clone();
        input()
            .value(move || value.get())
            .on_change(move |text: &str| value.set(text.to_owned()))
            .placeholder(field.placeholder)
            .placeholder_color(|| color(theme().muted_foreground))
            .caret_color(|| color(theme().primary))
            .test_id(["prompt-field-0", "prompt-field-1", "prompt-field-2"][i.min(2)])
            .auto_focus(i == 0)
            .multiline(field.multiline)
            .when(!field.multiline, |f| f.on_submit(move |_: &str| submit()))
            .h(px(if field.multiline { 96.0 } else { 30.0 }))
            .px_2()
            .text_sm()
            .rounded(move || theme().radius)
            .border_1()
            .border_color(move || theme().input)
            .bg(move || theme().background)
            .focus(|s| s.border_color(move || theme().ring))
    });
    let confirm_press = confirm.clone();
    view()
        .w(px(400.0))
        .p_4()
        .gap_3()
        .rounded(px(10.0))
        .border_1()
        .border_color(move || theme().border)
        .bg(move || theme().popover)
        .shadow_lg()
        .role(AccessibilityRole::Dialog)
        .label(prompt.title.clone())
        // A press on the card is not a press on the backdrop.
        .on_press(|| {})
        .child(text(prompt.title.clone()).font_weight(FontWeight::SEMIBOLD))
        .children(fields)
        .child(
            view()
                .flex_row()
                .justify_end()
                .gap_2()
                .child(text_button("Cancel", false, move || store.prompt.set(None)))
                .child(text_button(prompt.confirm, true, move || confirm_press())),
        )
}

/// The dialog, while one is open, over a dimmed window.
pub fn prompt_layer() -> impl IntoElement {
    let store = store();
    when(
        move || store.prompt.with(Option::is_some),
        move || {
            view()
                .absolute()
                .top(px(0.0))
                .bottom(px(0.0))
                .left(px(0.0))
                .right(px(0.0))
                .items_center()
                .justify_center()
                .bg(move || theme().background.opacity(0.55))
                .on_press(move || store.prompt.set(None))
                .child(dynamic(move || match store.prompt.get() {
                    Some(p) => untracked(|| card(store, p)).into_element(),
                    None => view().into_element(),
                }))
        },
    )
}
