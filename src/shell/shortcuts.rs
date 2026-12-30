//! Settings ▸ Shortcuts (docs/design/shortcuts.md): every command with its
//! keys, grouped as the menu bar is, searchable; a press (or Return) on a row
//! records a new key. Every change applies at once and is saved in
//! `keymap.json`, which a hand edit changes while the app runs.

use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use nsh_base::{alert_dialog, theme};
use nsh_core::keymap::{Key, Keystroke, Modifiers, When};
use nsh_core::prelude::*;

use crate::keymap::{self, CommandId, FIXED, Group, Note};
use crate::prefs::Prefs;
use crate::ui::controls::{
    KeyCell, RowActions, RowLine, RowState, ShortcutRow, Size, Variant, button, fixed_row, glide, search_field_with, settings_page as page,
    shortcut_row, tilde,
};
use crate::ui::theme::zpx;
use crate::ui::theme::{motion, typography::Type};

/// What a row's line says.
#[derive(Clone, PartialEq, Eq)]
enum Line {
    /// `key` is `with`'s: Replace or Cancel.
    Conflict {
        key: Keystroke,
        with: CommandId,
    },
    Blocked(String),
    Note(String),
}

/// The page's state, all of it signals: `Copy`, so every closure holds it.
#[derive(Clone, Copy)]
pub(super) struct Ctl {
    prefs: Prefs,
    query: Signal<String>,
    /// The row waiting for keys.
    rec: Signal<Option<CommandId>>,
    /// The modifiers held while it waits.
    held: Signal<Modifiers>,
    /// The line open under a row.
    line: Signal<Option<(CommandId, Line)>>,
    /// The row washed once, after a Replace or a reset took its key.
    flash: Signal<Option<CommandId>>,
    /// The row with the keyboard, and the one the list's Tab stop is on.
    focus: Signal<Option<CommandId>>,
    stop: Signal<Option<CommandId>>,
    search: ElementRef,
    refs: Stored<HashMap<CommandId, ElementRef>>,
    /// The commands the query keeps, in the page's order.
    visible: Memo<Vec<CommandId>>,
    /// The Return that ran Replace is still arriving as the row's press:
    /// that press records nothing (set by it, cleared by the press or soon).
    settled: Stored<bool>,
}

fn no_modifiers() -> Modifiers {
    Modifiers::default()
}

fn any_held(m: Modifiers) -> bool {
    m.ctrl || m.alt || m.shift || m.cmd
}

/// A command's name as a sentence has it (`Pull's`): without its ellipsis.
fn possessive(id: CommandId) -> String {
    format!("{}'s", id.label().trim_end_matches('…'))
}

impl Ctl {
    fn new(prefs: Prefs) -> Self {
        let query = signal(String::new());
        let visible = computed(move || {
            let q = query.get();
            prefs.keymap.with(|km| {
                CommandId::ALL.iter().copied().filter(|c| keymap::matches(&q, c.label(), c.group().name(), km.keys_of(*c))).collect()
            })
        });
        Self {
            prefs,
            query,
            rec: signal(None),
            held: signal(no_modifiers()),
            line: signal(None),
            flash: signal(None),
            focus: signal(None),
            stop: signal(None),
            search: element_ref(),
            settled: stored(false),
            refs: stored(HashMap::new()),
            visible,
        }
    }

    /// Gives `id`'s row the keyboard. Only the Tab stop's row can take it,
    /// so the stop moves to `id` first, and the focus follows once the row
    /// has become focusable (the next frame).
    fn focus_row(self, id: CommandId) {
        self.stop.set(Some(id));
        let refs = self.refs;
        set_timeout(Duration::ZERO, move || {
            if let Some(at) = refs.with(|r| r.get(&id).copied()) {
                at.focus();
            }
        });
    }

    /// Starts recording a key for `id`.
    pub(super) fn start(self, id: CommandId) {
        if self.rec.get_untracked() == Some(id) {
            return;
        }
        glide(motion::FAST);
        batch(|| {
            self.line.set(None);
            self.held.set(no_modifiers());
            self.rec.set(Some(id));
            self.stop.set(Some(id));
        });
        self.focus_row(id);
        announce_for_accessibility(format!(
            "Recording a shortcut for {}. Press keys, or Escape to cancel, Delete to remove.",
            id.label().trim_end_matches('…')
        ));
    }

    /// Shows the modifiers `m` as held (a scene's, and the recorder's).
    pub(super) fn hold(self, m: Modifiers) {
        self.held.set(m);
    }

    pub(super) fn set_query(self, q: &str) {
        self.query.set(q.to_owned());
    }

    fn stop_recording(self) {
        glide(motion::FAST);
        batch(|| {
            self.rec.set(None);
            self.held.set(no_modifiers());
        });
    }

    fn cancel(self) {
        if self.rec.get_untracked().is_some() {
            self.stop_recording();
        }
        if self.line.get_untracked().is_some() {
            glide(motion::FAST);
            self.line.set(None);
        }
    }

    fn washed(self, ids: &[CommandId]) {
        if reduce_motion() {
            return;
        }
        let Some(first) = ids.first().copied() else { return };
        self.flash.set(Some(first));
        let flash = self.flash;
        set_timeout(Duration::from_millis(220), move || flash.set(None));
    }

    /// A key of the recorder: `k` given to `id`, or why not.
    pub(super) fn record(self, id: CommandId, k: Keystroke) {
        if let Some(why) = keymap::blocked(k, id.scope()) {
            glide(motion::BASE);
            self.line.set(Some((id, Line::Blocked(why.clone()))));
            announce_for_accessibility(why);
            return;
        }
        let now = self.prefs.keymap.get_untracked();
        if now.keys_of(id) == [keymap::Chord::from(k)] {
            self.stop_recording();
            self.line.set(None);
            return;
        }
        if let Some(with) = now.owner(k, id.scope(), Some(id)) {
            glide(motion::BASE);
            batch(|| {
                self.rec.set(None);
                self.held.set(no_modifiers());
                self.line.set(Some((id, Line::Conflict { key: k, with })));
            });
            announce_for_accessibility(format!("{} is {} shortcut. Replace or cancel.", keymap::spoken(k), possessive(with)));
            return;
        }
        self.prefs.edit_keymap(|km| {
            let _ = km.assign(id, k);
        });
        self.stop_recording();
        match keymap::note_for(id, k) {
            Some(note) => {
                glide(motion::BASE);
                self.line.set(Some((id, Line::Note(note))));
            }
            None => self.line.set(None),
        }
        announce_for_accessibility(format!("{} is now {}.", id.label().trim_end_matches('…'), keymap::spoken(k)));
    }

    fn remove(self, id: CommandId) {
        self.stop_recording();
        self.line.set(None);
        self.prefs.edit_keymap(|km| km.clear(id));
        announce_for_accessibility(format!("{} has no shortcut.", id.label().trim_end_matches('…')));
    }

    fn reset(self, id: CommandId) {
        let mut lost = Vec::new();
        self.prefs.edit_keymap(|km| lost = km.reset(id));
        self.stop_recording();
        self.line.set(None);
        self.washed(&lost);
        announce_for_accessibility(format!("{} is back to its default.", id.label().trim_end_matches('…')));
    }

    fn replace(self) {
        let Some((id, Line::Conflict { key, .. })) = self.line.get_untracked() else { return };
        let mut lost = Vec::new();
        self.prefs.edit_keymap(|km| lost = km.replace(id, key));
        glide(motion::FAST);
        self.line.set(None);
        self.washed(&lost);
        self.focus_row(id);
        announce_for_accessibility(format!("{} is now {}.", id.label().trim_end_matches('…'), keymap::spoken(key)));
    }

    fn dismiss(self, id: CommandId) {
        self.cancel();
        self.focus_row(id);
    }

    /// Moves the keyboard `by` rows among the ones the query keeps; `None`
    /// goes to the first or last.
    fn step(self, from: CommandId, by: isize) {
        let rows = self.visible.get_untracked();
        let Some(at) = rows.iter().position(|r| *r == from) else { return };
        let to = (at as isize + by).clamp(0, rows.len() as isize - 1) as usize;
        self.focus_row(rows[to]);
    }

    fn first(self) {
        if let Some(first) = self.visible.get_untracked().first().copied() {
            self.focus_row(first);
        }
    }

    fn last(self) {
        if let Some(last) = self.visible.get_untracked().last().copied() {
            self.focus_row(last);
        }
    }

    /// A key down on `id`'s row.
    fn key_down(self, id: CommandId, e: &KeyEvent) {
        let m = e.modifiers;
        if self.rec.get_untracked() == Some(id) {
            self.recorder(id, e);
            return;
        }
        // An open conflict: Return on the row itself is Replace (the
        // buttons, which this row hears too, have their own Return and
        // Space; the row has the keyboard only when `focus` says so).
        if matches!(self.line.get_untracked(), Some((open, Line::Conflict { .. })) if open == id) {
            if self.focus.get_untracked() == Some(id) && !any_held(m) && matches!(e.key.as_ref(), "Enter") {
                // The same Return reaches the row's press next: it must not
                // start a recording on the row just settled.
                self.settled.replace(true);
                let settled = self.settled;
                set_timeout(Duration::from_millis(250), move || {
                    settled.replace(false);
                });
                self.replace();
            }
            return;
        }
        let plain = !any_held(m);
        match e.key.as_ref() {
            "Enter" | " " | "Space" if plain => self.start(id),
            "ArrowDown" if plain => self.step(id, 1),
            "ArrowUp" if plain => self.step(id, -1),
            "PageDown" if plain => self.step(id, 10),
            "PageUp" if plain => self.step(id, -10),
            "Home" if plain => self.first(),
            "End" if plain => self.last(),
            "Backspace" if m.cmd && !m.ctrl && !m.alt && !m.shift => self.reset(id),
            key if plain || (m.shift && !m.ctrl && !m.alt && !m.cmd) => {
                // Typing goes to the search field.
                let mut chars = key.chars();
                if let (Some(c), None) = (chars.next(), chars.next())
                    && !c.is_control()
                {
                    self.query.set(c.to_string());
                    self.search.focus();
                }
            }
            _ => {}
        }
    }

    /// The recorder hears every key while a row waits for one.
    fn recorder(self, id: CommandId, e: &KeyEvent) {
        let m = e.modifiers;
        if keymap::is_modifier_code(&e.code, &e.key) {
            self.held.set(m);
            return;
        }
        let Some(key) = keymap::key_of_event(&e.code, &e.key) else { return };
        let bare = !m.ctrl && !m.alt && !m.cmd;
        match key {
            Key::Escape if bare && !m.shift => return self.dismiss(id),
            Key::Backspace | Key::Delete if bare && !m.shift => return self.remove(id),
            Key::Tab if bare => {
                self.cancel();
                return;
            }
            _ => {}
        }
        self.record(id, Keystroke { modifiers: m, key });
    }

    fn key_up(self, id: CommandId, e: &KeyEvent) {
        if self.rec.get_untracked() == Some(id) && keymap::is_modifier_code(&e.code, &e.key) {
            self.held.set(e.modifiers);
        }
    }
}

/// The note under the title: the page's one sentence, then what the file
/// said, each line rising in.
fn notes(prefs: Prefs) -> impl IntoElement {
    view().mt(zpx(8.0)).gap(zpx(4.0)).child(Type::Meta.apply(text("Press a shortcut to change it. Changes apply at once."))).child(dynamic(
        move || {
            let lines: Vec<Note> = prefs.keymap_notes.get();
            untracked(|| {
                let arrive = motion().entering(motion::rise());
                view()
                    .gap(zpx(4.0))
                    .bind_motion(&arrive)
                    .children(
                        lines
                            .into_iter()
                            .map(|n| {
                                let tone = n.is_error();
                                Type::Meta.apply(text(n.message())).text_color(
                                    move || {
                                        if tone { theme().destructive } else { theme().foreground }
                                    },
                                )
                            })
                            .collect::<Vec<_>>(),
                    )
                    .into_element()
            })
        },
    ))
}

/// Reveals `file` in Finder, or its folder while there is no file yet.
fn reveal(file: std::path::PathBuf) {
    let _ = std::thread::spawn(move || {
        let mut open = std::process::Command::new("open");
        if file.exists() {
            open.arg("-R").arg(&file);
        } else if let Some(dir) = file.parent() {
            let _ = std::fs::create_dir_all(dir);
            open.arg(dir);
        }
        let _ = open.status();
    });
}

pub(super) fn shortcuts(prefs: Prefs) -> View {
    let ctl = Ctl::new(prefs);
    let Ctl { query, rec, line, search, visible, .. } = ctl;
    // Every key is the recorder's while a row waits: no window binding and
    // no menu key is held (`Prefs::recording`).
    effect(move || prefs.recording.set(rec.get().is_some()));
    cleanup(move || prefs.recording.set(false));
    // The newest Escape wins over Settings': while a row records or shows a
    // line, or the field holds a query, it is this page's.
    let search_focused = signal(false);
    effect(move || {
        let busy = rec.get().is_some() || line.get().is_some_and(|(_, l)| matches!(l, Line::Conflict { .. } | Line::Blocked(_)));
        let clears = search_focused.get() && !query.with(String::is_empty);
        if !(busy || clears) {
            return;
        }
        on_key_with("escape", KeyOptions { when: When::Always, ..KeyOptions::default() }, move |_| {
            if rec.get_untracked().is_some() || line.with_untracked(Option::is_some) {
                ctl.cancel();
            } else {
                query.set(String::new());
            }
        });
    });
    // ↓ in the field goes into the first match.
    effect(move || {
        if !search_focused.get() {
            return;
        }
        on_key_with("down", KeyOptions { for_focus: true, when: When::Always, ..KeyOptions::default() }, move |_| ctl.first());
    });

    let changed = computed(move || prefs.keymap.with(keymap::Keymap::changed));
    let field = search_field_with(
        || SharedString::from("Search shortcuts"),
        || SharedString::from("Search shortcuts"),
        || Some(SharedString::from("Finds commands by name, menu or keys")),
        move || query.get(),
        move |t| query.set(t),
        search,
        false,
        search_focused,
    );
    let count = when(
        move || changed.get() > 0,
        move || {
            Type::Meta
                .apply(text(move || SharedString::from(format!("{} changed", changed.get()))))
                .tabular_nums()
                .flex_shrink_0()
                .text_color(move || theme().muted_foreground)
                .label(move || {
                    SharedString::from(match changed.get() {
                        1 => "1 shortcut changed".to_owned(),
                        n => format!("{n} shortcuts changed"),
                    })
                })
        },
    );
    let reset_all = button("Reset all…", Variant::Ghost, Size::Md, move || {
        spawn(async move {
            let answer = alert_dialog()
                .title("Reset all shortcuts?")
                .description("Every shortcut goes back to its default.")
                .cancel("cancel", "Cancel")
                .destructive("ok", "Reset all")
                .show()
                .await;
            if matches!(answer, Ok(r) if r.action.as_deref() == Some("ok")) {
                ctl.cancel();
                prefs.edit_keymap(keymap::Keymap::reset_all);
                announce_for_accessibility("Every shortcut is back to its default.");
            }
        });
    })
    .accessibility_label("Reset all shortcuts…")
    .disabled(move || changed.get() == 0);
    let search_row = view().flex_row().items_center().gap(zpx(8.0)).child(field).child(count).child(reset_all);

    // Each group: its Eyebrow and its rows; hidden, all at once, while the
    // query keeps none of them.
    let fixed_matches = move |f: &keymap::Fixed| {
        let q = query.with(|q| q.trim().to_lowercase());
        q.is_empty()
            || q.split_whitespace().all(|w| [f.label, f.keys, f.spoken, f.reason, "fixed"].iter().any(|t| t.to_lowercase().contains(w)))
    };
    let mut groups: Vec<View> = Group::ALL.iter().map(|g| group_view(&ctl, *g)).collect();
    let fixed_visible = computed(move || FIXED.iter().filter(|f| fixed_matches(f)).count());
    groups.push(
        view()
            .role(AccessibilityRole::Group)
            .label("Fixed")
            .style_when(move || fixed_visible.get() == 0, Styled::hidden)
            .child(eyebrow("FIXED"))
            .children(
                FIXED
                    .iter()
                    .map(|f| {
                        let shown = computed(move || fixed_matches(f));
                        fixed_row(f.label, f.keys, f.reason, f.spoken).style_when(move || !shown.get(), Styled::hidden)
                    })
                    .collect::<Vec<_>>(),
            ),
    );
    let none = computed(move || visible.with(Vec::is_empty) && fixed_visible.get() == 0);
    let list = view()
        .role(AccessibilityRole::List)
        .label("Shortcuts")
        .gap(zpx(24.0))
        .child(when(
            move || none.get(),
            move || {
                Type::Meta
                    .apply(text(move || SharedString::from(format!("No shortcut matches “{}”.", query.with(|q| q.trim().to_owned())))))
                    .text_color(move || theme().muted_foreground)
            },
        ))
        .children(groups);

    let footer = match prefs.keymap_path() {
        Some(file) => {
            let shown = tilde(&file);
            view()
                .flex_row()
                .items_center()
                .gap(zpx(8.0))
                .child(Type::Meta.apply(text("Saved in")).flex_shrink_0().text_color(move || theme().muted_foreground))
                .child(Type::Mono.apply(text(shown)).truncate().min_w(px(0.0)).text_color(move || theme().foreground))
                .child(
                    button("Reveal in Finder", Variant::Ghost, Size::Sm, move || reveal(file.clone()))
                        .accessibility_label("Reveal keymap.json in Finder"),
                )
        }
        None => view().child(Type::Meta.apply(text("Not saved in this run.")).text_color(move || theme().muted_foreground)),
    };
    #[cfg(debug_assertions)]
    super::scene::shortcuts(&ctl);
    page("Shortcuts", notes(prefs), [search_row, list, footer])
}

fn eyebrow(title: &str) -> View {
    view().h(zpx(28.0)).justify_end().pb(zpx(4.0)).child(Type::Eyebrow.apply(text(title.to_owned())).role(AccessibilityRole::Header))
}

fn group_view(ctl: &Ctl, group: Group) -> View {
    let ctl = *ctl;
    let Ctl { visible, .. } = ctl;
    let ids: Vec<CommandId> = CommandId::ALL.iter().copied().filter(|c| c.group() == group).collect();
    let any = {
        let ids = ids.clone();
        computed(move || visible.with(|v| ids.iter().any(|i| v.contains(i))))
    };
    view()
        .role(AccessibilityRole::Group)
        .label(group.name())
        .style_when(move || !any.get(), Styled::hidden)
        .child(eyebrow(&group.name().to_uppercase()))
        .children(ids.into_iter().map(|id| command_row(&ctl, id)).collect::<Vec<_>>())
}

fn command_row(ctl: &Ctl, id: CommandId) -> View {
    let ctl = *ctl;
    let Ctl { prefs, rec, held, line, flash, focus, stop, refs, visible, .. } = ctl;
    let at = element_ref();
    refs.with(|r| r.insert(id, at));
    let shown = computed(move || visible.with(|v| v.contains(&id)));
    let cells = computed(move || -> Vec<KeyCell> {
        if rec.get() == Some(id) {
            let m = held.get();
            return vec![KeyCell::Recording { held: any_held(m).then(|| keymap::held(m)) }];
        }
        prefs.keymap.with(|km| {
            let keys = km.keys_of(id);
            if keys.is_empty() {
                vec![KeyCell::Unbound]
            } else {
                keys.iter().map(|k| KeyCell::Rest { label: keymap::chord_label(*k).into(), changed: km.is_changed(id) }).collect()
            }
        })
    });
    let default_label = computed(move || -> Option<SharedString> {
        prefs.keymap.with(|km| km.is_changed(id).then(|| SharedString::from(keymap::labels(&id.defaults()))))
    });
    let name = id.label().trim_end_matches('…').to_owned();
    let spoken = {
        let name = name.clone();
        computed(move || {
            prefs.keymap.with(|km| {
                let now = keymap::spoken_all(km.keys_of(id));
                let words = if km.is_changed(id) {
                    format!("{name}, {now}, changed from {}", keymap::spoken_all(&id.defaults()))
                } else {
                    format!("{name}, {now}")
                };
                SharedString::from(words)
            })
        })
    };
    let reset_spoken = computed(move || SharedString::from(format!("Reset {name} to {}", keymap::spoken_all(&id.defaults()))));
    let own_line = computed(move || -> Option<RowLine> {
        let (open, shown) = line.get()?;
        if open != id {
            return None;
        }
        Some(match shown {
            Line::Conflict { key, with } => {
                let place = match with.scope() {
                    keymap::Scope::Global => "",
                    keymap::Scope::History => " in the history",
                    keymap::Scope::Diff => " in the diff",
                };
                RowLine::Conflict {
                    text: format!("{} is {} shortcut{place}.", keymap::label(key), possessive(with)).into(),
                    replace: format!("Replace {} shortcut", possessive(with)).into(),
                }
            }
            Line::Blocked(words) => RowLine::Blocked { text: words.into() },
            Line::Note(words) => RowLine::Note { text: words.into() },
        })
    });
    let focused = computed(move || focus.get() == Some(id) || line.with(|l| matches!(l, Some((o, Line::Conflict { .. })) if *o == id)));
    let tab_stop = computed(move || {
        let current = stop.get().filter(|s| visible.with(|v| v.contains(s)));
        current.or_else(|| visible.with(|v| v.first().copied())) == Some(id)
    });
    let recording = computed(move || rec.get() == Some(id));
    let washed = computed(move || flash.get() == Some(id));
    let act = RowActions {
        on_record: Rc::new(move || {
            if !ctl.settled.replace(false) {
                ctl.start(id);
            }
        }),
        on_reset: Rc::new(move || ctl.reset(id)),
        on_remove: Rc::new(move || ctl.remove(id)),
        on_replace: Rc::new(move || ctl.replace()),
        on_cancel: Rc::new(move || ctl.dismiss(id)),
        on_key_down: Rc::new(move |e: &KeyEvent| ctl.key_down(id, e)),
        on_key_up: Rc::new(move |e: &KeyEvent| ctl.key_up(id, e)),
        on_focus: Rc::new(move || {
            batch(|| {
                focus.set(Some(id));
                stop.set(Some(id));
            });
        }),
        on_blur: Rc::new(move || {
            if focus.get_untracked() == Some(id) {
                focus.set(None);
            }
            // A click elsewhere, the window losing the keyboard: cancelled.
            if rec.get_untracked() == Some(id) {
                ctl.cancel();
            }
        }),
    };
    let row = ShortcutRow { label: id.label().into(), cells, default_label, spoken, reset_spoken, at };
    let state = RowState { focused, stop: tab_stop, recording, flash: washed, line: own_line };
    shortcut_row(row, state, act).style_when(move || !shown.get(), Styled::hidden)
}
