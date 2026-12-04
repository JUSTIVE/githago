//! The text dialog over the window: a title, a field or two, Cancel and a
//! confirm button. Return confirms (in a single-line field), Escape
//! cancels. The card rises from 0.97 and leaves faster.
//!
//! A dialog the user confirms or cancels is gone from the store at once
//! (the first Confirm, Cancel or Escape wins; the rest find nothing open);
//! the layer only keeps its card on screen, inert, while the exit plays.

use nsh_base::theme;
use nsh_core::prelude::*;

use crate::store::{Prompt, Store};
use crate::ui::controls::{Size, Variant, button, field_error, flat_input};
use crate::ui::theme::zpx;
use crate::ui::theme::{motion, radius, typography::Type};

/// A field's own check, as it reads now: its error, or a note.
type Checked = Result<Option<String>, String>;

/// The dialog's motions, made by the window, and the dialog on screen:
/// the open one, or the one whose exit is playing.
#[derive(Clone, Copy)]
pub struct PromptMotion {
    scrim: Motion,
    card: Motion,
    shown: Signal<Option<Prompt>>,
}

impl PromptMotion {
    pub fn new() -> Self {
        Self { scrim: motion(), card: motion(), shown: signal_with(None, SignalEquals::Never) }
    }

    /// Closes the open dialog: it leaves the store now, then the card
    /// fades and shrinks to 0.97 and the scrim fades before the layer lets
    /// it go (instant under reduced motion). False when none was open (it
    /// is already leaving), so a second press does nothing.
    pub fn close(self, store: Store) -> bool {
        if store.prompt.with_untracked(Option::is_none) {
            return false;
        }
        store.close_prompt();
        spawn(async move {
            self.scrim.play(motion::exit(motion::FAST, Easing::EaseIn, &[(MotionChannel::Opacity, 0.0)]));
            self.card
                .play(motion::exit(motion::FAST, Easing::EaseIn, &[(MotionChannel::Opacity, 0.0), (MotionChannel::Scale, motion::ENTER)]))
                .await;
            // Another dialog opened meanwhile: that one stays.
            if store.prompt.with_untracked(Option::is_none) {
                self.shown.set(None);
            }
        });
        true
    }

    /// A dialog the user closed whose exit is still playing: Escape waits
    /// for it rather than stepping back past it.
    pub fn leaving(self, store: Store) -> bool {
        store.prompt.with_untracked(Option::is_none) && self.shown.with_untracked(Option::is_some)
    }
}

/// Whether the store's open dialog is `prompt` (the same opening, not one
/// that replaced it).
fn is_open(store: Store, prompt: &Prompt) -> bool {
    store.prompt.with(|p| p.as_ref().is_some_and(|p| std::rc::Rc::ptr_eq(&p.on_confirm, &prompt.on_confirm)))
}

fn card(store: Store, prompt: Prompt, moves: PromptMotion) -> impl IntoElement {
    let values: Vec<Signal<String>> = prompt.fields.iter().map(|f| signal(f.initial.clone())).collect();
    let checks_early: std::rc::Rc<Vec<Memo<Checked>>> = std::rc::Rc::new(
        prompt
            .fields
            .iter()
            .zip(values.iter().copied())
            .filter_map(|(f, value)| f.check.clone().map(|check| computed(move || value.with(|v| check(v)))))
            .collect(),
    );
    let first = values.first().copied();
    // A blank first field disables the confirm, unless it is optional (a
    // stash's message).
    let optional = prompt.fields.first().is_some_and(|f| f.optional);
    let blank = move || !optional && first.is_some_and(|v| v.with(|v| v.trim().is_empty()));
    // Why the first field's value would be refused (a branch name git
    // cannot take): said under the fields, the confirm disabled. A blank
    // field only disables it.
    let check = prompt.check.clone();
    let problem = computed(move || {
        let (check, first) = (check.as_ref()?, first?);
        first.with(|v| if v.trim().is_empty() { None } else { check(v) })
    });
    let problem = move || problem.get();
    let mine = {
        let prompt = prompt.clone();
        computed(move || is_open(store, &prompt))
    };
    let failing_now = {
        let checks = checks_early.clone();
        move || checks.iter().any(|c| c.with_untracked(Result::is_err))
    };
    let confirm = {
        let values = values.clone();
        let on_confirm = prompt.on_confirm.clone();
        move || {
            // A press on a card that is leaving acts for nothing, even if
            // another dialog has opened meanwhile.
            if !mine.get_untracked() {
                return;
            }
            let got: Vec<String> = values.iter().map(|v| v.get_untracked()).collect();
            if blank() || problem().is_some() || failing_now() {
                return;
            }
            // Gone before it acts, and acting once: a second Confirm
            // during the exit finds it closed.
            if moves.close(store) {
                on_confirm(got);
            }
        }
    };
    let confirm = std::rc::Rc::new(confirm);
    let refs: Vec<ElementRef> = prompt.fields.iter().map(|_| element_ref()).collect();
    let fields = prompt.fields.iter().zip(values.iter().copied()).zip(refs.clone()).enumerate().map(|(i, ((field, value), r))| {
        let submit = confirm.clone();
        // A field's own check (Add remote's URL): its error or note under it.
        let own = field.check.clone().map(|check| computed(move || value.with(|v| check(v))));
        // Said once something is typed; an empty field only disables.
        let error = move || own.and_then(|o| o.with(|r| r.as_ref().err().cloned())).filter(|_| value.with(|v| !v.is_empty()));
        let note = move || own.and_then(|o| o.with(|r| r.as_ref().ok().cloned().flatten()));
        let input = flat_input(field.placeholder)
            .element_ref(&r)
            .value(move || value.get())
            .on_change(move |text: &str| value.set(text.to_owned()))
            .test_id(["prompt-field-0", "prompt-field-1", "prompt-field-2"][i.min(2)])
            .auto_focus(i == 0)
            .multiline(field.multiline)
            .when(!field.multiline, |f| f.on_submit(move |_: &str| submit()))
            .when(field.multiline, |f| f.h(zpx(96.0)).py(zpx(4.0)));
        view().gap(zpx(4.0)).child(input).child(field_error(error)).child(
            Type::Meta
                .apply(text(move || SharedString::from(note().unwrap_or_default())))
                .style_when(move || note().is_none(), Styled::hidden),
        )
    });
    let checks = checks_early.clone();
    let failing = {
        let checks = checks.clone();
        move || checks.iter().any(|c| c.with(Result::is_err))
    };

    let confirm_press = confirm.clone();
    // Once closed it is leaving: no longer a dialog to the screen reader,
    // to the pointer or to the keyboard while its exit plays.
    let leaving = move || !mine.get();
    effect(move || {
        if leaving() {
            for r in &refs {
                r.blur();
            }
        }
    });
    // Rising into place from 0.97.
    moves.scrim.play(motion::enter(motion::FAST, Easing::EaseOut, &[(MotionChannel::Opacity, 0.0)]));
    moves.card.value(MotionChannel::Opacity).set(0.0);
    moves.card.play(motion::enter(
        motion::SLOW,
        Easing::EaseOut,
        &[(MotionChannel::Opacity, 0.0), (MotionChannel::Scale, motion::ENTER), (MotionChannel::TranslateY, motion::slide())],
    ));
    view()
        .w(zpx(400.0))
        .p(zpx(20.0))
        .gap(zpx(16.0))
        .rounded(radius::lg)
        .border_1()
        .border_color(move || theme().border)
        .bg(move || theme().popover)
        .bind_motion(&moves.card)
        .accessibility_elements_hidden(leaving)
        .pointer_events(move || if leaving() { PointerEvents::None } else { PointerEvents::Auto })
        .role(AccessibilityRole::Dialog)
        .label(prompt.title.clone())
        // A press on the card is not a press on the backdrop.
        .on_press(|| {})
        .child(
            view()
                .gap(zpx(4.0))
                .child(Type::Title.apply(text(prompt.title.clone())))
                .child(prompt.note.clone().map(|note| Type::Body.apply(text(note)).text_color(move || theme().muted_foreground))),
        )
        .child(view().gap(zpx(8.0)).children(fields).child(field_error(problem)))
        .child(
            view()
                .flex_row()
                .justify_end()
                .gap(zpx(8.0))
                .child(button("Cancel", Variant::Default, Size::Md, move || {
                    if mine.get_untracked() {
                        moves.close(store);
                    }
                }))
                .child(
                    button(prompt.confirm, Variant::Primary, Size::Md, move || confirm_press())
                        .disabled(move || blank() || problem().is_some() || failing() || !mine.get()),
                ),
        )
}

/// The dialog, while one is open, over a dimmed window: the repository's
/// (`visible` while Settings is closed) or Settings' own (Add remote).
pub fn prompt_layer(store: Store, moves: PromptMotion, visible: impl Fn() -> bool + Copy + 'static) -> impl IntoElement {
    // A dialog asked for is shown (replacing one still leaving); one that
    // closed stays shown until its exit has played.
    effect(move || {
        if let Some(p) = store.prompt.get() {
            moves.shown.set(Some(p));
        }
    });
    when(
        move || visible() && moves.shown.with(Option::is_some),
        move || {
            view()
                .absolute()
                .top(px(0.0))
                .bottom(px(0.0))
                .left(px(0.0))
                .right(px(0.0))
                .items_center()
                .justify_center()
                .child(
                    view()
                        .absolute()
                        .top(px(0.0))
                        .bottom(px(0.0))
                        .left(px(0.0))
                        .right(px(0.0))
                        .bg(move || theme().background.opacity(0.55))
                        .bind_motion(&moves.scrim)
                        .accessibility_elements_hidden(true)
                        .on_press(move || {
                            moves.close(store);
                        }),
                )
                .child(dynamic(move || match moves.shown.get() {
                    Some(p) => untracked(|| card(store, p, moves)).into_element(),
                    None => view().into_element(),
                }))
        },
    )
}
