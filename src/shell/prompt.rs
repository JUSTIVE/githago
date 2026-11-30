//! The text dialog, as Metro's message box: a band across the top of the
//! window over a dim scrim, swivelling in, with the fields and the
//! buttons in it. Return confirms (in a single-line field), Escape or a
//! press on the scrim cancels.

use nsh_core::prelude::*;
use nsh_metro::message_box;

use crate::store::{Prompt, Store, store};
use crate::ui::controls::metro_input;

fn band(store: Store, prompt: Prompt) -> impl IntoElement {
    let values: Vec<Signal<String>> = prompt.fields.iter().map(|f| signal(f.initial.clone())).collect();
    let confirm = {
        let values = values.clone();
        let on_confirm = prompt.on_confirm.clone();
        std::rc::Rc::new(move || {
            let got: Vec<String> = values.iter().map(|v| v.get_untracked()).collect();
            if got.first().is_some_and(|v| v.trim().is_empty()) {
                return;
            }
            store.prompt.set(None);
            on_confirm(got);
        })
    };
    let close = move || store.prompt.set(None);
    on_key("escape", move |_| close());
    let fields = prompt.fields.iter().zip(values.iter().copied()).enumerate().map(|(i, (field, value))| {
        let submit = confirm.clone();
        metro_input(field.placeholder)
            .value(move || value.get())
            .on_change(move |text: &str| value.set(text.to_owned()))
            .test_id(["prompt-field-0", "prompt-field-1", "prompt-field-2"][i.min(2)])
            .auto_focus(i == 0)
            .multiline(field.multiline)
            .when(!field.multiline, |f| f.on_submit(move |_: &str| submit()))
            .h(px(if field.multiline { 96.0 } else { 34.0 }))
            .max_w(px(560.0))
    });
    let press = confirm.clone();
    message_box(prompt.title.to_lowercase())
        .child(view().gap_3().children(fields))
        .button(prompt.confirm.to_lowercase(), move || press())
        .button("cancel", close)
        .on_dismiss(close)
}

/// The dialog, while one is open.
pub fn prompt_layer() -> impl IntoElement {
    let store = store();
    when(
        move || store.prompt.with(Option::is_some),
        move || {
            view().absolute().top(px(0.0)).bottom(px(0.0)).left(px(0.0)).right(px(0.0)).child(dynamic(move || {
                match store.prompt.get() {
                    Some(p) => untracked(|| band(store, p)).into_element(),
                    None => view().into_element(),
                }
            }))
        },
    )
}
