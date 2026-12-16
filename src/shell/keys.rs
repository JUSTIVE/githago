//! Window bindings from the keymap (docs/design/shortcuts.md, 9): each is
//! made again when the keymap changes, so a changed key works at once, and
//! none is bound while a shortcut is recorded, so the recorder hears every
//! key first.

use nsh_core::element::desktop::MenuItem;
use nsh_core::prelude::*;

use crate::keymap::CommandId;
use crate::prefs::prefs;

/// Binds every key of `id` to `handler` while the current owner lives:
/// `options` say how each fires. Made again as the keymap changes; no key
/// is bound while a shortcut is recorded.
pub fn bind(id: CommandId, options: KeyOptions, handler: impl Fn() + Clone + 'static) {
    bind_while(id, options, || true, handler);
}

/// [`bind`], made only while `live` holds (read tracked: the keys are made
/// again as it changes). A binding that is not live is not in nsh's keymap
/// at all, so it can never take a key from an older binding of the same
/// key: nsh gives a key to the newest binding that may fire, and a rebind
/// (after any keymap change) makes a binding the newest.
pub fn bind_while(id: CommandId, options: KeyOptions, live: impl Fn() -> bool + 'static, handler: impl Fn() + Clone + 'static) {
    let prefs = prefs();
    effect(move || {
        if prefs.recording.get() || !live() {
            return;
        }
        let keys = prefs.keymap.with(|k| k.keys_of(id).to_vec());
        for k in keys {
            let handler = handler.clone();
            on_key_with(&crate::keymap::binding(k), options, move |_| handler());
        }
    });
}

/// A popup menu's `item` with the key `id` has in the keymap, when a menu
/// may carry it (`commands::carried_by_menu`); read now, as the menu opens.
pub fn menu_shortcut(item: MenuItem, id: CommandId) -> MenuItem {
    match prefs().keymap.with_untracked(|k| k.first(id)).filter(|k| crate::commands::carried_by_menu(*k)) {
        Some(k) => item.shortcut(&crate::keymap::binding(k)),
        None => item,
    }
}
