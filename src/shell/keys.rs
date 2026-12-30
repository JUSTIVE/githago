//! Window bindings from the keymap (docs/design/shortcuts.md, 9): each is
//! made again when the keymap changes, so a changed key works at once, and
//! none is bound while a shortcut is recorded, so the recorder hears every
//! key first.

use nsh_core::element::desktop::MenuItem;
use nsh_core::prelude::*;

use std::cell::Cell;

use nsh_core::keymap::Keystroke;

use crate::keymap::{Chord, CommandId, SEQUENCE_WAIT};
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
            bind_chord(k, options, handler.clone());
        }
    });
}

thread_local! {
    /// The first key of a sequence that was pressed, which press it was (a
    /// timer clears only its own), and the signal that says a sequence is
    /// waiting (read by the binding that hears the unbound keys).
    static PENDING: Cell<Option<(Keystroke, u64, Signal<bool>)>> = const { Cell::new(None) };
    static PRESSES: Cell<u64> = const { Cell::new(0) };
}

/// Forgets a waiting sequence: anything but its second key cancels it, so
/// whatever else moves the selection or takes a key calls this.
pub fn cancel() {
    if let Some((_, _, armed)) = PENDING.with(Cell::take) {
        armed.try_set(false);
    }
}

/// A sequence's first key was pressed: it waits for the second for
/// [`SEQUENCE_WAIT`], and does nothing meanwhile.
fn arm(first: Keystroke, armed: Signal<bool>) {
    cancel();
    let n = PRESSES.with(|c| {
        c.set(c.get() + 1);
        c.get()
    });
    PENDING.with(|p| p.set(Some((first, n, armed))));
    armed.set(true);
    set_timeout(SEQUENCE_WAIT, move || {
        if PENDING.with(|p| p.get()).is_some_and(|(_, at, _)| at == n) {
            cancel();
        }
    });
}

/// Whether `first` was pressed just before (and forgets it either way).
fn take(first: Keystroke) -> bool {
    let pending = PENDING.with(Cell::take);
    if let Some((_, _, armed)) = pending {
        armed.try_set(false);
    }
    pending.is_some_and(|(k, _, _)| k == first)
}

/// Binds `chord` to `handler` as [`bind`] does a key. A sequence's first key
/// waits; the handler runs when its second comes in time. Any other key
/// between cancels the wait: a bound key (it clears it), a printable key no
/// command binds (heard while the wait lasts, and dropped), or a selection
/// change ([`cancel`]). A chord's keys are its own in the scope
/// (`Keymap::owner`), so no other binding takes them.
pub fn bind_chord(chord: Chord, options: KeyOptions, handler: impl Fn() + Clone + 'static) {
    let text = |k: Keystroke| crate::keymap::binding(k);
    let Some(then) = chord.then else {
        on_key_with(&text(chord.first), options, move |_| {
            cancel();
            handler();
        });
        return;
    };
    let first = chord.first;
    let armed = signal(false);
    // The printable keys nothing binds end a wait. Bound for as long as the
    // sequence is, not only while it waits: the window matches keys against
    // the table it last mounted, and a key typed before a table with this
    // binding came would be dropped unheard, so `g j g` typed fast would
    // still jump (specs/HistoryVimSeqTable.tla). githago has no typeahead
    // to take keys from.
    on_key_char(options, move |_| cancel());
    if then == first {
        on_key_with(&text(first), options, move |_| {
            if take(first) {
                handler();
            } else {
                arm(first, armed);
            }
        });
        return;
    }
    on_key_with(&text(first), options, move |_| arm(first, armed));
    on_key_with(&text(then), options, move |_| {
        if take(first) {
            handler();
        }
    });
}

/// A popup menu's `item` with the key `id` has in the keymap, when a menu
/// may carry it (`commands::carried_by_menu`); read now, as the menu opens.
pub fn menu_shortcut(item: MenuItem, id: CommandId) -> MenuItem {
    match prefs().keymap.with_untracked(|k| k.first(id)).and_then(Chord::single).filter(|k| crate::commands::carried_by_menu(*k)) {
        Some(k) => item.shortcut(&crate::keymap::binding(k)),
        None => item,
    }
}
