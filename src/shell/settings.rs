//! The settings flyout: Metro's own controls for the theme and the accent,
//! which re-skin the whole window as they change.

use nsh_core::prelude::*;
use nsh_metro::{Accent, Mode, Theme, list_picker, settings_flyout, toggle_switch};

use crate::store::Store;

pub fn settings(store: Store) -> impl IntoElement {
    let dark = signal(Theme::get().mode == Mode::Dark);
    let accent = signal(Accent::ALL.iter().position(|a| *a == Theme::get().accent).unwrap_or(0));
    settings_flyout(store.settings_open)
        .title("settings")
        .child(move || {
            view()
                .gap_4()
                .child(toggle_switch(dark).header("dark theme").on_change(move |on| {
                    dark.set(on);
                    Theme::set_mode(if on { Mode::Dark } else { Mode::Light });
                }))
                .child(list_picker(Accent::ALL.iter().map(|a| a.name()), accent).header("accent colour").on_select(
                    move |i| {
                        accent.set(i);
                        Theme::set_accent(Accent::ALL[i]);
                    },
                ))
        })
        .on_dismiss(move || store.settings_open.set(false))
}
