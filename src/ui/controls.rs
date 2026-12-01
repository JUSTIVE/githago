//! The app's styled controls, flat and quiet: fills instead of borders,
//! no shadows, one accent. Features compose these; they never style
//! `nsh_base` controls themselves.

use std::time::Duration;

use nsh_base::{button as base_button, checkbox as base_checkbox, input, theme, tooltip};
use nsh_core::{LayoutAnimation, LayoutCurve, LayoutTransition, element::StyleRefinement, prelude::*};

use super::icons::{Icon, icon, icon_bound};
use super::theme::{self as t, motion, radius, size, typography::Type};

pub fn focus_ring(s: StyleRefinement) -> StyleRefinement {
    s.outline(px(2.0)).outline_color(move || theme().ring)
}

/// A full-width row's focus ring: inset, so the list's clip keeps it.
pub fn focus_ring_inset(s: StyleRefinement) -> StyleRefinement {
    s.outline(px(2.0)).outline_offset(px(-2.0)).outline_color(move || theme().ring)
}

/// A row's selection: a fill behind its content that washes in and out
/// (over the row's own hover fill, so hovering a selected row keeps it),
/// with an inset ring while `focused` (its list has the keyboard).
pub fn selection_fill(selected: impl Fn() -> bool + Copy + 'static, focused: impl Fn() -> bool + Copy + 'static) -> View {
    view()
        .absolute()
        .top(px(0.0))
        .bottom(px(0.0))
        .left(px(0.0))
        .right(px(0.0))
        .accessibility_elements_hidden(true)
        .transition_colors()
        .duration(motion::FAST)
        .ease_out()
        .bg(move || if selected() { t::selection() } else { t::selection().opacity(0.0) })
        .style_with(move |s| if selected() && focused() { focus_ring_inset(s) } else { s })
}

/// Runs the layout changes of the commit this call goes out with as a
/// glide of `ms` (sections folding, the error bar coming and going);
/// nothing under reduced motion.
pub fn glide(ms: f32) {
    if !reduce_motion() {
        animate_layout(LayoutAnimation::all(LayoutTransition::new(LayoutCurve::EaseInEaseOut, ms)));
    }
}

/// A tooltip saying `label`: the hint on icon-only controls.
pub fn hint(label: impl Into<SharedString>) -> impl IntoTooltip {
    let label = label.into();
    hint_bound(move || label.clone())
}

/// [`hint`] whose words follow `label` ("Undo commit “Fix it”").
pub fn hint_bound(label: impl Fn() -> SharedString + 'static) -> impl IntoTooltip {
    tooltip()
        .px_2()
        .py_1()
        .rounded(radius::sm())
        .bg(move || theme().popover)
        .border_1()
        .border_color(move || theme().border)
        .child(Type::Meta.apply(text(label)).text_color(move || theme().foreground))
}

/// [`hint_bound`] that shows only while `shown` (the folded rail's marks,
/// whose words are hidden).
pub fn hint_if(label: impl Fn() -> SharedString + 'static, shown: impl Fn() -> bool + 'static) -> impl IntoTooltip {
    tooltip()
        .disabled(move || !shown())
        .px_2()
        .py_1()
        .rounded(radius::sm())
        .bg(move || theme().popover)
        .border_1()
        .border_color(move || theme().border)
        .child(Type::Meta.apply(text(label)).text_color(move || theme().foreground))
}

/// The size of an icon button: SM (24, 14 pt glyph) in rows and pane
/// headers, MD (28, 16 pt glyph) in pane toolbars, Dock (32, 16 pt glyph,
/// round) on the dock's `secondary` pill, where it washes `input`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum IconSize {
    #[default]
    Sm,
    Md,
    Dock,
}

impl IconSize {
    fn box_size(self) -> f32 {
        match self {
            IconSize::Sm => size::SM,
            IconSize::Md => size::MD,
            IconSize::Dock => t::dock::BUTTON,
        }
    }
    fn glyph(self) -> f32 {
        match self {
            IconSize::Sm => size::GLYPH_SM,
            IconSize::Md | IconSize::Dock => size::GLYPH_TOOL,
        }
    }
}

/// The scale a press settles to: `scale`, or none under reduced motion
/// (the wash alone says it).
fn press(scale: f32) -> f32 {
    if reduce_motion() { 1.0 } else { scale }
}

/// The frame every icon button shares: a square that washes `secondary`
/// under the pointer and settles smaller while pressed. On the dock it is
/// a circle that washes `input` (`secondary` is the pill's own fill) and
/// dims to 0.4 while disabled.
fn icon_frame(label: SharedString, sz: IconSize) -> nsh_base::ButtonElement {
    let dock = sz == IconSize::Dock;
    let wash = move || if dock { theme().input } else { theme().secondary };
    base_button()
        .accessibility_label(label)
        .items_center()
        .justify_center()
        .size(px(sz.box_size()))
        .flex_shrink_0()
        .rounded(if dock { px(t::dock::BUTTON / 2.0) } else { radius::md() })
        .text_color(move || theme().muted_foreground)
        .map(|b| if dock { b.transition().duration(motion::INSTANT).ease_out() } else { b.transition_colors().duration(motion::INSTANT) })
        .hover(move |s| s.bg(wash).text_color(move || theme().foreground))
        .active(move |s| s.bg(wash).scale(press(motion::PRESS_ICON)))
        .focus_visible(focus_ring)
        .disabled_style(move |s| s.opacity(if dock { 0.4 } else { 0.35 }).bg(move || theme().background.opacity(0.0)))
}

/// A small square button holding one glyph (SM).
pub fn icon_button(glyph: Icon, label: impl Into<SharedString>, on_press: impl Fn() + 'static) -> nsh_base::ButtonElement {
    icon_button_sized(glyph, label, IconSize::Sm, on_press)
}

/// [`icon_button`] whose label follows `label` (a reused list cell's).
pub fn icon_button_bound(
    glyph: Icon,
    label: impl Fn() -> SharedString + 'static,
    on_press: impl Fn() + 'static,
) -> nsh_base::ButtonElement {
    icon_frame(SharedString::default(), IconSize::Sm)
        .accessibility_label(move || Some(label()))
        .on_press(on_press)
        .child(icon(glyph, size::GLYPH_SM))
}

/// An icon button of size `sz`.
pub fn icon_button_sized(
    glyph: Icon,
    label: impl Into<SharedString>,
    sz: IconSize,
    on_press: impl Fn() + 'static,
) -> nsh_base::ButtonElement {
    icon_frame(label.into(), sz).on_press(on_press).child(icon(glyph, sz.glyph()))
}

/// A toolbar action: an MD icon button with a tooltip of its label (and
/// shortcut), no caption.
pub fn tool_button(glyph: Icon, label: &'static str, on_press: impl Fn() + 'static) -> nsh_base::ButtonElement {
    icon_button_sized(glyph, label, IconSize::Md, on_press)
}

/// A floating bar of actions (the repository's dock, docs/design/dock.md):
/// a round pill, flat `secondary` with a 1 pt `input` hairline and no
/// shadow, `dock::PAD` round its buttons; screen readers hear a toolbar
/// named `label`. Its items are [`dock_group`]s, `dock::GROUP_GAP` apart:
/// space, not rules, groups them.
pub fn dock_bar(label: &'static str, groups: impl IntoIterator<Item = View>) -> View {
    view()
        .flex_row()
        .items_center()
        .gap(px(t::dock::GROUP_GAP))
        .h(px(t::dock::H))
        .px(px(t::dock::PAD))
        .rounded(px(t::dock::H / 2.0))
        .bg(move || theme().secondary)
        .border_1()
        .border_color(move || theme().input)
        .role(AccessibilityRole::Toolbar)
        .label(label)
        .children(groups)
}

/// One group of a [`dock_bar`]: its items in a row, `dock::GAP` apart.
pub fn dock_group(items: impl IntoIterator<Item = View>) -> View {
    view().flex_row().items_center().gap(px(t::dock::GAP)).children(items)
}

/// A dock action with one glyph: a 32 pt circle, muted at rest.
pub fn dock_icon_button(glyph: Icon, label: impl Into<SharedString>, on_press: impl Fn() + 'static) -> nsh_base::ButtonElement {
    icon_button_sized(glyph, label, IconSize::Dock, on_press)
}

/// A text action on the dock (Fetch, Pull, Push): `label` in Body,
/// `foreground`, in a 32 pt pill at least `dock::ACTION_MIN_W` wide, then
/// `count`'s badge while it is above 0. Screen readers hear `name` ("Pull,
/// 3 commits behind"). While `disabled` it dims to 0.4. While `running`
/// (this action is the one in flight) it takes the accent's tint and its
/// word breathes; it takes no press then, but is not dimmed.
pub fn dock_action(
    glyph: Icon,
    label: &'static str,
    name: impl Fn() -> SharedString + 'static,
    count: impl Fn() -> Option<usize> + Copy + 'static,
    running: impl Fn() -> bool + Copy + 'static,
    disabled: impl Fn() -> bool + Copy + 'static,
    on_press: impl Fn() + 'static,
) -> nsh_base::ButtonElement {
    let breath = motion();
    let still = breath.value(MotionChannel::Opacity);
    effect(move || {
        if running() && !reduce_motion() {
            breath.play(motion::breath());
        } else {
            breath.stop();
            drop(still.timing(1.0, if reduce_motion() { 0.0 } else { motion::FAST }, Easing::EaseOut));
        }
    });
    let fill = move || if running() { t::dock_running() } else { t::dock_running().opacity(0.0) };
    base_button()
        .accessibility_label(move || Some(name()))
        .on_press(on_press)
        .disabled(move || disabled() || running())
        .flex_row()
        .items_center()
        .justify_center()
        .gap(px(t::dock::COUNT_GAP))
        .h(px(t::dock::BUTTON))
        .min_w(px(t::dock::ACTION_MIN_W))
        .px(px(t::dock::ACTION_PX))
        .flex_shrink_0()
        .rounded(px(t::dock::BUTTON / 2.0))
        .text_color(move || theme().foreground)
        .bg(fill)
        .transition()
        .duration(motion::INSTANT)
        .ease_out()
        .hover(|s| s.bg(move || theme().input))
        .active(|s| s.bg(move || theme().input).scale(press(motion::PRESS)))
        .focus_visible(focus_ring)
        .disabled_style(move |s| s.bg(fill).opacity(move || if running() { 1.0_f32 } else { 0.4 }))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(t::dock::GLYPH_GAP))
                .bind_motion(&breath)
                .child(icon(glyph, size::GLYPH_SM).accessibility_elements_hidden(true))
                .child(Type::Body.apply(text(label)).number_of_lines(1)),
        )
        .child(when(move || count().is_some_and(|n| n > 0), move || count_badge(count)))
}

/// A dock action's count: a round `primary` badge with its number in
/// medium `primary_foreground`, tabular, `999+` past 999. It fades in
/// from a little smaller, and its number rises in again as it changes.
fn count_badge(count: impl Fn() -> Option<usize> + Copy + 'static) -> View {
    let arrive = motion().entering(motion::enter(
        motion::FAST,
        Easing::EaseOut,
        &[(MotionChannel::Opacity, 0.0), (MotionChannel::Scale, motion::ENTER)],
    ));
    let number = motion();
    let last = std::rc::Rc::new(std::cell::Cell::new(None::<usize>));
    effect(move || {
        let now = count();
        if last.replace(now).is_some_and(|was| Some(was) != now) {
            number.play(motion::rise());
        }
    });
    view()
        .bind_motion(&arrive)
        .accessibility_elements_hidden(true)
        .flex_row()
        .items_center()
        .justify_center()
        .h(px(t::dock::COUNT_H))
        .min_w(px(t::dock::COUNT_H))
        .px(px(t::dock::COUNT_PX))
        .flex_shrink_0()
        .rounded(px(t::dock::COUNT_H / 2.0))
        .bg(move || theme().primary)
        .child(
            view().bind_motion(&number).child(
                text(move || {
                    SharedString::from(match count().unwrap_or(0) {
                        n if n > 999 => "999+".to_owned(),
                        n => n.to_string(),
                    })
                })
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .tabular_nums()
                .number_of_lines(1)
                .text_color(move || theme().primary_foreground),
            ),
        )
}

/// `control` with a tooltip saying `tip` (its label, a shortcut).
pub fn with_hint(control: impl IntoElement, tip: impl Into<SharedString>) -> View {
    view().tooltip(hint(tip)).child(control)
}

/// A dock action whose label follows `label` (what it would do now),
/// read by screen readers and shown as its tooltip with `shortcut`;
/// disabled while `disabled` holds.
/// Its tooltip also says why it is disabled now (`Undo commit “Fix it”
/// (⌘Z) · finish or abort the merge first`) while `why` gives a reason.
pub fn tool_button_why(
    glyph: Icon,
    label: impl Fn() -> SharedString + Copy + 'static,
    shortcut: &'static str,
    why: impl Fn() -> Option<String> + 'static,
    disabled: impl Fn() -> bool + 'static,
    on_press: impl Fn() + 'static,
) -> View {
    let button = icon_button_sized(glyph, label(), IconSize::Dock, on_press).accessibility_label(move || Some(label())).disabled(disabled);
    view()
        .tooltip(hint_bound(move || {
            SharedString::from(match why() {
                Some(why) => format!("{} ({shortcut}) · {why}", label()),
                None => format!("{} ({shortcut})", label()),
            })
        }))
        .child(button)
}

/// [`icon_button`] that says it is working: while `busy` holds, its glyph
/// turns (a half turn per [`motion::SPIN_HALF_TURN`], linear) and
/// screen readers hear `busy_label` ("Refreshing") instead of `label`.
/// When `busy` ends the glyph eases on to the next half turn and rests;
/// `glyph` must look the same turned by 180° (the refresh arrows do). Under reduced motion the
/// glyph does not turn; it takes the accent while busy instead. It stays
/// pressable while busy.
pub fn busy_icon_button(
    glyph: Icon,
    label: &'static str,
    busy_label: &'static str,
    sz: IconSize,
    busy: impl Fn() -> bool + Copy + 'static,
    on_press: impl Fn() + 'static,
) -> nsh_base::ButtonElement {
    let angle = animated_value(0.0);
    let spin = Animation::timing(&angle, 180.0, Timing::new(motion::SPIN_HALF_TURN, Easing::Linear)).looped(None);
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
                    let ms = (motion::SPIN_HALF_TURN * (180.0 - at) / 180.0).min(motion::BASE);
                    angle.timing(180.0, ms, Easing::EaseOut).await;
                }
                if !busy() || reduce_motion() {
                    angle.set(0.0);
                }
            });
        }
    });
    icon_frame(label.into(), sz)
        .on_press(on_press)
        .accessibility_label(move || Some(SharedString::from(if busy() { busy_label } else { label })))
        .child(
            icon(glyph, sz.glyph())
                .bind_transform(nsh_core::TransformKind::Rotate, &angle)
                .style_with(move |s| if busy() && reduce_motion() { s.text_color(move || theme().primary) } else { s }),
        )
}

/// A text button's role: the one primary action of a place, a quiet grey
/// default, or a ghost with no fill until hovered.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Variant {
    Primary,
    Default,
    Ghost,
}

/// A text button's size: XS 18 (on a diff's hunk header, Meta text),
/// SM 24 (in rows and headers), MD 28, LG 32 (the commit button, the
/// empty window).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Size {
    Xs,
    Sm,
    Md,
    Lg,
}

impl Size {
    fn height(self) -> f32 {
        match self {
            Size::Xs => size::XS,
            Size::Sm => size::SM,
            Size::Md => size::MD,
            Size::Lg => size::LG,
        }
    }
}

/// A text button. Disabled, every variant is a quiet grey fill with muted
/// text: no heavier than a field. XS lives on the `muted` band of a hunk
/// header, so its Ghost hover is `input` (the `secondary` wash would not
/// show there) and its corners are `radius-sm`.
pub fn button(
    label: impl IntoReactive<SharedString>,
    variant: Variant,
    sz: Size,
    on_press: impl Fn() + 'static,
) -> nsh_base::ButtonElement {
    glyph_button(None, label, variant, sz, on_press)
}

/// [`button`] with a glyph before its label.
pub fn glyph_button(
    glyph: Option<Icon>,
    label: impl IntoReactive<SharedString>,
    variant: Variant,
    sz: Size,
    on_press: impl Fn() + 'static,
) -> nsh_base::ButtonElement {
    let primary = variant == Variant::Primary;
    let xs = sz == Size::Xs;
    base_button()
        .on_press(on_press)
        .flex_row()
        .items_center()
        .justify_center()
        .gap_1p5()
        .h(px(sz.height()))
        .flex_shrink_0()
        .px(px(match sz {
            Size::Xs => 6.0,
            Size::Sm => 8.0,
            Size::Md | Size::Lg => 12.0,
        }))
        .rounded(if xs { radius::sm() } else { radius::md() })
        .transition_colors()
        .duration(motion::INSTANT)
        .map(|b| match variant {
            Variant::Ghost if xs => b
                .text_color(move || theme().muted_foreground)
                .hover(|s| s.bg(move || theme().input).text_color(move || theme().foreground))
                .active(|s| s.bg(move || theme().input).scale(motion::PRESS)),
            Variant::Primary => b
                .bg(move || theme().primary)
                .text_color(move || theme().primary_foreground)
                .hover(|s| s.bg(move || theme().primary.opacity(0.9)))
                .active(|s| s.bg(move || theme().primary.opacity(0.8)).scale(motion::PRESS)),
            Variant::Default => b
                .bg(move || theme().secondary)
                .text_color(move || theme().foreground)
                .hover(|s| s.bg(move || theme().input))
                .active(|s| s.bg(move || theme().input).scale(motion::PRESS)),
            Variant::Ghost => b
                .text_color(move || theme().muted_foreground)
                .hover(|s| s.bg(move || theme().secondary).text_color(move || theme().foreground))
                .active(|s| s.bg(move || theme().secondary).scale(motion::PRESS)),
        })
        .focus_visible(focus_ring)
        .disabled_style(move |s| {
            let s = s.text_color(move || theme().muted_foreground);
            if variant == Variant::Ghost { s.opacity(0.35) } else { s.bg(move || theme().secondary) }
        })
        .child(glyph.map(|g| icon(g, if xs { 12.0 } else { size::GLYPH_SM })))
        .child(
            text(label)
                .map(|t| if xs { t.text_xs() } else { t.text_sm() })
                .font_weight(if primary { FontWeight::MEDIUM } else { FontWeight::NORMAL })
                .number_of_lines(1),
        )
}

/// A hunk's header in the diff: the row nsh's `DiffView` draws for a
/// patch's `@@` line (`render_separator`), one diff line (20 pt) tall
/// (docs/design/everyday-git-2.md, A4). On the `muted` band: where the
/// hunk is (`lines`, Meta, tabular: "Lines 12–18"), the function git
/// names after the `@@` (`context`, Mono, truncating first), then
/// `actions` (XS buttons) at the trailing edge. The hunk the keys act on
/// (`focused`) takes the `selection` fill and its text `foreground`,
/// washing in (at once under reduced motion) and exposed as `selected`.
/// Screen readers hear `label` ("Hunk 2 of 5, lines 12 to
/// 18, in fn load") as a group holding the actions.
pub fn hunk_header(
    lines: impl IntoReactive<SharedString>,
    context: impl IntoReactive<SharedString>,
    label: impl IntoReactive<SharedString>,
    focused: impl Fn() -> bool + Copy + 'static,
    actions: Vec<nsh_base::ButtonElement>,
) -> View {
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .h(px(size::DIFF_LINE))
        .pl(px(8.0))
        .pr(px(1.0))
        .role(AccessibilityRole::Group)
        .label(label)
        .accessibility_state(move || AccessibilityState { selected: focused(), ..AccessibilityState::default() })
        .transition_colors()
        .duration(if reduce_motion() { 0.0 } else { motion::FAST })
        .ease_out()
        .bg(move || if focused() { t::selection() } else { theme().muted })
        .child(
            Type::Meta
                .apply(text(lines))
                .tabular_nums()
                .flex_shrink_0()
                .accessibility_elements_hidden(true)
                .style_with(move |s| if focused() { s.text_color(move || theme().foreground) } else { s }),
        )
        .child(Type::Mono.apply(text(context)).truncate().flex_1().min_w(px(0.0)).accessibility_elements_hidden(true))
        .child(view().flex_row().items_center().gap(px(2.0)).flex_shrink_0().children(actions))
}

/// The tints of a conflict's diff (docs/design/everyday-git-2.md, A11):
/// both sides in the `modified` hue (10 % lines, 25 % words, bars and
/// numbers in it), as neither side is "deleted" or "added". Every other
/// diff keeps nsh's green and red.
pub fn conflict_diff_styles() -> nsh_base::DiffViewStyles {
    use nsh_base::text_view::PartStyle;
    let fill = |a: f32| Some(PartStyle(StyleRefinement::default().bg(t::modified().opacity(a)).into()));
    let ink = || Some(PartStyle(StyleRefinement::default().text_color(t::modified()).into()));
    let bar = || Some(PartStyle(StyleRefinement::default().bg(t::modified()).into()));
    let mut styles = nsh_base::DiffViewStyles::default();
    styles.line_added = fill(0.1);
    styles.line_deleted = fill(0.1);
    styles.word_added = fill(0.25);
    styles.word_deleted = fill(0.25);
    styles.indicator_added = bar();
    styles.indicator_deleted = bar();
    styles.line_number_added = ink();
    styles.line_number_deleted = ink();
    styles
}

/// A banner under the toolbar for a state the repository is in until the
/// user ends it (a merge, a rebase stopped on conflicts;
/// docs/design/everyday-git-2.md, A11): a glyph, `title` (Heading), 8 pt,
/// `detail` (Meta, the count that changes), then `actions` at the
/// trailing edge. 44 pt, on the quiet accent tint (`accent`): not the
/// error bar's red, because nothing failed. Screen readers hear it as it
/// arrives (an alert, as the error bar): "Merging feature/x into main, 3
/// files conflicted". The title truncates before the detail does.
pub fn banner(
    glyph: Icon,
    title: impl Fn() -> SharedString + Copy + 'static,
    detail: impl Fn() -> SharedString + Copy + 'static,
    actions: Vec<View>,
) -> View {
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .px_3()
        .py_2()
        .min_h(px(size::BANNER))
        .flex_shrink_0()
        .bg(move || theme().accent)
        .role(AccessibilityRole::Alert)
        .label(move || {
            let d = detail();
            SharedString::from(if d.is_empty() { title().to_string() } else { format!("{}, {d}", title()) })
        })
        .child(icon(glyph, size::GLYPH_SM).text_color(move || theme().foreground).accessibility_elements_hidden(true))
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .flex_row()
                .items_baseline()
                .gap_2()
                .accessibility_elements_hidden(true)
                .child(Type::Heading.apply(text(title)).truncate().min_w(px(0.0)).flex_shrink(1.0))
                .child(Type::Meta.apply(text(detail)).tabular_nums().number_of_lines(1).flex_shrink_0()),
        )
        .child(view().flex_row().items_center().gap_2().flex_shrink_0().children(actions))
}

/// One of a few choices (Path / Tree, Unified / Split): SM, the chosen one
/// on a `secondary` fill that washes in.
pub fn segment(
    glyph: Icon,
    label: &'static str,
    selected: impl Fn() -> bool + Copy + 'static,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    base_button()
        .on_press(on_press)
        .selected(selected)
        .flex_row()
        .items_center()
        .gap_1p5()
        .h(px(size::SM))
        .px_2()
        .rounded(radius::md())
        .transition_colors()
        .duration(motion::BASE)
        .style_with(move |s| {
            if selected() {
                s.bg(move || theme().secondary).text_color(move || theme().foreground)
            } else {
                s.text_color(move || theme().muted_foreground)
            }
        })
        .hover(|s| s.text_color(move || theme().foreground))
        .focus_visible(focus_ring)
        .child(icon(glyph, size::GLYPH_SM))
        .child(text(label).text_sm())
}

/// [`segment`] in words alone (All time / 1 year / 90 days): SM, the
/// chosen one on a `secondary` fill that washes in.
pub fn word_segment(label: &'static str, selected: impl Fn() -> bool + Copy + 'static, on_press: impl Fn() + 'static) -> impl IntoElement {
    base_button()
        .on_press(on_press)
        .selected(selected)
        .accessibility_label(label)
        .flex_row()
        .items_center()
        .h(px(size::SM))
        .px_2()
        .rounded(radius::md())
        .transition_colors()
        .duration(motion::BASE)
        .style_with(move |s| {
            if selected() {
                s.bg(move || theme().secondary).text_color(move || theme().foreground)
            } else {
                s.text_color(move || theme().muted_foreground)
            }
        })
        .hover(|s| s.text_color(move || theme().foreground))
        .focus_visible(focus_ring)
        .child(text(label).text_sm())
}

/// A row of segments for one choice, said as a radio group named `label`.
pub fn segments(label: &'static str, items: impl IntoIterator<Item = AnyElement>) -> View {
    view().flex_row().gap_1().role(AccessibilityRole::Radiogroup).label(label).children(items)
}

/// A figure: a number in Hero (24 light, tabular) over its label in Meta,
/// said as one ("Commits, 8,123").
pub fn figure(value: impl Fn() -> SharedString + Clone + 'static, label: &'static str) -> View {
    let said = value.clone();
    view()
        .gap_1()
        .min_w(px(0.0))
        .role(AccessibilityRole::Text)
        .label(move || SharedString::from(format!("{label}, {}", said())))
        .child(Type::Hero.apply(text(value)).tabular_nums().number_of_lines(1).accessibility_elements_hidden(true))
        .child(Type::Meta.apply(text(label)).accessibility_elements_hidden(true))
}

/// One block of a skeleton, `width` by `height` (a chart's bar).
pub fn skeleton_block(width: impl Into<Length>, height: f32) -> View {
    let width: Length = width.into();
    view().w(width).h(px(height)).flex_shrink_0().rounded(radius::sm()).bg(t::skeleton)
}

/// "PULL REQUESTS" as screen readers say a title: "Pull requests".
fn sentence(title: &str) -> String {
    let lower = title.to_lowercase();
    let mut chars = lower.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

/// A chevron that turns from pointing right (closed) to down (open).
pub fn chevron(open: impl Fn() -> bool + Copy + 'static) -> impl IntoElement {
    chevron_turning(open, motion::FAST)
}

/// [`chevron`], turning in `duration` (none under reduce motion).
fn chevron_turning(open: impl Fn() -> bool + Copy + 'static, duration: f32) -> View {
    let angle = animated_value(if untracked(open) { 90.0 } else { 0.0 });
    effect(move || {
        let to = if open() { 90.0 } else { 0.0 };
        if reduce_motion() {
            angle.set(to);
        } else {
            angle.timing(to, duration, Easing::EaseInOut);
        }
    });
    view().child(icon(Icon::ChevronRight, 12.0).bind_transform(nsh_core::TransformKind::Rotate, &angle))
}

/// A collapsible group's header: the title in Eyebrow, its count, then
/// `trailing` (a chevron at the end in the sidebar; in the right pane the
/// chevron leads). Screen readers hear "Local (1)" and whether it is open.
pub fn section_header(title: &'static str, count: impl Fn() -> usize + Copy + 'static, open: Signal<bool>, chevron_first: bool) -> View {
    let name = sentence(title);
    view()
        .on_press(move || {
            glide(motion::BASE);
            open.update(|o| *o = !*o);
        })
        .role(AccessibilityRole::Button)
        .label(move || SharedString::from(format!("{name} ({})", count())))
        .accessibility_state(move || AccessibilityState { expanded: Some(open.get()), ..AccessibilityState::default() })
        .flex_row()
        .items_center()
        .gap(px(6.0))
        .h(px(size::LIST_ROW))
        .px_3()
        .text_color(move || theme().muted_foreground)
        .hover(|s| s.text_color(move || theme().foreground))
        .focus_visible(focus_ring_inset)
        .when(chevron_first, |b| b.child(chevron(move || open.get())))
        .child(Type::Eyebrow.apply(text(title)).text_color(move || theme().muted_foreground))
        .child(Type::Meta.apply(text(move || count().to_string())).tabular_nums())
        .when(!chevron_first, |b| b.child(view().flex_1()).child(chevron(move || open.get())))
}

/// A collapsible group of the sidebar: an Eyebrow title, a count and a
/// chevron that turns. The body stays mounted and hides when closed; the
/// sections below glide.
pub fn section(title: &'static str, count: impl Fn() -> usize + Copy + 'static, open: Signal<bool>, body: impl IntoElement) -> View {
    view().pb_2().child(section_header(title, count, open, false)).child(view().style_when(move || !open.get(), Styled::hidden).child(body))
}

/// [`section`] whose header carries `header`, so the focus can be put on
/// it (the last row of a list gone, docs/design/everyday-git-1.md).
pub fn section_with_header(
    title: &'static str,
    count: impl Fn() -> usize + Copy + 'static,
    open: Signal<bool>,
    header: ElementRef,
    body: impl IntoElement,
) -> View {
    view()
        .pb_2()
        .child(section_header(title, count, open, false).element_ref(&header))
        .child(view().style_when(move || !open.get(), Styled::hidden).child(body))
}

/// A row of the sidebar's lists: a glyph on the 12 pt spine and a name.
/// `current` (the checked-out branch) is medium with a dot after it, no
/// fill; `selected` is the `sidebar_accent` fill.
pub fn sidebar_row(
    glyph: Icon,
    label: impl IntoReactive<SharedString>,
    current: bool,
    selected: impl Fn() -> bool + 'static,
    on_press: impl Fn() + 'static,
) -> nsh_base::ButtonElement {
    row_of_sidebar(glyph, label, current, None, selected, on_press)
}

/// What a sidebar row says at its end, before the current-branch dot: a
/// branch's ahead / behind ("↑2 ↓5"), a stash's age ("3d"). `shown` is
/// Meta, tabular; `spoken` is what screen readers hear after the row's
/// name ("2 ahead, 5 behind"). Both empty: the lane shows nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RowMeta {
    pub shown: SharedString,
    pub spoken: SharedString,
}

/// [`sidebar_row`] with a trailing Meta lane that follows `meta`
/// (docs/design/everyday-git-1.md). The lane is end-aligned in tabular
/// figures and never shrinks; the name truncates first. Rest, hover,
/// pressed, focused and selected are as `sidebar_row`'s; the lane keeps
/// `muted_foreground` on every fill.
pub fn sidebar_row_meta(
    glyph: Icon,
    label: impl Into<SharedString>,
    current: bool,
    meta: impl Fn() -> RowMeta + 'static,
    selected: impl Fn() -> bool + 'static,
    on_press: impl Fn() + 'static,
) -> nsh_base::ButtonElement {
    let label = label.into();
    let name = label.clone();
    row_of_sidebar(glyph, label, current, Some((name, Box::new(meta))), selected, on_press)
}

#[allow(clippy::type_complexity)]
fn row_of_sidebar(
    glyph: Icon,
    label: impl IntoReactive<SharedString>,
    current: bool,
    meta: Option<(SharedString, Box<dyn Fn() -> RowMeta>)>,
    selected: impl Fn() -> bool + 'static,
    on_press: impl Fn() + 'static,
) -> nsh_base::ButtonElement {
    let selected = computed(selected);
    let selected = move || selected.get();
    let meta = meta.map(|(name, meta)| (name, computed(meta)));
    let row = base_button()
        .on_press(on_press)
        .selected(selected)
        .flex_row()
        .items_center()
        .gap_2()
        .h(px(size::LIST_ROW))
        .mx(px(6.0))
        .px(px(6.0))
        .rounded(radius::md())
        .transition_colors()
        .duration(motion::INSTANT)
        .hover(|s| s.bg(move || theme().secondary))
        .active(|s| s.bg(move || theme().sidebar_accent))
        .style_with(move |s| if selected() { s.bg(move || theme().sidebar_accent) } else { s })
        .focus_visible(focus_ring)
        .child(icon(glyph, size::GLYPH_SM).text_color(move || theme().muted_foreground))
        .child(Type::Body.apply(text(label)).flex_1().min_w(px(0.0)).truncate().when(current, |t| t.font_weight(FontWeight::MEDIUM)));
    let row = match meta {
        // Screen readers hear the name, then the lane's spoken part.
        Some((name, meta)) => row
            .accessibility_label(move || {
                Some(meta.with(|m| if m.spoken.is_empty() { name.clone() } else { SharedString::from(format!("{name}, {}", m.spoken)) }))
            })
            .child(
                Type::Meta
                    .apply(text(move || meta.with(|m| m.shown.clone())))
                    .tabular_nums()
                    .flex_shrink_0()
                    .number_of_lines(1)
                    .accessibility_elements_hidden(true)
                    .style_when(move || meta.with(|m| m.shown.is_empty()), Styled::hidden),
            ),
        None => row,
    };
    row.child(
        // The current branch's dot, in a fixed trailing slot.
        view().size(px(6.0)).rounded_full().bg(move || theme().primary).accessibility_elements_hidden(true).when(!current, Styled::hidden),
    )
}

/// A file of the changes or of a commit: its change glyph on the 12 pt
/// spine, its directory (muted, truncating first) and name, and actions
/// at the end (discard, stage, unstage) revealed on hover, on the
/// keyboard's focus or while the row is selected. A press opens its diff.
///
/// Made for a `virtual_list` cell, which shows other files as it is
/// reused: its glyph, tone and path follow the closures.
pub fn file_row_bound(
    glyph: impl Fn() -> Icon + 'static,
    tone: impl Fn() -> AdaptiveColor + 'static,
    path: impl Fn() -> SharedString + 'static,
    selected: impl Fn() -> bool + 'static,
    on_open: impl Fn() + 'static,
    actions: Vec<nsh_base::ButtonElement>,
) -> nsh_base::ButtonElement {
    file_row_at(|| None, glyph, tone, path, selected, on_open, actions)
}

/// How far a tree's row at `depth` is indented: the 12 pt spine and a
/// [`TREE_STEP`] per level.
fn tree_inset(depth: usize) -> Points {
    px(12.0 + TREE_STEP * depth as f32)
}

/// A level of a folder tree, in points.
pub const TREE_STEP: f32 = 12.0;

/// [`file_row_bound`] in a folder tree while `depth()` is `Some`: indented
/// [`TREE_STEP`] per level, only the file's name shown (screen readers
/// still hear the full path). `None` is the Path look.
pub fn file_row_at(
    depth: impl Fn() -> Option<usize> + 'static,
    glyph: impl Fn() -> Icon + 'static,
    tone: impl Fn() -> AdaptiveColor + 'static,
    path: impl Fn() -> SharedString + 'static,
    selected: impl Fn() -> bool + 'static,
    on_open: impl Fn() + 'static,
    actions: Vec<nsh_base::ButtonElement>,
) -> nsh_base::ButtonElement {
    let depth = computed(depth);
    let selected = computed(selected);
    let selected = move || selected.get();
    let path = computed(path);
    // The folder (to its last slash) and the file's name; in a tree, the
    // folder is its row's.
    let split = move |dir: bool| {
        let tree = depth.with(Option::is_some);

        path.with(|p| {
            let at = p.rfind('/').map_or(0, |i| i + 1);
            SharedString::from(if dir { if tree { "" } else { &p[..at] } } else { &p[at..] }.to_owned())
        })
    };
    base_button()
        .on_press(on_open)
        .accessibility_label(move || Some(path.get()))
        .selected(selected)
        .group()
        .relative()
        .flex_row()
        .items_center()
        .gap_2()
        .h(px(size::LIST_ROW))
        .pl(move || tree_inset(depth.get().unwrap_or(0)))
        .pr(px(6.0))
        .transition_colors()
        .duration(motion::INSTANT)
        .hover(|s| s.bg(move || theme().muted))
        .active(|s| s.bg(move || theme().secondary))
        .focus_visible(focus_ring_inset)
        .child(selection_fill(selected, || false))
        .child(icon_bound(glyph, size::GLYPH_SM).text_color(tone).accessibility_elements_hidden(true))
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .flex_row()
                .child(
                    Type::Body
                        .apply(text(move || split(true)))
                        .flex_shrink(1.0)
                        .min_w(px(0.0))
                        .truncate()
                        .text_color(move || theme().muted_foreground),
                )
                .child(Type::Body.apply(text(move || split(false))).flex_shrink_0()),
        )
        .children(actions.into_iter().map(move |a| {
            a.opacity(0.0)
                .transition_opacity()
                .duration(motion::INSTANT)
                .group_hover(|s| s.opacity(1.0))
                .group_focus_within(|s| s.opacity(1.0))
                .focus_visible(|s| s.opacity(1.0))
                .style_when(selected, |s| s.opacity(1.0))
        }))
}

/// What a folder row of a tree shows now: its name (`src/shell` for a
/// chain of single folders), depth, changed files under it, and whether
/// it is open.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FolderRow {
    pub name: SharedString,
    pub depth: usize,
    pub count: usize,
    pub open: bool,
}

/// A folder of a file tree: indented [`TREE_STEP`] per level, a
/// disclosure chevron that turns (INSTANT, none under reduce motion), the
/// folder glyph, its name and the count of changed files under it, and
/// `actions` revealed as a file row's are. A press opens or closes it;
/// screen readers hear "src/shell, 4 changed files, expanded".
///
/// Made for a `virtual_list` cell: it follows `folder`.
pub fn folder_row_bound(
    folder: impl Fn() -> FolderRow + 'static,
    on_toggle: impl Fn() + 'static,
    actions: Vec<nsh_base::ButtonElement>,
) -> View {
    let folder = computed(folder);
    let open = move || folder.with(|f| f.open);
    let label = move || {
        folder.with(|f| {
            let files = if f.count == 1 { "1 changed file".to_owned() } else { format!("{} changed files", f.count) };
            SharedString::from(format!("{}, {files}, {}", f.name, if f.open { "expanded" } else { "collapsed" }))
        })
    };
    view()
        .on_press(move || {
            glide(motion::BASE);
            on_toggle();
        })
        .role(AccessibilityRole::Button)
        .label(label)
        .accessibility_state(move || AccessibilityState { expanded: Some(open()), ..AccessibilityState::default() })
        .group()
        .relative()
        .flex_row()
        .items_center()
        .gap_2()
        .h(px(size::LIST_ROW))
        .pl(move || tree_inset(folder.with(|f| f.depth)))
        .pr(px(6.0))
        .transition_colors()
        .duration(motion::INSTANT)
        .hover(|s| s.bg(move || theme().muted))
        .active(|s| s.bg(move || theme().secondary))
        .focus_visible(focus_ring_inset)
        .child(chevron_turning(open, motion::INSTANT).text_color(move || theme().muted_foreground).accessibility_elements_hidden(true))
        .child(icon(Icon::Folder, size::GLYPH_SM).text_color(move || theme().muted_foreground).accessibility_elements_hidden(true))
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .flex_row()
                .items_baseline()
                .gap(px(6.0))
                .accessibility_elements_hidden(true)
                .child(Type::Body.apply(text(move || folder.with(|f| f.name.clone()))).flex_shrink(1.0).min_w(px(0.0)).truncate())
                .child(Type::Meta.apply(text(move || folder.with(|f| f.count.to_string()))).tabular_nums().flex_shrink_0()),
        )
        .children(actions.into_iter().map(move |a| {
            a.opacity(0.0)
                .transition_opacity()
                .duration(motion::INSTANT)
                .group_hover(|s| s.opacity(1.0))
                .group_focus_within(|s| s.opacity(1.0))
                .focus_visible(|s| s.opacity(1.0))
        }))
}

/// A two-line row of the sidebar's GitHub groups: a glyph on the spine, a
/// title (Body) and a line under it (Meta), both truncating. `role` is
/// what a press does (a Link opens a page, a Button shows a pane);
/// `selected` is the `sidebar_accent` fill, as a [`sidebar_row`]'s.
pub fn item_row(
    glyph: Icon,
    title: impl Into<SharedString>,
    meta: impl Into<SharedString>,
    role: AccessibilityRole,
    selected: impl Fn() -> bool + 'static,
    on_press: impl Fn() + 'static,
) -> nsh_base::ButtonElement {
    let title = title.into();
    let selected = computed(selected);
    let selected = move || selected.get();
    base_button()
        .group()
        .selected(selected)
        .flex_row()
        .items_center()
        .gap_2()
        .h(px(44.0))
        .mx(px(6.0))
        .px(px(6.0))
        .rounded(radius::md())
        .role(role)
        .accessibility_label(title.clone())
        .on_press(on_press)
        .transition_colors()
        .duration(motion::INSTANT)
        .hover(|s| s.bg(move || theme().secondary))
        .active(|s| s.bg(move || theme().sidebar_accent))
        .style_with(move |s| if selected() { s.bg(move || theme().sidebar_accent) } else { s })
        .focus_visible(focus_ring)
        .child(icon(glyph, size::GLYPH_SM).text_color(move || theme().muted_foreground))
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap(px(2.0))
                .child(Type::Body.apply(text(title)).truncate())
                .child(Type::Meta.apply(text(meta.into())).truncate()),
        )
}

/// The share bar's width in a [`person_row`], and its count's.
pub const PERSON_SHARE_W: f32 = 160.0;
pub const PERSON_COUNT_W: f32 = 64.0;

/// A person and their part of something (the Insights page's top
/// contributors): their avatar (solid, 24), name (Body), a share bar in
/// their colour and the count (Meta, tabular), 36 tall; a press does
/// `on_press`, said by `spoken`.
pub fn person_row(
    name: &str,
    email: &str,
    count: &str,
    share: f32,
    spoken: SharedString,
    on_press: impl Fn() + 'static,
) -> nsh_base::ButtonElement {
    base_button()
        .flex_row()
        .items_center()
        .gap_3()
        .h(px(36.0))
        .px_2()
        .rounded(radius::md())
        .accessibility_label(spoken)
        .on_press(on_press)
        .transition_colors()
        .duration(motion::INSTANT)
        .hover(|s| s.bg(move || theme().secondary))
        .active(|s| s.bg(move || theme().input).scale(motion::PRESS))
        .focus_visible(focus_ring)
        .child(avatar(name, email, 24.0, Tone::Solid))
        .child(Type::Body.apply(text(name.to_owned())).truncate().flex_1().min_w(px(0.0)))
        .child(super::charts::share_bar(share, hue_of(email)).w(px(PERSON_SHARE_W)).flex_shrink_0())
        .child(Type::Meta.apply(text(count.to_owned())).tabular_nums().text_right().w(px(PERSON_COUNT_W)).flex_shrink_0())
}

/// What a commit's or a pull request's checks came to (docs/quality.md,
/// B3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Passed,
    Failed,
    Running,
    /// Ended without a verdict (skipped, neutral, cancelled).
    Neutral,
}

impl Status {
    fn glyph(self) -> Icon {
        match self {
            Status::Passed => Icon::Check,
            Status::Failed => Icon::Close,
            Status::Running => Icon::Running,
            Status::Neutral => Icon::Minus,
        }
    }

    fn tone(self) -> AdaptiveColor {
        status_tone(self)()
    }
}

/// A status mark: the state's glyph in its tone, in a fixed
/// [`size::GLYPH_SM`] slot that keeps its room while there is no status
/// (so a column of marks stays aligned). Screen readers hear `spoken`
/// ("Checks passed"); with no status it is hidden from them.
///
/// Made for a `virtual_list` cell too: it follows `status`.
pub fn status_mark_bound(status: impl Fn() -> Option<(Status, SharedString)> + 'static) -> View {
    let status = computed(status);
    let state = move || status.with(|s| s.as_ref().map(|s| s.0));
    view()
        .size(px(size::GLYPH_SM))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .role(AccessibilityRole::Image)
        .label(move || status.with(|s| s.as_ref().map(|s| s.1.clone()).unwrap_or_default()))
        .accessibility_elements_hidden(move || state().is_none())
        .tooltip(hint_bound(move || status.with(|s| s.as_ref().map(|s| s.1.clone()).unwrap_or_default())))
        .child(
            icon_bound(move || state().map_or(Icon::Check, Status::glyph), size::GLYPH_SM)
                .text_color(move || state().map_or(theme().muted_foreground, Status::tone))
                .accessibility_elements_hidden(true)
                .style_when(move || state().is_none(), Styled::hidden),
        )
}

/// A check in a list (a commit's details, the PR pane): its status mark
/// on the 12 pt spine, its name, its state in a word at the end, and an
/// external glyph when it has a page, which a press opens.
pub fn check_row(status: Status, name: &str, state: &str, url: Option<String>) -> AnyElement {
    let spoken = format!("{name}, {state}");
    let has_page = url.is_some();
    let line = move || {
        view()
            .flex_row()
            .items_center()
            .gap_2()
            .h(px(size::LIST_ROW))
            .pl_3()
            .pr_3()
            .child(icon(status.glyph(), size::GLYPH_SM).text_color(move || status.tone()).accessibility_elements_hidden(true))
            .child(Type::Body.apply(text(name.to_owned())).flex_1().min_w(px(0.0)).truncate().accessibility_elements_hidden(true))
            .child(Type::Meta.apply(text(state.to_owned())).flex_shrink_0().accessibility_elements_hidden(true))
            .when(has_page, |v| {
                v.child(
                    icon(Icon::External, size::GLYPH_SM).text_color(move || theme().muted_foreground).accessibility_elements_hidden(true),
                )
            })
    };
    match url {
        // A check with no page is a line to read, not a control.
        None => line().role(AccessibilityRole::Text).label(spoken).into_element(),
        Some(url) => base_button()
            .on_press(move || drop(open_url(url.clone())))
            .role(AccessibilityRole::Link)
            .accessibility_label(spoken)
            .transition_colors()
            .duration(motion::INSTANT)
            .hover(|s| s.bg(move || theme().muted))
            .active(|s| s.bg(move || theme().secondary))
            .focus_visible(focus_ring_inset)
            .child(line())
            .into_element(),
    }
}

/// A line of facts under a pane's title: a glyph in `tone` and a Meta
/// text, on the pane's spine.
pub fn fact_line(glyph: Icon, tone: fn() -> AdaptiveColor, words: impl Into<SharedString>) -> View {
    let words = words.into();
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .min_h(px(20.0))
        .label(words.clone())
        .child(icon(glyph, size::GLYPH_SM).text_color(tone).accessibility_elements_hidden(true))
        .child(Type::Meta.apply(text(words)).flex_shrink(1.0).min_w(px(0.0)).truncate().accessibility_elements_hidden(true))
}

/// The status mark's tone (a [`fact_line`]'s, too).
pub fn status_tone(status: Status) -> fn() -> AdaptiveColor {
    match status {
        Status::Passed => t::check_passed,
        Status::Failed => t::check_failed,
        Status::Running => t::check_running,
        Status::Neutral => muted,
    }
}

/// The status's glyph (a [`fact_line`]'s, too).
pub fn status_glyph(status: Status) -> Icon {
    status.glyph()
}

fn muted() -> AdaptiveColor {
    theme().muted_foreground
}

/// A line in Meta on the row spine: what a group with nothing in it says.
pub fn empty_row(message: impl IntoReactive<SharedString>) -> Text {
    Type::Meta.apply(text(message)).pl(px(12.0)).pr_3().py_1()
}

/// Why a field's value cannot be used, under the field in the
/// destructive tone (Meta); takes no room while there is nothing to say.
/// Screen readers hear it as an alert when it appears.
pub fn field_error(message: impl Fn() -> Option<String> + Copy + 'static) -> Text {
    Type::Meta
        .apply(text(move || SharedString::from(message().unwrap_or_default())))
        .text_color(move || theme().destructive)
        .role(AccessibilityRole::Alert)
        .style_when(move || message().is_none(), Styled::hidden)
}

/// A text field: a grey fill, framed in the accent only while focused.
pub fn field(placeholder: &'static str, value: Signal<String>) -> nsh_base::Input {
    flat_input(placeholder).value(move || value.get()).on_change(move |text: &str| value.set(text.to_owned()))
}

/// [`field`]'s look on an input the caller wires.
pub fn flat_input(placeholder: &'static str) -> nsh_base::Input {
    tracks_editing(input())
        .placeholder(placeholder)
        .placeholder_color(|| color(theme().muted_foreground))
        .caret_color(|| color(theme().primary))
        .h(px(size::MD))
        .px_2()
        .text_sm()
        .rounded(radius::md())
        .bg(move || theme().secondary)
        .border_1()
        .border_color(move || theme().secondary)
        .transition_colors()
        .duration(motion::INSTANT)
        .focus(|s| s.border_color(move || theme().ring).bg(move || theme().background))
}

/// A checkbox and its label: a 16 pt box, `primary` with a check while on.
pub fn checkbox(label: &'static str, checked: impl Fn() -> bool + Copy + 'static, on_change: impl Fn(bool) + 'static) -> impl IntoElement {
    base_checkbox()
        .checked(checked)
        .on_change(move |v: &bool| on_change(*v))
        .accessibility_label(label)
        .flex_row()
        .items_center()
        .gap_2()
        .self_start()
        .rounded(radius::sm())
        .focus_visible(focus_ring)
        .disabled_style(|s| s.opacity(0.35))
        .indicator_style(|s| {
            s.size(px(16.0))
                .items_center()
                .justify_center()
                .rounded(radius::sm())
                .bg(move || theme().input)
                .checked(|s| s.bg(move || theme().primary))
        })
        .indicator(icon(Icon::Check, 12.0).text_color(move || theme().primary_foreground).style_when(move || !checked(), Styled::hidden))
        .child(Type::Body.apply(text(label)))
}

/// How an avatar is filled: the solid lane colour (details), or its tint
/// with `foreground` initials (the history, beside the graph).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    Solid,
    Tint,
}

/// The hue an e-mail gets, the same everywhere.
pub fn hue_of(email: &str) -> usize {
    email.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b))) as usize
}

/// A person's initials: two at most, upper case.
pub fn initials(name: &str) -> String {
    name.split_whitespace().filter_map(|w| w.chars().next()).take(2).collect::<String>().to_uppercase()
}

/// A round badge of a person's initials, in a color of their e-mail.
pub fn avatar(name: &str, email: &str, size: f32, tone: Tone) -> View {
    let hue = hue_of(email);
    view()
        .size(px(size))
        .flex_shrink_0()
        .rounded_full()
        .items_center()
        .justify_center()
        .accessibility_elements_hidden(true)
        .bg(move || if tone == Tone::Solid { t::lane(hue) } else { t::lane_tint(hue) })
        .child(
            text(initials(name))
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || if tone == Tone::Solid { theme().primary_foreground } else { theme().foreground }),
        )
}

/// [`avatar`] in a recycled list cell: its initials and hue are bound.
pub fn avatar_bound(initials: impl Fn() -> SharedString + 'static, hue: impl Fn() -> usize + 'static, size: f32, tone: Tone) -> View {
    view()
        .size(px(size))
        .flex_shrink_0()
        .rounded_full()
        .items_center()
        .justify_center()
        .accessibility_elements_hidden(true)
        .bg(move || if tone == Tone::Solid { t::lane(hue()) } else { t::lane_tint(hue()) })
        .child(
            text(initials)
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || if tone == Tone::Solid { theme().primary_foreground } else { theme().foreground }),
        )
}

/// A rounded square of a name's first letter, in a color of the name: a
/// repository's mark in the tabs.
pub fn monogram(name: &str, size: f32) -> View {
    let letter: String = name.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().collect()).unwrap_or_default();
    let hue = name.bytes().fold(11u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b))) as usize;
    view()
        .size(px(size))
        .flex_shrink_0()
        .rounded(radius::md())
        .items_center()
        .justify_center()
        .accessibility_elements_hidden(true)
        .bg(move || t::lane(hue))
        .child(text(letter).text_xs().font_weight(FontWeight::MEDIUM).text_color(move || theme().primary_foreground))
}

/// What a ref chip names.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RefKind {
    Local,
    Remote,
    Tag,
}

/// A ref chip's geometry: its padding, glyphs, the gap between them and
/// its name's widest.
mod chip {
    use super::measure_text;
    pub const PAD: f32 = 6.0;
    pub const GLYPH: f32 = 12.0;
    pub const GAP: f32 = 4.0;
    pub const NAME_MAX: f32 = 160.0;
    /// A chip's width with its name shown up to `name_max` (1 pt spare
    /// for rounding).
    pub fn width(name: &str, remote_too: bool, name_max: f32) -> f32 {
        let named = (measure_text("500 12px system-ui", name).0 + 1.0).min(name_max);
        2.0 * PAD + GLYPH + GAP + named + if remote_too { GAP + GLYPH } else { 0.0 }
    }
}

/// A [`ref_chip`]'s natural width: its name whole, up to the 160 pt a name
/// truncates at.
pub fn ref_chip_width(name: &str, remote_too: bool) -> f32 {
    chip::width(name, remote_too, chip::NAME_MAX)
}

/// A ref's name on its commit's lane: a 20 pt chip tinted with the lane's
/// hue, a 12 pt glyph in the hue, the name in `foreground`, 12 pt medium.
/// HEAD's branch is tinted twice as strong, with a check. `remote_too`
/// adds a muted cloud (its remote branch points here as well). On a
/// `selected` row the chip takes the `background` fill, so its shape holds
/// on the selection's tint. Only the name gives way when space is short,
/// down to [`size::CHIP_NAME_MIN`] (a shorter name stays whole).
pub fn ref_chip(kind: RefKind, name: &str, lane: usize, head: bool, remote_too: bool, selected: impl Fn() -> bool + 'static) -> View {
    // The chip's floor: its padding and glyphs, and as much of the name as
    // `CHIP_NAME_MIN` (all of it when shorter; 1 pt spare for rounding).
    let floor = chip::width(name, remote_too, size::CHIP_NAME_MIN);
    chip_body(kind, name, lane, head, remote_too, selected, || chip::NAME_MAX).min_w(px(floor)).flex_shrink(1.0)
}

/// A [`ref_chip`]'s look, its name shown up to `name_max()` wide and not
/// at all at 0 (the glyph alone).
fn chip_body(
    kind: RefKind,
    name: &str,
    lane: usize,
    head: bool,
    remote_too: bool,
    selected: impl Fn() -> bool + 'static,
    name_max: impl Fn() -> f32 + Copy + 'static,
) -> View {
    use chip::{GAP, GLYPH, PAD};
    let glyph = match kind {
        _ if head => Icon::Check,
        RefKind::Local => Icon::Branch,
        RefKind::Remote => Icon::Cloud,
        RefKind::Tag => Icon::Tag,
    };
    let tint = if head { t::LANE_TINT * 2.0 } else { t::LANE_TINT };
    view()
        .flex_row()
        .items_center()
        .gap(px(GAP))
        .h(px(size::CHIP))
        .px(px(PAD))
        .overflow_hidden()
        .rounded(radius::sm())
        .bg(move || if selected() { theme().background } else { t::lane(lane).opacity(tint) })
        .child(icon(glyph, GLYPH).flex_shrink_0().text_color(move || t::lane(lane)))
        .child(
            text(name.to_owned())
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || theme().foreground)
                .truncate()
                .flex_shrink(1.0)
                .min_w(px(0.0))
                .max_w(move || px(name_max()))
                .style_when(move || name_max() <= 0.0, Styled::hidden),
        )
        .when(remote_too, |v| v.child(icon(Icon::Cloud, GLYPH).flex_shrink_0().text_color(move || theme().muted_foreground)))
}

/// One ref of a [`ref_stack`]: what [`ref_chip`] takes.
#[derive(Clone, Debug, PartialEq)]
pub struct RefLabel {
    pub kind: RefKind,
    pub name: String,
    pub head: bool,
    pub remote_too: bool,
}

/// Between the cards of a fanned [`ref_stack`]'s column.
const FAN_GAP: f32 = 2.0;
/// Round the cards of a fanned column, inside its plate.
const FAN_PAD: f32 = 3.0;
/// The labels a fanned column shows at most; a `+N` card counts the rest.
const FAN_MAX: usize = 6;
/// How much later than the card before it each card of a fanned column
/// sets out (ms).
const FAN_STAGGER: f32 = 12.0;
/// Between a row's edge and the plate of a fanned column's cards past it:
/// the row's inset focus ring (2 pt inside the edge) stays whole.
const FAN_RING_CLEAR: f32 = 1.0;

/// How much further than its pitch the first card above or below the
/// row of a fanned column (its top card on the row's middle, `row_h`
/// tall) sits, so the plate under the cards past the row starts
/// [`FAN_RING_CLEAR`] outside the row's edge (its focus ring) instead of
/// across it.
fn fan_clear(row_h: f32) -> f32 {
    // The first card below's top, from the row's top, at its pitch.
    let pitched = row_h / 2.0 + size::CHIP / 2.0 + FAN_GAP;
    (row_h + FAN_RING_CLEAR + FAN_PAD - pitched).max(0.0)
}

/// Where a card at `slot` sits, from the top card's top: its pitches, and
/// `clear` more past the row.
fn fan_y(slot: i32, clear: f32) -> f32 {
    slot as f32 * (size::CHIP + FAN_GAP) + slot.signum() as f32 * clear
}

/// The plates of a fanned column whose slots run `lo..=hi`, as (top,
/// height) from the column's top: one for the cards above the row, one
/// for the top card, one for the cards below it; each the cards' extent
/// and [`FAN_PAD`] round it, so none crosses the row's edges.
fn fan_plates(lo: i32, hi: i32, clear: f32) -> Vec<(f32, f32)> {
    let span = |a: i32, b: i32| (fan_y(a, clear) - fan_y(lo, clear), fan_y(b, clear) - fan_y(a, clear) + size::CHIP + 2.0 * FAN_PAD);
    let mut plates = Vec::with_capacity(3);
    if lo < 0 {
        plates.push(span(lo, -1));
    }
    plates.push(span(0, 0));
    if hi > 0 {
        plates.push(span(1, hi));
    }
    plates
}

/// Where the `cards` past the top one go in a fanned column, each in card
/// pitches from the top card (negative: above it), when `above` slots fit
/// above the top card and `below` below it: alternately below and above,
/// the first below; all below when the ones above would not fit there
/// (near the list's top), all above when the ones below would not (near
/// its bottom); with room for them on neither side, as many below as fit
/// and the rest above.
fn fan_slots(cards: usize, above: usize, below: usize) -> Vec<i32> {
    let up = cards / 2;
    let down = cards - up;
    let out = |i: usize| i as i32 + 1;
    if up <= above && down <= below {
        (0..cards).map(|i| if i % 2 == 0 { out(i / 2) } else { -out(i / 2) }).collect()
    } else if cards <= below {
        (0..cards).map(out).collect()
    } else if cards <= above {
        (0..cards).map(|i| -out(i)).collect()
    } else {
        let down = below.min(cards);
        (0..cards).map(|i| if i < down { out(i) } else { -out(i - down) }).collect()
    }
}

/// A commit's refs when it has two or more (docs/design/history-rows.md
/// §3.1): a stack of cards against the column's trailing edge, the first
/// label on top (HEAD's branch, when it is here), up to
/// [`size::STACK_LAYERS`] − 1 cards behind it each showing a
/// [`size::STACK_EDGE`] edge below it in the lane's hue, and `+N` before
/// the stack for the cards past that; the pile centred on the row. While
/// the mouse is over it, or `open` holds (the row has the keyboard), the
/// stack fades and the cards spread out from under the top
/// card into a column of whole chips floating over the rows around (an
/// overlay on a `background` plate, at most `room` wide), the top card on
/// the row, the others alternately below and above it, or all to the side
/// the list `area` has room on (see [`fan_slots`]); past [`FAN_MAX`]
/// labels a `+N` card ends it. The column takes no pointer: a press or a
/// hover there reaches the row under it, and the stack keeps its tooltip,
/// which names them all. It folds while `rest` does not hold (the list
/// scrolls) and opens only with the stack wholly inside `area`, so it
/// never leaves the list. It is decoration: the row's label names every
/// ref.
pub fn ref_stack(
    labels: &[RefLabel],
    lane: usize,
    selected: impl Fn() -> bool + Copy + 'static,
    open: impl Fn() -> bool + 'static,
    rest: impl Fn() -> bool + 'static,
    room: impl Fn() -> f32 + 'static,
    area: ElementRef,
) -> View {
    let n = labels.len();
    let behind = n.saturating_sub(1).min(size::STACK_LAYERS - 1);
    let more = n.saturating_sub(size::STACK_LAYERS);
    let edge = size::STACK_EDGE;
    let me = element_ref();

    // The pointer on the stack (the column takes none: it passes to the
    // stack and the rows under it).
    let hovered = signal(false);
    let rest = computed(rest);
    let fanned = computed(move || (hovered.get() || open()) && rest.get());

    // The column's items: the labels it shows, then a count for the rest.
    let shown_labels = n.min(FAN_MAX);
    let counted = n - shown_labels;
    let items = shown_labels + usize::from(counted > 0);
    // Each label's width without its name, and its name's whole (1 pt
    // spare for rounding; in the column, longer than a chip's usual 160).
    let bare: Vec<f32> =
        labels.iter().map(|l| 2.0 * chip::PAD + chip::GLYPH + if l.remote_too { chip::GAP + chip::GLYPH } else { 0.0 }).collect();
    let whole: Vec<f32> = labels.iter().map(|l| measure_text("500 12px system-ui", &l.name).0 + 1.0).collect();
    let count_w = 2.0 * chip::PAD + measure_text("400 12px system-ui", &format!("+{counted}")).0 + 1.0;
    // A label's name at most this wide in the column, `room` less the
    // plate's padding (0: its glyph alone), and its card's width.
    let room = computed(move || room().max(0.0));
    let name_max = {
        let bare = bare.clone();
        move |i: usize| {
            let max = room.get() - 2.0 * FAN_PAD - bare[i] - chip::GAP;
            if max < chip::GLYPH { 0.0 } else { max }
        }
    };
    let width = {
        let (bare, whole, name_max) = (bare.clone(), whole.clone(), name_max.clone());
        move |i: usize| {
            if i >= shown_labels {
                return count_w;
            }
            let max = name_max(i);
            if max <= 0.0 { bare[i] } else { bare[i] + chip::GAP + whole[i].min(max) }
        }
    };

    // Where each item is: its slot (the top card's 0), and how far from
    // the collapsed top card it starts (x, y), set when the fan opens.
    let pitch = size::CHIP + FAN_GAP;
    let slots = signal(vec![0_i32; items]);
    // The room the cards past the row keep from its edges (`fan_clear`).
    let clear = signal(0.0_f32);
    let from_x: Vec<AnimatedValue> = (0..items).map(|_| animated_value(0.0)).collect();
    let from_y: Vec<AnimatedValue> = (0..items).map(|_| animated_value(0.0)).collect();
    // The collapsed pile is centred on the row: its top card is up half
    // the edges below it.
    let lift = behind as f32 * edge / 2.0;

    // The fan's progress, 0 stacked to 1 fanned; the column shows from the
    // moment it starts out until it is back in the stack.
    let reduced = reduce_motion();
    let p = animated_value(0.0);
    let shown = signal(false);
    // Each change bumps the generation: a measure or a fold's timer acts
    // only if no fan or fold came after it. Mounted fanned (a selected row
    // scrolled into view), it opens at once; folded by the list moving, it
    // goes at once, before it can ride its row out of the list.
    let generation = stored(0_u64);
    let was = stored(false);
    let first = stored(true);
    let (fx, fy, fw) = (from_x.clone(), from_y.clone(), width.clone());
    effect(move || {
        let on = fanned.get();
        let instant = reduced || first.replace(false) || !untracked(|| rest.get());
        if was.replace(on) == on {
            return;
        }
        let mine = generation.with(|g| *g) + 1;
        generation.replace(mine);
        let current = move || generation.try_with(|g| *g == mine).unwrap_or(false);
        if on {
            let (from_x, from_y, width) = (fx.clone(), fy.clone(), fw.clone());
            spawn(async move {
                let stack = me.measure().await;
                let viewport = area.measure().await;
                if !current() {
                    return;
                }
                // Only with the stack wholly in the list's viewport: a row
                // cut at its edge (scrolled off, or under the header) opens
                // when the list next comes to rest with it inside.
                let inside = stack.zip(viewport).is_none_or(|(s, l)| {
                    let (top, bottom) = (l.page.y.0, l.page.y.0 + l.frame.size.height.0);
                    s.page.y.0 >= top - 0.5 && s.page.y.0 + s.frame.size.height.0 <= bottom + 0.5
                });
                if !inside {
                    return;
                }
                // The stack is its row's height: the cards past the row
                // keep clear of its edges.
                let gap = stack.map_or(0.0, |s| fan_clear(s.frame.size.height.0));
                // The slots above and below the top card inside the list
                // (unbounded when either is not laid out).
                let (above, below) = stack.zip(viewport).map_or((usize::MAX, usize::MAX), |(stack, l)| {
                    let mid = stack.page.y.0 + stack.frame.size.height.0 / 2.0;
                    let fit = |d: f32| ((d - size::CHIP / 2.0 - FAN_PAD - gap) / pitch).floor().max(0.0) as usize;
                    (fit(mid - l.page.y.0), fit(l.page.y.0 + l.frame.size.height.0 - mid))
                });
                let mut at = vec![0];
                at.extend(fan_slots(items - 1, above, below));
                let stack_w = stack.map_or(0.0, |s| s.frame.size.width.0);
                for i in 0..items {
                    from_x[i].set((stack_w - FAN_PAD - untracked(|| width(i))).max(0.0));
                    from_y[i].set(-fan_y(at[i], gap) - lift);
                }
                clear.set(gap);
                slots.set(at);
                shown.set(true);
                if instant {
                    p.set(1.0);
                } else {
                    p.timing(1.0, motion::FAST, Easing::EaseOut);
                }
            });
        } else if instant {
            p.set(0.0);
            shown.set(false);
        } else {
            p.timing(0.0, motion::FAST, Easing::EaseInOut);
            set_timeout(Duration::from_millis(motion::FAST as u64), move || {
                if current() {
                    shown.set(false);
                }
            });
        }
    });
    let folded = p.interpolate(&[0.0, 1.0], &[1.0, 0.0]);

    // The stack: the top card, and below it the lower edges of the cards
    // behind, each `edge` further down (the 1 pt above it the row's own,
    // so each reads as its own card) and narrowed by `inset` a side per
    // card, fainter the deeper. The edges take no width, so a column no
    // wider than the top card still shows them; the pile is centred on
    // the row. The top card's name gives way down to its floor; past that
    // the stack clips at the leading edge. It fades out as the fan opens.
    let inset = size::STACK_INSET;
    let edge_strip = |k: usize| {
        let k32 = k as f32;
        view()
            .absolute()
            .top(px(size::CHIP + (k32 - 1.0) * edge + 1.0))
            .h(px(edge - 1.0))
            .left(px(k32 * inset))
            .right(px(k32 * inset))
            .rounded_b(radius::sm())
            .bg(move || t::stack_edge(lane, k))
    };
    let top = &labels[0];
    // What the stack does not show is counted inside its top card, at its
    // trailing end, so the pile is one shape.
    let count = (more > 0).then(|| format!("+{more}"));
    let count_w = count.as_ref().map_or(0.0, |c| chip::GAP + 7.0 * c.chars().count() as f32);
    let top_floor = chip::width(&top.name, top.remote_too, size::CHIP_NAME_MIN) + count_w;
    let mut top_card = ref_chip(top.kind, &top.name, lane, top.head, top.remote_too, selected).min_w(px(top_floor));
    if let Some(count) = count {
        top_card = top_card
            .child(text(count).text_xs().font_weight(FontWeight::MEDIUM).text_color(move || theme().muted_foreground).flex_shrink_0());
    }
    let stack = view()
        .relative()
        .flex_row()
        .items_center()
        .flex_shrink(1.0)
        .min_w(px(top_floor))
        .mb(px(2.0 * lift))
        .children((1..=behind).map(edge_strip))
        .child(top_card);
    let collapsed = view()
        .flex_row()
        .items_center()
        .justify_end()
        .gap(px(4.0))
        .w(percentage(1.0))
        .h(percentage(1.0))
        .overflow_hidden()
        .bind_opacity(&folded)
        .child(stack);

    // The column, an overlay over the rows around: a `background` plate
    // with a hairline, the cards on it at their slots (whole chips, in
    // their lane's tint even on a selected row: the plate is not the
    // selection), taking no pointer, each starting under the collapsed top card and sliding
    // to its slot as it fades in, a little after the one before it. The
    // top card is laid over the stack and drawn above the others.
    let names = labels.iter().map(|l| l.name.as_str()).collect::<Vec<_>>().join(", ");
    let id = format!("refs-{}", labels[0].name);
    let labels: std::rc::Rc<[RefLabel]> = labels.into();
    let column = {
        let (from_x, from_y) = (from_x.clone(), from_y.clone());
        move || {
            let lo = move || slots.with(|s| s.iter().copied().min().unwrap_or(0));
            let hi = move || slots.with(|s| s.iter().copied().max().unwrap_or(0));
            // The top card is laid over the stack once it is laid out.
            let top_ref = element_ref();
            let laid = signal(false);
            let widest = {
                let width = width.clone();
                move || (0..items).map(&width).fold(0.0, f32::max)
            };
            // A plate above the row, one on it and one below it (each
            // shown while it has cards), none across the row's edges.
            let plates = computed(move || {
                let (lo, hi) = (lo(), hi());
                let mut shown: [Option<(f32, f32)>; 3] = [None; 3];
                let plates = fan_plates(lo, hi, clear.get());
                let mut plates = plates.into_iter();
                if lo < 0 {
                    shown[0] = plates.next();
                }
                shown[1] = plates.next();
                if hi > 0 {
                    shown[2] = plates.next();
                }
                shown
            });
            let plate = move |k: usize| {
                let at = move || plates.with(|p| p[k]);
                view()
                    .absolute()
                    .top(move || px(at().map_or(0.0, |(top, _)| top)))
                    .h(move || px(at().map_or(0.0, |(_, h)| h)))
                    .left(px(0.0))
                    .right(px(0.0))
                    .rounded(radius::sm())
                    .border_1()
                    .border_color(move || theme().border)
                    .bg(move || theme().background)
                    .bind_opacity(&p)
                    .style_when(move || at().is_none(), Styled::hidden)
            };
            let mut cards = Vec::with_capacity(items);
            for i in (0..items).rev() {
                let width = width.clone();
                let body = if i < shown_labels {
                    let l = &labels[i];
                    let name_max = name_max.clone();
                    let max = computed(move || name_max(i));
                    chip_body(l.kind, &l.name, lane, l.head, l.remote_too, || false, move || max.get())
                } else {
                    view()
                        .flex_row()
                        .items_center()
                        .h(px(size::CHIP))
                        .px(px(chip::PAD))
                        .child(Type::Meta.apply(text(format!("+{counted}"))).flex_shrink_0())
                };
                let start = if i == 0 { 0.0 } else { (FAN_STAGGER * (i - 1) as f32 / motion::FAST).min(0.5) };
                let out = p.interpolate(&[start, 1.0], &[1.0, 0.0]);
                let card = body
                    .absolute()
                    .left(px(FAN_PAD))
                    .top(move || px(FAN_PAD + fan_y(slots.with(|s| s[i]), clear.get()) - fan_y(lo(), clear.get())))
                    .w(move || px(width(i)))
                    .bind_translate_x(&out.mul(&from_x[i]))
                    .bind_translate_y(&out.mul(&from_y[i]));
                cards.push(if i == 0 {
                    card.element_ref(&top_ref).on_layout(move |_: &Bounds<Points>| laid.set(true))
                } else {
                    card.bind_opacity(&p.interpolate(&[start, 1.0], &[0.0, 1.0]))
                });
            }
            overlay().anchor(&me).cover(&top_ref, move || laid.get()).pointer_events(PointerEvents::None).child(
                view()
                    .relative()
                    .w(move || px(widest() + 2.0 * FAN_PAD))
                    .h(move || px(fan_y(hi(), clear.get()) - fan_y(lo(), clear.get()) + size::CHIP + 2.0 * FAN_PAD))
                    .accessibility_elements_hidden(true)
                    .test_id("ref-fan")
                    .children((0..3).map(plate))
                    .children(cards),
            )
        }
    };

    view()
        .relative()
        .flex_1()
        .min_w(px(0.0))
        .h(percentage(1.0))
        .flex_row()
        .items_center()
        .justify_end()
        .element_ref(&me)
        .accessibility_elements_hidden(true)
        .test_id(&id)
        .tooltip(hint(names))
        .on_mouse_enter(move |_: &MouseEvent| hovered.set(true))
        .on_mouse_leave(move |_: &MouseEvent| hovered.set(false))
        .child(collapsed)
        .child(when(move || shown.get(), column))
}

/// A view that shows `content` only once `REVEAL_DELAY` has passed, so a
/// fast load never flashes it.
pub fn after_delay(content: impl IntoElement) -> View {
    let shown = signal(false);
    set_timeout(Duration::from_millis(motion::REVEAL_DELAY as u64), move || shown.set(true));
    view().style_when(move || !shown.get(), Styled::hidden).child(content)
}

/// A skeleton: what it holds breathes (1 ↔ 0.55; still at 0.7 under
/// reduced motion), hidden from screen readers, after `REVEAL_DELAY`.
pub fn skeleton(content: impl IntoElement) -> View {
    let breath = motion();
    if reduce_motion() {
        breath.value(MotionChannel::Opacity).set(0.7);
    } else {
        breath.play(motion::breath());
    }
    after_delay(view().bind_motion(&breath).accessibility_elements_hidden(true).child(content))
}

/// One bar of a skeleton, `width` wide.
pub fn skeleton_bar(width: impl Into<Length>) -> View {
    let width: Length = width.into();
    view().w(width).h(px(10.0)).flex_shrink_0().rounded(radius::sm()).bg(t::skeleton)
}

/// One version of an image in its diff (D4): its side's name in Label, the
/// picture fitted in a `secondary` well (or `missing` there, in Meta, when
/// there is no picture), and its size and dimensions in Meta under it. A
/// group named "Before, 1.2 KB · 640 × 480".
pub fn image_version(
    side: &'static str,
    src: impl Fn() -> Option<SharedString> + Copy + 'static,
    caption: impl Fn() -> SharedString + Copy + 'static,
    missing: impl Fn() -> SharedString + Copy + 'static,
) -> View {
    let spoken = move || {
        let what = if caption().is_empty() { missing() } else { caption() };
        SharedString::from(format!("{side}, {what}"))
    };
    view()
        .flex_1()
        .min_w(px(0.0))
        .gap_2()
        .role(AccessibilityRole::Group)
        .label(spoken)
        .child(Type::Eyebrow.apply(text(side.to_uppercase())))
        .child(
            view()
                .flex_1()
                .min_h(px(0.0))
                .p_4()
                .items_center()
                .justify_center()
                .rounded(radius::md())
                .bg(move || theme().secondary)
                .child(
                    image(move || nsh_core::element::ImageSrc::from(src().unwrap_or_default()))
                        .object_fit(ResizeMode::ScaleDown)
                        .max_w(relative(1.0))
                        .max_h(relative(1.0))
                        .style_when(move || src().is_none(), Styled::hidden),
                )
                .child(Type::Meta.apply(text(missing)).style_when(move || src().is_some(), Styled::hidden)),
        )
        .child(Type::Meta.apply(text(caption)).truncate().style_when(move || caption().is_empty(), Styled::hidden))
}

/// A pane's empty state: a title (Title, or Hero for the window), a hint
/// in Meta and an optional action under it, centred at a third of the
/// pane's height.
pub fn empty_state(
    title: impl IntoReactive<SharedString>,
    ty: Type,
    hint: impl IntoReactive<SharedString>,
    action: Option<AnyElement>,
) -> View {
    view()
        .flex_1()
        .items_center()
        .px_4()
        .child(view().flex_grow(1.0))
        .child(ty.apply(text(title)).text_center())
        .child(Type::Meta.apply(text(hint)).text_center().mt_2())
        .child(action.map(|a| view().mt_6().child(a)))
        .child(view().flex_grow(2.0))
}

// --- Settings' controls (docs/design/settings.md, section 3) -------------

/// Whether a text field has the keyboard, for the Edit menu (its Undo and
/// Redo are the field's then). Made once, at the root.
#[derive(Clone, Copy)]
struct Editing(Signal<bool>);

/// Starts following whether a text field is edited ([`editing`]). Call
/// once, in the root.
pub fn provide_editing() {
    provide_context(Editing(signal(false)));
}

/// A text field has the keyboard (tracked).
pub fn editing() -> bool {
    use_context::<Editing>().is_some_and(|Editing(e)| e.get())
}

/// `field` tells [`editing`] when it takes and loses the keyboard.
pub fn tracks_editing(field: nsh_base::Input) -> nsh_base::Input {
    let Some(Editing(editing)) = use_context::<Editing>() else { return field };
    // A field that goes while focused hears no blur.
    cleanup(move || editing.set(false));
    field.on_focus(move || editing.set(true)).on_blur(move || editing.set(false))
}

/// A page of Settings: its title (Hero, a header for screen readers),
/// `note` under it, 32 below them the first setting, and 24 between
/// settings. The page is a region named by its title.
pub fn settings_page(title: &'static str, note: impl IntoElement, settings: impl IntoIterator<Item = View>) -> View {
    view()
        .role(AccessibilityRole::Region)
        .label(title)
        .child(Type::Hero.apply(text(title)).role(AccessibilityRole::Header))
        .child(note)
        .child(view().mt_8().gap_6().children(settings))
}

/// A row of [`page_list`], and the gap between rows.
const PAGE_ROW_H: f32 = 32.0;
const PAGE_ROW_GAP: f32 = 2.0;

/// The list of a paged view's pages (Settings): a tab list of rows, each a
/// glyph and a name, one Tab stop (the selected row) whose ↑ and ↓ move
/// and choose, stopping at either end. One `rail_selection` fill slides to
/// the selected row, as the rail's does (instant under reduced motion).
/// Each change of `focus` (and its first value) gives the selected row
/// the keyboard.
pub fn page_list(
    label: &'static str,
    pages: Vec<(Icon, &'static str)>,
    selected: impl Fn() -> usize + Copy + 'static,
    on_change: impl Fn(usize) + Copy + 'static,
    focus: Option<Signal<u64>>,
) -> View {
    let count = pages.len();
    let refs: Vec<ElementRef> = pages.iter().map(|_| element_ref()).collect();
    // A focus asked for before the rows are laid out waits for them: a
    // view takes the keyboard once it is on screen.
    let laid = stored(vec![false; count]);
    let pending = stored(false);
    if let Some(focus) = focus {
        let refs = refs.clone();
        effect(move || {
            focus.get();
            let at = untracked(selected);
            if laid.with(|l| l.get(at).copied().unwrap_or(false)) {
                refs[at].focus();
            } else {
                pending.replace(true);
            }
        });
    }
    let focused = signal(false);
    {
        let refs = refs.clone();
        effect(move || {
            if !focused.get() {
                return;
            }
            for (key, by) in [("down", 1_isize), ("up", -1)] {
                let refs = refs.clone();
                on_key_with(key, KeyOptions { for_focus: true, ..KeyOptions::default() }, move |_| {
                    let next = untracked(selected).saturating_add_signed(by).min(count - 1);
                    on_change(next);
                    refs[next].focus();
                });
            }
        });
    }
    let row_y = |i: usize| i as f32 * (PAGE_ROW_H + PAGE_ROW_GAP);
    let y = animated_value(row_y(untracked(selected)));
    effect(move || {
        let to = row_y(selected());
        if reduce_motion() {
            y.set(to);
        } else {
            y.timing(to, motion::BASE, Easing::EaseInOut);
        }
    });
    let fill = view()
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .right(px(0.0))
        .h(px(PAGE_ROW_H))
        .rounded(radius::md())
        .bg(t::rail_selection)
        .accessibility_elements_hidden(true)
        .bind_translate_y(&y);
    let rows = pages.into_iter().enumerate().map(move |(i, (glyph, name))| {
        let chosen = move || selected() == i;
        let me = refs[i];
        view()
            .element_ref(&me)
            .on_press(move || on_change(i))
            .role(AccessibilityRole::Tab)
            .label(name)
            .accessibility_state(move || AccessibilityState { selected: chosen(), ..AccessibilityState::default() })
            .focusable(chosen)
            .on_focus(move || focused.set(true))
            .on_blur(move || focused.set(false))
            .on_layout(move |b: &Bounds<Points>| {
                let shown = b.size.height.0 > 0.0;
                laid.with(|l| {
                    if let Some(slot) = l.get_mut(i) {
                        *slot = shown;
                    }
                });
                if shown && untracked(selected) == i && pending.replace(false) {
                    me.focus();
                }
            })
            .flex_row()
            .items_center()
            .gap_2()
            .h(px(PAGE_ROW_H))
            .px_2()
            .rounded(radius::md())
            .transition_colors()
            .duration(motion::INSTANT)
            .text_color(move || if chosen() { theme().foreground } else { theme().muted_foreground })
            // The selected row's background is the sliding fill: its
            // hover wash is none, so a pointer left on it keeps the slide
            // in sight.
            .hover(move |h| {
                h.text_color(move || theme().foreground)
                    .bg(move || if chosen() { theme().secondary.opacity(0.0) } else { theme().secondary })
            })
            .focus_visible(focus_ring_inset)
            .child(icon(glyph, size::GLYPH_SM))
            .child(Type::Body.apply(text(name)).style_with(move |s| if chosen() { s.font_weight(FontWeight::MEDIUM) } else { s }))
    });
    view().role(AccessibilityRole::Tablist).label(label).relative().gap(px(PAGE_ROW_GAP)).child(fill).children(rows.collect::<Vec<_>>())
}

/// One setting: its name (Heading), an optional description (Meta) 4
/// under it, then the control 8 under that. All on the column's spine.
pub fn setting(label: &'static str, description: Option<&'static str>, control: impl IntoElement) -> View {
    view()
        .gap_2()
        .child(view().gap_1().child(Type::Heading.apply(text(label))).child(description.map(|d| Type::Meta.apply(text(d)))))
        .child(control)
}

/// A segmented choice of a few options (Appearance, Fetch automatically):
/// one Tab stop whose arrows move and choose, one `secondary` fill that
/// slides to the chosen segment. `options` are a glyph (or none), the
/// segment's text, and what screen readers call it. Each change of
/// `focus` (and its first value) gives the chosen segment the keyboard.
pub fn choice(
    label: &'static str,
    options: Vec<(Option<Icon>, &'static str, &'static str)>,
    selected: impl Fn() -> usize + Copy + 'static,
    on_change: impl Fn(usize) + Copy + 'static,
    focus: Option<Signal<u64>>,
) -> impl IntoElement {
    let refs: Vec<ElementRef> = options.iter().map(|_| element_ref()).collect();
    let frames = signal(vec![(0.0_f32, 0.0_f32); options.len()]);
    // A focus asked for before the segments are laid out waits for them:
    // a view takes the keyboard once it is on screen.
    let pending = stored(false);
    if let Some(focus) = focus {
        let refs = refs.clone();
        effect(move || {
            focus.get();
            let at = untracked(selected);
            if frames.with_untracked(|f| f.get(at).is_some_and(|b| b.1 > 0.0)) {
                refs[at].focus();
            } else {
                pending.replace(true);
            }
        });
    }
    let x = animated_value(0.0);
    let placed = stored(false);
    effect(move || {
        let at = selected();
        let Some((to, width)) = frames.with(|f| f.get(at).copied()) else { return };
        if width <= 0.0 {
            return;
        }
        if reduce_motion() || !placed.replace(true) {
            x.set(to);
        } else {
            x.timing(to, motion::BASE, Easing::EaseInOut);
        }
    });
    let width = move || px(frames.with(|f| f.get(selected()).map_or(0.0, |b| b.1)));
    let fill = view()
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .h(px(size::MD))
        .w(width)
        .rounded(radius::md())
        .bg(move || theme().secondary)
        .accessibility_elements_hidden(true)
        .bind_translate_x(&x);
    // One Tab stop, the chosen segment; while one has the keyboard the
    // arrows move it and choose (WAI-ARIA's radio group, as
    // `nsh_base::radio_group`, which cannot be given the focus by a ref).
    let count = options.len();
    let focused = signal(false);
    {
        let refs = refs.clone();
        effect(move || {
            if !focused.get() {
                return;
            }
            for (key, by) in [("right", 1), ("down", 1), ("left", count - 1), ("up", count - 1)] {
                let refs = refs.clone();
                on_key_with(key, KeyOptions { for_focus: true, ..KeyOptions::default() }, move |_| {
                    let next = (untracked(selected) + by) % count;
                    on_change(next);
                    refs[next].focus();
                });
            }
        });
    }
    let segments = options.into_iter().enumerate().map(move |(i, (glyph, caption, name))| {
        let chosen = move || selected() == i;
        let me = refs[i];
        view()
            .element_ref(&me)
            .on_press(move || on_change(i))
            .accessibility_state(move || {
                let on = chosen();
                AccessibilityState {
                    checked: Some(if on { nsh_core::Checked::True } else { nsh_core::Checked::False }),
                    selected: on,
                    ..AccessibilityState::default()
                }
            })
            .role(AccessibilityRole::Radio)
            .label(name)
            .focusable(chosen)
            .on_focus(move || focused.set(true))
            .on_blur(move || focused.set(false))
            .on_layout(move |b: &Bounds<Points>| {
                let frame = (b.origin.x.0, b.size.width.0);
                frames.update(|f| {
                    if let Some(slot) = f.get_mut(i) {
                        *slot = frame;
                    }
                });
                if frame.1 > 0.0 && untracked(selected) == i && pending.replace(false) {
                    me.focus();
                }
            })
            .flex_row()
            .items_center()
            .gap_1p5()
            .h(px(size::MD))
            .px_3()
            .rounded(radius::md())
            .transition_colors()
            .duration(motion::INSTANT)
            .text_color(move || if chosen() { theme().foreground } else { theme().muted_foreground })
            // An unselected segment's wash is `muted`; the chosen one has
            // none, because the sliding fill is its background (a pointer
            // left on a segment just chosen must not hide the slide). The
            // variant is built once, so which it is reads `chosen` in the
            // colour's binding, not here.
            .hover(move |h| {
                h.text_color(move || theme().foreground).bg(move || if chosen() { theme().muted.opacity(0.0) } else { theme().muted })
            })
            .active(|s| s.bg(move || theme().input).scale(motion::PRESS))
            .focus_visible(focus_ring)
            .disabled_style(|s| s.opacity(0.35))
            .child(glyph.map(|g| icon(g, size::GLYPH_SM)))
            .child(text(caption).text_sm())
    });
    view()
        .role(AccessibilityRole::Radiogroup)
        .label(label)
        .relative()
        .flex_row()
        .self_start()
        .gap(px(2.0))
        .child(fill)
        .children(segments.collect::<Vec<_>>())
}

/// An accent's swatch in a row of them (inside a radio group the caller
/// names "Accent"): a 20 pt disc of its colour, a check on the chosen one.
pub fn swatch(accent: t::Accent, selected: impl Fn() -> bool + Copy + 'static, on_choose: impl Fn() + 'static) -> impl IntoElement {
    let check = motion();
    let first = stored(true);
    effect(move || {
        let on = selected();
        let instant = reduce_motion() || first.replace(false);
        let (opacity, scale) = if on { (1.0, 1.0) } else { (0.0, 0.6) };
        if instant {
            check.value(MotionChannel::Opacity).set(opacity);
            check.value(MotionChannel::Scale).set(scale);
        } else {
            // In: grows from (0, 0.6) to rest; out: shrinks from rest to it.
            let hidden = [(MotionChannel::Opacity, 0.0), (MotionChannel::Scale, 0.6)];
            if on {
                check.play(motion::enter(motion::BASE, Easing::EaseOut, &hidden));
            } else {
                check.play(motion::exit(motion::FAST, Easing::EaseIn, &hidden));
            }
        }
    });
    nsh_base::radio()
        .checked(selected)
        .on_change(move |_: &bool| on_choose())
        .accessibility_label(accent.name())
        .hit_slop(EdgeInsets::all(px(4.0)))
        .size(px(20.0))
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(move || accent.swatch())
        .outline_offset(px(2.0))
        .transition_colors()
        .duration(motion::INSTANT)
        .hover(|s| s.outline(px(2.0)).outline_color(move || theme().input))
        .active(|s| s.scale(0.9))
        .focus_visible(|s| s.outline(px(2.0)).outline_offset(px(2.0)).outline_color(move || theme().ring))
        .disabled_style(|s| s.opacity(0.35))
        .child(icon(Icon::Check, 12.0).text_color(move || accent.swatch_foreground()).bind_motion(&check))
}

/// A switch and its label: the track (28 × 16, `input`, `primary` while
/// on) on the spine, its thumb gliding 12 pt, then 12 pt and the label
/// (Heading) with its description (Meta) 4 under it.
pub fn switch(
    label: &'static str,
    description: Option<&'static str>,
    on: impl Fn() -> bool + Copy + 'static,
    on_change: impl Fn(bool) + 'static,
) -> impl IntoElement {
    nsh_base::switch()
        .checked(on)
        .on_change(move |v: &bool| on_change(*v))
        .accessibility_label(label)
        .flex_row()
        .items_start()
        .gap_3()
        .self_start()
        .rounded(radius::sm())
        .focus_visible(|s| s.outline(px(2.0)).outline_offset(px(2.0)).outline_color(move || theme().ring))
        .disabled_style(|s| s.opacity(0.35))
        .track_style(|s| {
            s.w(px(28.0))
                .h(px(16.0))
                .mt(px(2.0))
                .p(px(2.0))
                .flex_shrink_0()
                .rounded_full()
                .bg(move || theme().input)
                .transition_colors()
                .duration(motion::FAST)
                .checked(|s| s.bg(move || theme().primary))
        })
        .thumb_style(|s| {
            s.size(px(12.0))
                .rounded_full()
                .bg(move || theme().muted_foreground)
                .transition_transform()
                .duration(if reduce_motion() { 0.0 } else { motion::FAST })
                .checked(|s| s.bg(move || theme().primary_foreground).translate_x(px(12.0)))
        })
        .child(view().gap_1().child(Type::Heading.apply(text(label))).child(description.map(|d| Type::Meta.apply(text(d)))))
}

/// A radio of a vertical group (Pull): a 16 pt disc (`primary` with a dot
/// while checked), 8 pt, its label (Body) and description (Meta) under
/// it, which screen readers hear as its hint.
pub fn radio(
    label: &'static str,
    description: &'static str,
    checked: impl Fn() -> bool + Copy + 'static,
    on_choose: impl Fn() + 'static,
) -> impl IntoElement {
    let dot = animated_value(if untracked(checked) { 1.0 } else { 0.0 });
    effect(move || {
        let to = if checked() { 1.0 } else { 0.0 };
        if reduce_motion() {
            dot.set(to);
        } else {
            dot.timing(to, motion::FAST, Easing::EaseOut);
        }
    });
    nsh_base::radio()
        .checked(checked)
        .on_change(move |_: &bool| on_choose())
        .accessibility_label(label)
        .group()
        .flex_row()
        .items_start()
        .gap_2()
        .self_start()
        .rounded(radius::sm())
        .focus_visible(|s| s.outline(px(2.0)).outline_offset(px(2.0)).outline_color(move || theme().ring))
        .disabled_style(|s| s.opacity(0.35))
        .child(
            view()
                .size(px(16.0))
                .mt(px(2.0))
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .rounded_full()
                .transition_colors()
                .duration(motion::INSTANT)
                .bg(move || if checked() { theme().primary } else { theme().input })
                .group_hover(move |s| {
                    if checked() {
                        s.bg(move || theme().primary.opacity(0.9))
                    } else {
                        s.bg(move || theme().muted_foreground.opacity(0.35))
                    }
                })
                .group_active(|s| s.scale(motion::PRESS_ICON))
                .accessibility_elements_hidden(true)
                .child(view().size(px(6.0)).rounded_full().bg(move || theme().primary_foreground).bind_scale(&dot)),
        )
        .child(view().gap_1().child(Type::Body.apply(text(label))).child(Type::Meta.apply(text(description))))
}

/// A command to run in Terminal (`gh auth login`), on a `secondary` well,
/// selectable, with Copy, whose glyph swaps to a check once copied.
pub fn command_line(command: &'static str) -> View {
    let copied = signal(false);
    let label = move || SharedString::from(if copied.get() { "Copied" } else { "Copy command" });
    let glyph = |which: Icon, shown: bool| {
        let m = motion();
        // The first pass places the glyph without playing; after it, the
        // incoming glyph grows in from (0, 0.6) and the outgoing one
        // shrinks out to it.
        let first = stored(true);
        effect(move || {
            let on = copied.get() == shown;
            let hidden = [(MotionChannel::Opacity, 0.0), (MotionChannel::Scale, 0.6)];
            if reduce_motion() || first.replace(false) {
                let (opacity, scale) = if on { (1.0, 1.0) } else { (0.0, 0.6) };
                m.value(MotionChannel::Opacity).set(opacity);
                m.value(MotionChannel::Scale).set(scale);
            } else if on {
                m.play(motion::enter(motion::BASE, Easing::EaseOut, &hidden));
            } else {
                m.play(motion::exit(motion::BASE, Easing::EaseOut, &hidden));
            }
        });
        icon(which, size::GLYPH_SM).bind_motion(&m)
    };
    let copy = icon_frame("Copy command".into(), IconSize::Sm)
        .accessibility_label(move || Some(label()))
        .on_press(move || {
            set_clipboard(command);
            copied.set(true);
            set_timeout(Duration::from_millis(1500), move || copied.set(false));
        })
        .child(
            view()
                .relative()
                .size(px(size::GLYPH_SM))
                .child(view().absolute().child(glyph(Icon::Copy, false)))
                .child(view().absolute().child(glyph(Icon::Check, true))),
        );
    view()
        .flex_row()
        .items_center()
        .gap_1()
        .self_start()
        .h(px(size::MD))
        .pl_2()
        .pr(px(2.0))
        .rounded(radius::md())
        .bg(move || theme().secondary)
        .role(AccessibilityRole::Group)
        .label(format!("Command: {command}"))
        .child(Type::Mono.apply(text(command)).text_color(move || theme().foreground).selectable(true))
        .child(view().tooltip(hint_bound(label)).child(copy))
}

/// The repository rail's fold (docs/design/rail.md), as its rows follow
/// it: while `narrow` they are laid out to their marks (words not laid
/// out); `labels` shows the words, fading. Folding, the words fade out
/// before the rail narrows; unfolding, they fade in after it widens.
#[derive(Clone, Copy)]
pub struct RailFold {
    pub narrow: Signal<bool>,
    pub labels: Signal<bool>,
}

impl RailFold {
    /// `child`, the words of a rail row: fading with `labels`, not laid
    /// out while `narrow`.
    pub fn words(self, child: impl IntoElement) -> View {
        let fade = if reduce_motion() { 0.0 } else { motion::FAST };
        view()
            .min_w(px(0.0))
            .opacity(move || if self.labels.get() { 1.0_f32 } else { 0.0 })
            .transition_opacity()
            .duration(fade)
            .ease_out()
            .style_when(move || self.narrow.get(), Styled::hidden)
            .child(child)
    }
}

/// The rail's fold control at its foot: an SM icon button whose chevron
/// points the way the rail would go (left to fold, right to unfold),
/// turning as it does; "Collapse repositories" or "Expand repositories".
pub fn fold_toggle(collapsed: impl Fn() -> bool + Copy + 'static, on_press: impl Fn() + 'static) -> View {
    let angle = animated_value(if untracked(collapsed) { 0.0 } else { 180.0 });
    effect(move || {
        let to = if collapsed() { 0.0 } else { 180.0 };
        if reduce_motion() {
            angle.set(to);
        } else {
            angle.timing(to, motion::BASE, Easing::EaseInOut);
        }
    });
    let label = move || SharedString::from(if collapsed() { "Expand repositories" } else { "Collapse repositories" });
    view().tooltip(hint_bound(move || SharedString::from(format!("{} (⌃⌘S)", label())))).child(
        icon_frame(SharedString::default(), IconSize::Sm)
            .accessibility_label(move || Some(label()))
            .on_press(on_press)
            .child(icon(Icon::ChevronRight, size::GLYPH_SM).bind_transform(nsh_core::TransformKind::Rotate, &angle)),
    )
}

/// A footer row of the rail (Open repository, Settings): a 24 pt
/// `secondary` well with a glyph, then the label; the `rail_selection`
/// fill and a medium label while `selected`. Folded (`fold`), the well
/// alone, `hint` its tooltip. `at` names the row's button.
pub fn rail_item(
    glyph: Icon,
    label: &'static str,
    hint: &'static str,
    selected: impl Fn() -> bool + Copy + 'static,
    fold: RailFold,
    at: ElementRef,
    on_press: impl Fn() + 'static,
) -> View {
    view()
        .tooltip(hint_if(move || SharedString::from(hint), move || fold.narrow.get()))
        .child(rail_row(glyph, label, selected, fold, on_press).element_ref(&at))
}

fn rail_row(
    glyph: Icon,
    label: &'static str,
    selected: impl Fn() -> bool + Copy + 'static,
    fold: RailFold,
    on_press: impl Fn() + 'static,
) -> nsh_base::ButtonElement {
    base_button()
        .on_press(on_press)
        .accessibility_label(label)
        .selected(selected)
        .flex_row()
        .items_center()
        .gap_2()
        .h(px(36.0))
        .mx_2()
        .px_2()
        .rounded(radius::md())
        .text_color(move || theme().muted_foreground)
        .transition_colors()
        .duration(motion::FAST)
        .hover(|s| s.bg(move || theme().secondary).text_color(move || theme().foreground))
        .active(|s| s.bg(move || theme().sidebar_accent))
        .style_with(move |s| if selected() { s.bg(t::rail_selection).text_color(move || theme().foreground) } else { s })
        .focus_visible(focus_ring)
        .child(
            view()
                .size(px(size::SM))
                .items_center()
                .justify_center()
                .rounded(radius::md())
                .bg(move || theme().secondary)
                .child(icon(glyph, size::GLYPH_SM)),
        )
        .child(fold.words(
            Type::Body.apply(text(label)).truncate().style_with(move |s| if selected() { s.font_weight(FontWeight::MEDIUM) } else { s }),
        ))
}

/// `path` with the home folder written `~`.
pub fn tilde(path: &std::path::Path) -> String {
    let full = path.display().to_string();
    match std::env::var("HOME") {
        Ok(home) if !home.is_empty() && full.starts_with(&home) => format!("~{}", &full[home.len()..]),
        _ => full,
    }
}

/// A remote of the shown repository in Settings ▸ Repositories
/// (docs/design/everyday-git-2.md, A14): its name (Body) and URL (Mono,
/// selectable, truncating at its end, the whole URL as a hint), then
/// `actions` at the end, always shown. Not pressable itself; as tall as
/// [`repository_row`] so the two lists keep one rhythm.
pub fn remote_row(name: &str, url: &str, actions: Vec<nsh_base::ButtonElement>) -> View {
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .min_h(px(44.0))
        .label(format!("{name}, {url}"))
        .child(
            view()
                .size(px(size::SM))
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .rounded(radius::md())
                .bg(move || theme().secondary)
                .text_color(move || theme().muted_foreground)
                .accessibility_elements_hidden(true)
                .child(icon(Icon::Cloud, size::GLYPH_SM)),
        )
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap(px(2.0))
                .child(Type::Body.apply(text(name.to_owned())).truncate())
                .child(view().tooltip(hint(url.to_owned())).child(Type::Mono.apply(text(url.to_owned())).truncate().selectable(true))),
        )
        .child(view().flex_row().items_center().gap_1().flex_shrink_0().children(actions))
}

/// An open repository in Settings: its monogram, name (Body) and path
/// (Mono, `~` for home, truncating at its end), and `actions` at the end,
/// always shown. Not pressable itself.
pub fn repository_row(name: &str, path: &std::path::Path, actions: Vec<nsh_base::ButtonElement>) -> View {
    let full = path.display().to_string();
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .min_h(px(44.0))
        .label(format!("{name}, {full}"))
        .child(monogram(name, size::SM))
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap(px(2.0))
                .child(Type::Body.apply(text(name.to_owned())).truncate())
                .child(view().tooltip(hint(full)).child(Type::Mono.apply(text(tilde(path))).truncate().selectable(true))),
        )
        .child(view().flex_row().items_center().gap_1().flex_shrink_0().children(actions))
}

// --- Finding things (docs/design/finding-things.md, section 3) ----------

/// `text` in role `ty` with the bytes of `ranges` (sorted and disjoint)
/// lit: in `primary`'s ink with the same weight, so typing never reflows
/// it; under [`Type::Mono`] in `foreground` instead (a lit sha prefix in
/// the accent would look like a link). Screen readers hear the plain text.
pub fn matched_text(full: &str, ranges: &[std::ops::Range<usize>], ty: Type) -> Text {
    let lit_ink = move || if ty == Type::Mono { theme().foreground } else { theme().primary };
    let mut pieces: Vec<Text> = Vec::new();
    let mut at = 0;
    for r in ranges {
        let (start, end) = (r.start.max(at).min(full.len()), r.end.min(full.len()));
        if start >= end || !full.is_char_boundary(start) || !full.is_char_boundary(end) {
            continue;
        }
        if start > at {
            pieces.push(text(full[at..start].to_owned()));
        }
        pieces.push(text(full[start..end].to_owned()).text_color(lit_ink));
        at = end;
    }
    if at < full.len() || pieces.is_empty() {
        pieces.push(text(full[at..].to_owned()));
    }
    ty.apply(text(String::new())).label(full.to_owned()).children(pieces)
}

/// A glyph of a palette row: none (its slot kept), an icon, or a
/// repository's monogram.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum PaletteGlyph {
    #[default]
    None,
    Icon(Icon),
    Monogram(String),
}

/// What a palette row shows besides its label (the side table the
/// palette's rows read by id): the label's matched bytes, the detail
/// (Meta; Mono for a commit's sha, which leads it), the trailing text at
/// rest (a shortcut, a tab's key) and the verb ↩ performs, shown on the
/// highlighted row in its place.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct PaletteRow {
    pub glyph: PaletteGlyph,
    pub ranges: Vec<std::ops::Range<usize>>,
    pub detail: SharedString,
    /// The detail's first word is a sha (set in Mono).
    pub sha: Option<SharedString>,
    pub trailing: SharedString,
    pub verb: SharedString,
}

/// The palette's side table, compared by identity: one per query.
#[derive(Clone, Default)]
pub struct PaletteRows(pub std::rc::Rc<std::collections::HashMap<SharedString, PaletteRow>>);

impl PartialEq for PaletteRows {
    fn eq(&self, other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &other.0)
    }
}

/// One row of the palette: on the 16 pt spine (the item's 6 pt inset and
/// its 10 pt padding), a 16 pt glyph slot, 12, the label (Body, matches
/// lit), 8, the detail (Meta, truncating first), then the trailing Meta
/// (the verb while highlighted). The highlight is the `selection` fill,
/// washing in; a press deepens it to `secondary`; a disabled row is muted
/// at 0.6.
fn palette_row(entry: &nsh_base::CommandEntry, rows: Signal<PaletteRows>, lit: Signal<Option<SharedString>>) -> View {
    let id = entry.id.clone();
    let label = entry.label.clone();
    let disabled = entry.disabled;
    let row = {
        let id = id.clone();
        computed(move || rows.with(|r| r.0.get(&id).cloned().unwrap_or_default()))
    };
    let highlighted = {
        let id = id.clone();
        computed(move || lit.with(|l| l.as_ref() == Some(&id)))
    };
    let glyph = untracked(|| row.with(|r| r.glyph.clone()));
    let glyph_view = match glyph {
        PaletteGlyph::None => view().into_element(),
        PaletteGlyph::Icon(g) => icon(g, size::GLYPH_SM).text_color(move || theme().muted_foreground).into_element(),
        PaletteGlyph::Monogram(name) => monogram(&name, 16.0).into_element(),
    };
    let label_view = {
        let label = label.clone();
        dynamic(move || {
            let ranges = row.with(|r| r.ranges.clone());
            matched_text(&label, &ranges, Type::Body)
                .text_color(move || if disabled { theme().muted_foreground } else { theme().foreground })
                .number_of_lines(1)
                .min_w(px(0.0))
                .flex_shrink(1.0)
                .into_element()
        })
    };
    let detail = move || row.with(|r| r.detail.clone());
    let sha = move || row.with(|r| r.sha.clone().unwrap_or_default());
    let trailing =
        move || row.with(|r| if highlighted.get() && !r.verb.is_empty() && !disabled { r.verb.clone() } else { r.trailing.clone() });
    let reduced = reduce_motion();
    view()
        .flex_1()
        .flex_row()
        .items_center()
        .h(px(t::ROW_H))
        .px(px(10.0))
        .rounded(radius::sm())
        .transition_colors()
        .duration(if reduced { 0.0 } else { motion::INSTANT })
        .ease_out()
        .bg(move || if highlighted.get() && !disabled { t::selection() } else { t::selection().opacity(0.0) })
        .group_active(|s| s.bg(move || theme().secondary))
        .opacity(if disabled { 0.6 } else { 1.0 })
        .accessibility_elements_hidden(true)
        .child(view().size(px(16.0)).flex_shrink_0().items_center().justify_center().child(glyph_view))
        .child(view().w(px(12.0)).flex_shrink_0())
        .child(
            view().flex_row().items_baseline().flex_1().min_w(px(0.0)).child(label_view).child(
                view()
                    .flex_row()
                    .items_baseline()
                    .gap_1()
                    .ml_2()
                    .flex_shrink(1000.0)
                    .min_w(px(0.0))
                    .overflow_hidden()
                    .child(Type::Mono.apply(text(sha)).flex_shrink_0().style_when(move || sha().is_empty(), Styled::hidden))
                    .child(Type::Meta.apply(text(detail)).truncate().flex_shrink(1.0).min_w(px(0.0))),
            ),
        )
        .child(Type::Meta.apply(text(trailing)).tabular_nums().flex_shrink_0().ml_2())
}

/// The command palette's card (docs/design/finding-things.md, G6), on
/// `nsh_base::Command` with `filterable(false)`: the app answers the
/// query (`items`, in the order and groups it chose; `rows` says what each
/// row shows), `Command` gives the keys (↑ ↓ past disabled rows and round
/// the ends, ⇞ ⇟, ↩, Escape clearing then cancelling), the virtualized
/// rows and what screen readers hear. 560 wide (the window less 48 when
/// narrower), at most `max_h` tall, `popover` with the 1 pt `border` and
/// `radius-lg`; a 52 pt field band with the query in Title; rows inset 6
/// with `radius-sm`; Eyebrow group headings on the 16 pt spine. `empty`
/// (`Some` while nothing matched) is a 64 pt Body `muted_foreground`
/// line under the field, above the rows that still show (HISTORY's
/// `Search history for …`): it heads the first group.
#[allow(clippy::too_many_arguments)]
pub fn palette(
    query: Signal<String>,
    items: Memo<Vec<nsh_base::CommandItem>>,
    rows: Signal<PaletteRows>,
    width: impl Fn() -> f32 + 'static,
    max_h: impl Fn() -> f32 + 'static,
    empty: impl Fn() -> Option<SharedString> + Copy + 'static,
    on_choose: impl Fn(SharedString) + 'static,
    on_close: impl Fn() + 'static,
) -> View {
    let lit = signal(None::<SharedString>);
    let command = nsh_base::command()
        .items(move || items.get())
        .filterable(false)
        .separator(false)
        .auto_focus(true)
        .query(move || Some(SharedString::from(query.get())))
        .on_query_change(move |q: &SharedString| query.set(q.to_string()))
        .on_highlight_change(move |id: &Option<SharedString>| lit.set(id.clone()))
        .on_select(move |id: &SharedString| on_choose(id.clone()))
        .on_cancel(on_close)
        .placeholder("Search commands, branches, commits…")
        .accessibility_label("Results")
        .search_accessibility_label("Search commands, repositories, branches and commits")
        .search_bar_style(|s| s.flex_row().items_center().h(px(t::PALETTE_FIELD_H)).flex_shrink_0().px(px(16.0)).gap(px(12.0)))
        .search_prefix(icon(Icon::Search, 16.0).text_color(move || theme().muted_foreground))
        .search_style(|s| {
            Type::Title
                .apply(s)
                .flex_1()
                .min_w(px(0.0))
                .h(px(t::PALETTE_FIELD_H))
                .text_color(move || theme().foreground)
                .bg(move || theme().popover.opacity(0.0))
                .border(px(0.0))
        })
        .list_style(|s| s.pb(px(6.0)))
        .item_style(|s| s.mx(px(6.0)).flex_row().group())
        .render_group(move |g: &nsh_base::CommandGroup| {
            let heading = g.heading.clone();
            let first = {
                let heading = heading.clone();
                move || items.with(|i| i.first().and_then(|i| i.group.clone())).as_ref() == Some(&heading)
            };
            view()
                .child(no_matches(move || empty().unwrap_or_default()).style_when(move || !(first() && empty().is_some()), Styled::hidden))
                .child(
                    view()
                        .h(px(size::LIST_ROW))
                        .pt(px(4.0))
                        .px(px(16.0))
                        .justify_center()
                        .child(Type::Eyebrow.apply(text(heading.clone())).label(sentence(&heading))),
                )
        })
        .render_item(move |e: &nsh_base::CommandEntry| palette_row(e, rows, lit))
        .empty(no_matches(move || empty().unwrap_or_default()))
        .flex_shrink(1.0)
        .min_h(px(0.0));
    view()
        .w(move || px(width()))
        .max_h(move || px(max_h()))
        .rounded(radius::lg())
        .border_1()
        .border_color(move || theme().border)
        .bg(move || theme().popover)
        .overflow_hidden()
        .role(AccessibilityRole::Dialog)
        .label("Command palette")
        // A press on the card is not a press on the scrim.
        .on_press(|| {})
        .child(command)
}

/// The Open repository step's card (docs/design/rail.md): the palette's
/// card, smaller, beside the rail's Open repository row. A filter band
/// (`RECENTS_FIELD_H`, Body, the search glyph leading), then the rows as
/// the palette draws them (`rows` says what each shows), under an
/// Eyebrow for each group; ↑ / ↓ move the highlight, ↩ chooses, Escape
/// clears the filter, then closes.
pub fn recents_card(
    query: Signal<String>,
    items: Memo<Vec<nsh_base::CommandItem>>,
    rows: Signal<PaletteRows>,
    empty: impl Fn() -> Option<SharedString> + Copy + 'static,
    on_choose: impl Fn(SharedString) + 'static,
    on_close: impl Fn() + 'static,
) -> View {
    let lit = signal(None::<SharedString>);
    let command = nsh_base::command()
        .items(move || items.get())
        .filterable(false)
        .separator(false)
        .auto_focus(true)
        .query(move || Some(SharedString::from(query.get())))
        .on_query_change(move |q: &SharedString| query.set(q.to_string()))
        .on_highlight_change(move |id: &Option<SharedString>| lit.set(id.clone()))
        .on_select(move |id: &SharedString| on_choose(id.clone()))
        .on_cancel(on_close)
        .placeholder("Filter repositories")
        .accessibility_label("Recent repositories")
        .search_accessibility_label("Filter recent repositories")
        .search_bar_style(|s| s.flex_row().items_center().h(px(t::RECENTS_FIELD_H)).flex_shrink_0().px(px(16.0)).gap(px(10.0)))
        .search_prefix(icon(Icon::Search, size::GLYPH_SM).text_color(move || theme().muted_foreground))
        .search_style(|s| {
            Type::Body
                .apply(s)
                .flex_1()
                .min_w(px(0.0))
                .h(px(t::RECENTS_FIELD_H))
                .text_color(move || theme().foreground)
                .bg(move || theme().popover.opacity(0.0))
                .border(px(0.0))
        })
        .list_style(|s| s.pb(px(6.0)))
        .item_style(|s| s.mx(px(6.0)).flex_row().group())
        .render_group(move |g: &nsh_base::CommandGroup| {
            let heading = g.heading.clone();
            view()
                .h(px(size::LIST_ROW))
                .pt(px(4.0))
                .px(px(16.0))
                .justify_center()
                .child(Type::Eyebrow.apply(text(heading.clone())).label(sentence(&heading)))
        })
        // Each row the card's width (its hairline and the rows' 6 pt insets
        // aside): in the overlay the list is laid out to its content
        // otherwise, and a long path would not truncate.
        .render_item(move |e: &nsh_base::CommandEntry| view().w(px(t::RECENTS_W - 14.0)).flex_row().child(palette_row(e, rows, lit)))
        .empty(no_matches(move || empty().unwrap_or_default()))
        .flex_shrink(1.0)
        .min_h(px(0.0));
    view()
        .w(px(t::RECENTS_W))
        .max_h(px(t::RECENTS_MAX_H))
        .rounded(radius::lg())
        .border_1()
        .border_color(move || theme().border)
        .bg(move || theme().popover)
        .overflow_hidden()
        .role(AccessibilityRole::Dialog)
        .label("Open a recent repository")
        .on_press(|| {})
        .child(command)
}

/// The palette's line for a query nothing matched: 64 pt, Body in
/// `muted_foreground`, on the 16 pt spine.
fn no_matches(message: impl Fn() -> SharedString + 'static) -> View {
    view().h(px(64.0)).justify_center().px(px(16.0)).child(Type::Body.apply(text(message)).text_color(move || theme().muted_foreground))
}

/// The search band's field (`flat_input`'s look, MD 28): a leading 14 pt
/// search glyph (muted, `foreground` while focused), and a clear button
/// at its end while it holds text. `value` and `on_change` make it
/// controlled; `field` is put on its input.
pub fn search_field(
    placeholder: impl Fn() -> SharedString + 'static,
    name: impl Fn() -> SharedString + 'static,
    value: impl Fn() -> String + Copy + 'static,
    on_change: impl Fn(String) + Copy + 'static,
    field: ElementRef,
) -> View {
    let focused = signal(false);
    let input = tracks_editing(input())
        .element_ref(&field)
        .value(value)
        .on_change(move |t: &str| on_change(t.to_owned()))
        .placeholder(move || placeholder().to_string())
        .optional_label(move || Some(name()))
        .placeholder_color(|| color(theme().muted_foreground))
        .caret_color(|| color(theme().primary))
        .submit_behavior(SubmitBehavior::Submit)
        .on_focus(move || focused.set(true))
        .on_blur(move || focused.set(false))
        .h(px(size::MD))
        .flex_1()
        .min_w(px(0.0))
        .pl(px(28.0))
        .pr(px(24.0))
        .text_sm()
        .rounded(radius::md())
        .bg(move || theme().secondary)
        .border_1()
        .border_color(move || theme().secondary)
        .transition_colors()
        .duration(if reduce_motion() { 0.0 } else { motion::INSTANT })
        .focus(|s| s.border_color(move || theme().ring).bg(move || theme().background));
    let clear = icon_frame("Clear search".into(), IconSize::Sm)
        .size(px(20.0))
        .on_press(move || on_change(String::new()))
        .child(icon(Icon::Close, 12.0));
    view()
        .relative()
        .flex_row()
        .items_center()
        .flex_1()
        .min_w(px(120.0))
        .child(input)
        .child(
            icon(Icon::Search, size::GLYPH_SM)
                .absolute()
                .left(px(8.0))
                .text_color(move || if focused.get() { theme().foreground } else { theme().muted_foreground })
                .accessibility_elements_hidden(true),
        )
        .child(view().absolute().right(px(2.0)).style_when(move || value().is_empty(), Styled::hidden).child(clear))
}

/// A filter chip (SM 24): its value and a 12 pt chevron; it opens a menu
/// (`on_press`). At rest (a default value) no fill and muted text; set (a
/// value that narrows the list) the `secondary` fill and `foreground`
/// text; hover washes it (`input` once set), a press scales it to
/// `PRESS` on the soft settle, and the pressed fill holds while its menu
/// is `open`. Screen readers hear `name` (`Branches: All branches`), a
/// button, expanded while the menu is up.
pub fn filter_chip(
    label: impl Fn() -> SharedString + 'static,
    name: impl Fn() -> SharedString + 'static,
    set: impl Fn() -> bool + Copy + 'static,
    open: Signal<bool>,
    disabled: impl Fn() -> bool + Copy + 'static,
    on_press: impl Fn() + 'static,
) -> View {
    let reduced = reduce_motion();
    view()
        .role(AccessibilityRole::Button)
        .label(name)
        .accessibility_state(move || AccessibilityState {
            expanded: Some(open.get()),
            disabled: disabled(),
            ..AccessibilityState::default()
        })
        .disabled(disabled)
        .on_press(move || {
            if !disabled() {
                on_press();
            }
        })
        .flex_row()
        .items_center()
        .gap_1()
        .h(px(size::SM))
        .px(px(8.0))
        .flex_shrink_0()
        .rounded(radius::md())
        .transition_colors()
        .duration(if reduced { 0.0 } else { motion::INSTANT })
        .style_with(move |s| {
            if open.get() {
                s.bg(move || theme().input).text_color(move || theme().foreground)
            } else if set() {
                s.bg(move || theme().secondary).text_color(move || theme().foreground)
            } else {
                s.text_color(move || theme().muted_foreground)
            }
        })
        .hover(move |s| {
            s.bg(move || if set() || open.get() { theme().input } else { theme().secondary }).text_color(move || theme().foreground)
        })
        .active(move |s| {
            let s = s.bg(move || theme().input);
            if reduced { s } else { s.scale(motion::PRESS) }
        })
        .focus_visible(focus_ring)
        .disabled_style(|s| s.opacity(0.35))
        .child(text(label).text_sm().font_weight(FontWeight::NORMAL).number_of_lines(1))
        .child(icon(Icon::ChevronDown, 12.0))
}

/// The toolbar's MD icon button with a selected look: the `secondary`
/// fill and `foreground` glyph while `selected` (exposed to screen
/// readers); its rest, hover, press, focus and disabled are
/// [`icon_button`]'s.
pub fn tool_toggle(
    glyph: Icon,
    label: &'static str,
    selected: impl Fn() -> bool + Copy + 'static,
    on_press: impl Fn() + 'static,
) -> nsh_base::ButtonElement {
    icon_frame(label.into(), IconSize::Md)
        .on_press(on_press)
        .selected(selected)
        .style_with(move |s| if selected() { s.bg(move || theme().secondary).text_color(move || theme().foreground) } else { s })
        .child(icon(glyph, IconSize::Md.glyph()))
}

/// A row of FILE HISTORY (44 pt, two lines): a 20 pt tinted avatar on the
/// 12 pt spine, the summary (Body) over `meta` (Meta; the sha in Mono
/// leads it). Hover `muted`, pressed `secondary`, selected the
/// `selection` fill washing in, with its inset ring while the list has the
/// keyboard. Made for a recycled cell: everything is bound. While `wip`
/// it is the work in progress: a 12 pt pencil in `modified` where the
/// avatar was and no sha, as the history's work in progress row.
#[allow(clippy::too_many_arguments)]
pub fn commit_line(
    wip: impl Fn() -> bool + Copy + 'static,
    summary: impl Fn() -> SharedString + 'static,
    sha: impl Fn() -> SharedString + 'static,
    meta: impl Fn() -> SharedString + 'static,
    initials: impl Fn() -> SharedString + 'static,
    hue: impl Fn() -> usize + 'static,
    label: impl Fn() -> SharedString + 'static,
    selected: impl Fn() -> bool + Copy + 'static,
    focused: impl Fn() -> bool + Copy + 'static,
    on_press: impl Fn() + 'static,
) -> View {
    view()
        .h(px(44.0))
        .flex_row()
        .items_center()
        .gap_2()
        .pl_3()
        .pr_3()
        .relative()
        .role(AccessibilityRole::Button)
        .label(label)
        .accessibility_state(move || AccessibilityState { selected: selected(), ..AccessibilityState::default() })
        .focusable(false)
        .on_press(on_press)
        .transition_colors()
        .duration(if reduce_motion() { 0.0 } else { motion::INSTANT })
        .hover(|s| s.bg(move || theme().muted))
        .active(|s| s.bg(move || theme().secondary))
        .child(selection_fill(selected, focused))
        .child(avatar_bound(initials, hue, 20.0, Tone::Tint).style_when(wip, Styled::hidden))
        .child(
            view()
                .size(px(20.0))
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .style_when(move || !wip(), Styled::hidden)
                .child(icon(Icon::Pencil, 12.0).text_color(t::modified)),
        )
        .child(
            view().flex_1().min_w(px(0.0)).gap(px(2.0)).child(Type::Body.apply(text(summary)).truncate()).child(
                view()
                    .flex_row()
                    .items_baseline()
                    .gap_1()
                    .min_w(px(0.0))
                    .child(Type::Mono.apply(text(sha)).flex_shrink_0().style_when(wip, Styled::hidden))
                    .child(Type::Meta.apply(text(meta)).truncate().min_w(px(0.0))),
            ),
        )
}

/// A [`commit_line`] whose commit is not here (a pull request's commit
/// missing from the history read): dimmed while `away`, with `why` as its
/// tooltip, saying what a press does instead.
pub fn away_line(line: View, away: impl Fn() -> bool + Copy + 'static, why: &'static str) -> View {
    line.opacity(move || if away() { AWAY } else { 1.0 }).tooltip(hint_if(move || SharedString::from(why), away))
}

/// How faint an [`away_line`] is: clearly quieter than its neighbours, its
/// words still read.
const AWAY: f32 = 0.55;

/// The blame gutter's columns (docs/design/finding-things.md, section 2):
/// sha, author, age, and the line number after the gutter.
pub mod blame_gutter {
    pub const SHA_W: f32 = 56.0;
    pub const AUTHOR_W: f32 = 96.0;
    pub const AGE_W: f32 = 36.0;
    pub const LINE_W: f32 = 40.0;
    /// The gutter: 12 + sha + 8 + author + 8 + age + 12, then the 12 to the
    /// line numbers.
    pub const WIDTH: f32 = 240.0;
}

/// What one line of a blame shows, bound to the line a recycled cell shows
/// now.
pub struct BlameLineParts<S, A, G, N, C, F, L, R, H, P, K, U>
where
    S: Fn() -> SharedString + 'static,
    A: Fn() -> SharedString + 'static,
    G: Fn() -> SharedString + 'static,
    N: Fn() -> SharedString + 'static,
    C: Fn() -> SharedString + 'static,
    F: Fn() -> bool + Copy + 'static,
    L: Fn() -> bool + Copy + 'static,
    R: Fn() -> bool + Copy + 'static,
    H: Fn() -> bool + Copy + 'static,
    P: Fn() -> bool + Copy + 'static,
    K: Fn() -> bool + Copy + 'static,
    U: Fn() -> SharedString + 'static,
{
    /// The run's commit: its short sha, author and age (shown on its first
    /// line only).
    pub sha: S,
    pub author: A,
    pub age: G,
    pub number: N,
    pub code: C,
    /// This line starts its run.
    pub first: F,
    /// This line ends its run.
    pub last: L,
    /// Its run's commit is the one selected in FILE HISTORY.
    pub selected: R,
    /// The pointer is over its run.
    pub hovered: H,
    /// Its run's button is pressed.
    pub pressed: P,
    /// Its run has the keyboard (the blame list's focused run).
    pub focused: K,
    /// The run button's name for screen readers.
    pub run_label: U,
}

/// One 20 pt line of a blame: the 240 pt gutter (pinned while the code
/// scrolls sideways: it follows `scroll_x`), the line number (Mono,
/// muted) and the code (Mono, `foreground`, never wrapping). A run's
/// first line names its commit and is the run's button for screen
/// readers; a press on any line of the run presses it, so every line of
/// the run washes `muted` while the pointer is over the run, `secondary`
/// while pressed, `selection` while its commit is the selected one. The
/// run with the keyboard is ringed (`focus_ring_inset`'s ring) from its
/// first line to its last.
#[allow(clippy::type_complexity)]
pub fn blame_line<S, A, G, N, C, F, L, R, H, P, K, U>(
    parts: BlameLineParts<S, A, G, N, C, F, L, R, H, P, K, U>,
    scroll_x: &AnimatedValue,
    on_hover: impl Fn(bool) + Copy + 'static,
    on_press_down: impl Fn(bool) + Copy + 'static,
    on_press: impl Fn() + 'static,
) -> View
where
    S: Fn() -> SharedString + 'static,
    A: Fn() -> SharedString + 'static,
    G: Fn() -> SharedString + 'static,
    N: Fn() -> SharedString + 'static,
    C: Fn() -> SharedString + 'static,
    F: Fn() -> bool + Copy + 'static,
    L: Fn() -> bool + Copy + 'static,
    R: Fn() -> bool + Copy + 'static,
    H: Fn() -> bool + Copy + 'static,
    P: Fn() -> bool + Copy + 'static,
    K: Fn() -> bool + Copy + 'static,
    U: Fn() -> SharedString + 'static,
{
    use blame_gutter::{AGE_W, AUTHOR_W, LINE_W, SHA_W, WIDTH};
    let BlameLineParts { sha, author, age, number, code, first, last, selected, hovered, pressed, focused, run_label } = parts;
    // The focused run's ring: its sides on every line, its top on the
    // first and its bottom on the last, so the lines draw one ring.
    let edge = move |on: bool| px(if focused() && on { 2.0 } else { 0.0 });
    let ring = view()
        .absolute()
        .top(px(0.0))
        .bottom(px(0.0))
        .left(px(0.0))
        .right(px(0.0))
        .accessibility_elements_hidden(true)
        .border_color(move || theme().ring)
        .border_l(move || edge(true))
        .border_r(move || edge(true))
        .border_t(move || edge(first()))
        .border_b(move || edge(last()))
        .style_when(move || !focused(), Styled::hidden);
    let reduced = reduce_motion();
    let fill = move || {
        if selected() {
            t::selection()
        } else if pressed() {
            theme().secondary
        } else if hovered() {
            theme().muted
        } else {
            theme().background
        }
    };
    let gutter = view()
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .w(px(WIDTH))
        .h(px(size::DIFF_LINE))
        .flex_row()
        .items_center()
        .pl_3()
        .bind_translate_x(scroll_x)
        .transition_colors()
        .duration(if reduced { 0.0 } else { motion::INSTANT })
        .bg(fill)
        .role(AccessibilityRole::Button)
        .label(run_label)
        .accessibility_elements_hidden(move || !first())
        .focusable(false)
        .on_mouse_enter(move |_: &MouseEvent| on_hover(true))
        .on_mouse_leave(move |_: &MouseEvent| on_hover(false))
        .on_press_down(move |_: &PressEvent| on_press_down(true))
        .on_press_up(move |_: &PressEvent| on_press_down(false))
        .on_press(on_press)
        .child(Type::Mono.apply(text(sha)).w(px(SHA_W)).flex_shrink_0().style_when(move || !first(), Styled::invisible))
        .child(
            Type::Meta
                .apply(text(author))
                .truncate()
                .w(px(AUTHOR_W))
                .ml_2()
                .flex_shrink_0()
                .style_when(move || !first(), Styled::invisible),
        )
        .child(
            Type::Meta
                .apply(text(age))
                .tabular_nums()
                .text_right()
                .w(px(AGE_W))
                .ml_2()
                .flex_shrink_0()
                .style_when(move || !first(), Styled::invisible),
        )
        .child(ring);
    view()
        .h(px(size::DIFF_LINE))
        .flex_row()
        .items_center()
        .relative()
        .child(view().w(px(WIDTH)).flex_shrink_0())
        .child(Type::Mono.apply(text(number)).text_right().w(px(LINE_W)).flex_shrink_0().accessibility_elements_hidden(true))
        .child(Type::Mono.apply(text(code)).text_color(move || theme().foreground).number_of_lines(1).ml_3().flex_shrink_0())
        .child(gutter)
}

/// What a [`pane_divider`] reads and tells its pane.
#[derive(Clone)]
pub struct Divider {
    /// The pane's width now and its range (`now`, `min`, `max`), in
    /// points: the value screen readers hear.
    pub value: std::rc::Rc<dyn Fn() -> (f32, f32, f32)>,
    /// How far ← / → (and a screen reader's increment) move it; with ⌥,
    /// the large step.
    pub step: f32,
    pub large_step: f32,
    /// A drag began.
    pub grab: std::rc::Rc<dyn Fn()>,
    /// The pointer is `dx` points right of where the drag began.
    pub drag: std::rc::Rc<dyn Fn(f32)>,
    /// The drag ended.
    pub drop: std::rc::Rc<dyn Fn()>,
    /// A double-click: back to the default width.
    pub reset: std::rc::Rc<dyn Fn()>,
    /// The keyboard or a screen reader widens the pane by this much
    /// (narrows it, below zero).
    pub nudge: std::rc::Rc<dyn Fn(f32)>,
}

/// The resize handle on a pane's leading edge, laid over the pane's 1 pt
/// border (the pane is `relative`): a 6 pt strip with the column-resize
/// cursor whose 2 pt line (`divider-line`) takes the accent while hovered,
/// dragged or focused (washing in over `INSTANT`; the line is its focus
/// indicator, as a ring round a 6 pt strip would not read), dragged by
/// the pointer, reset by a double-click. One Tab stop: screen readers
/// hear `label`, an adjustable whose value is the width in points; ←
/// widens the pane (the edge moves left) and → narrows it, by `step`, or
/// `large_step` with ⌥.
pub fn pane_divider(label: &'static str, divider: Divider) -> View {
    const HIT: f32 = 6.0;
    const LINE: f32 = 2.0;
    let reduced = reduce_motion();
    let hovered = signal(false);
    let dragging = signal(false);
    let focused = signal(false);
    let hot = move || hovered.get() || dragging.get() || focused.get();
    {
        let nudge = divider.nudge.clone();
        let (step, large) = (divider.step, divider.large_step);
        effect(move || {
            if !focused.get() {
                return;
            }
            for (key, by) in [("left", step), ("right", -step), ("alt+left", large), ("alt+right", -large)] {
                let nudge = nudge.clone();
                on_key_with(key, KeyOptions { for_focus: true, ..KeyOptions::default() }, move |_| nudge(by));
            }
        });
    }
    let action = |name: &str| nsh_core::AccessibilityActionDef { name: name.into(), label: None };
    let Divider { value, step, grab, drag, drop, reset, nudge, .. } = divider;
    let ended = std::rc::Rc::new(move || {
        if dragging.get_untracked() {
            dragging.set(false);
            drop();
        }
    });
    let released = ended.clone();
    view()
        .absolute()
        .top(px(0.0))
        .bottom(px(0.0))
        .left(px(0.0))
        .w(px(HIT))
        .cursor(Cursor::ColResize)
        .role(AccessibilityRole::Adjustable)
        .label(label)
        .accessibility_value(move || {
            let (now, min, max) = value();
            Some(nsh_core::AccessibilityValue {
                min: Some(min),
                max: Some(max),
                now: Some(now),
                text: Some(format!("{} points", now.round()).into()),
            })
        })
        .accessibility_actions(vec![action("increment"), action("decrement")])
        .on_accessibility_action(move |name: &str| match name {
            "increment" => nudge(step),
            "decrement" => nudge(-step),
            _ => {}
        })
        .focusable(true)
        .on_focus(move || focused.set(true))
        .on_blur(move || focused.set(false))
        .on_mouse_enter(move |_: &MouseEvent| hovered.set(true))
        .on_mouse_leave(move |_: &MouseEvent| hovered.set(false))
        .on_press(move |e: &PressEvent| {
            if e.clicks == 2 {
                reset();
            }
        })
        .claim_touches(TouchClaim::on_start())
        .keep_touches(true)
        .on_responder_grant(move |_: &ResponderEvent| {
            dragging.set(true);
            grab();
        })
        .on_responder_move(move |e: &ResponderEvent| drag(e.gesture.delta.x.0))
        .on_responder_release(move |_: &ResponderEvent| released())
        .on_responder_terminate(move |_: &ResponderEvent| ended())
        .child(
            view()
                .absolute()
                .top(px(0.0))
                .bottom(px(0.0))
                .left(px(0.0))
                .w(px(LINE))
                .test_id("divider-line")
                .accessibility_elements_hidden(true)
                .transition_colors()
                .duration(if reduced { 0.0 } else { motion::INSTANT })
                .bg(move || if hot() { theme().primary } else { theme().primary.opacity(0.0) }),
        )
}

#[cfg(test)]
mod tests {
    use super::{FAN_PAD, FAN_RING_CLEAR, fan_clear, fan_plates, fan_slots, fan_y};
    use crate::ui::theme::size;

    #[test]
    fn the_plates_keep_clear_of_the_rows_focus_ring() {
        // The history's row; its focus ring is 2 pt inside its edges.
        let (row_h, ring) = (32.0, 2.0);
        let clear = fan_clear(row_h);
        assert!(clear > 0.0, "a 2 pt gap would put the next card across the row's edge");
        for (lo, hi) in [(0, 0), (0, 3), (-3, 0), (-2, 3)] {
            // The column's top, from the row's: the top card on the row's
            // middle, FAN_PAD above it, and the cards above it higher.
            let origin = row_h / 2.0 - size::CHIP / 2.0 - FAN_PAD + fan_y(lo, clear);
            let plates = fan_plates(lo, hi, clear);
            assert_eq!(plates.len(), 1 + usize::from(lo < 0) + usize::from(hi > 0), "{lo}..={hi}");
            for (top, h) in plates {
                let (a, b) = (origin + top, origin + top + h);
                let above = b <= -FAN_RING_CLEAR;
                let on = a >= ring + FAN_RING_CLEAR - 0.01 && b <= row_h - ring - FAN_RING_CLEAR + 0.01;
                let below = a >= row_h + FAN_RING_CLEAR;
                assert!(above || on || below, "{lo}..={hi}: a plate at {a}..{b} crosses the row's ring");
            }
        }
    }

    #[test]
    fn with_room_on_both_sides_the_cards_alternate_below_and_above() {
        assert_eq!(fan_slots(1, 5, 5), [1]);
        assert_eq!(fan_slots(2, 5, 5), [1, -1]);
        assert_eq!(fan_slots(5, 2, 3), [1, -1, 2, -2, 3]);
    }

    #[test]
    fn near_the_top_they_all_go_below() {
        assert_eq!(fan_slots(2, 0, 9), [1, 2]);
        assert_eq!(fan_slots(5, 1, 9), [1, 2, 3, 4, 5]);
    }

    #[test]
    fn near_the_bottom_they_all_go_above() {
        assert_eq!(fan_slots(2, 9, 0), [-1, -2]);
        assert_eq!(fan_slots(4, 9, 1), [-1, -2, -3, -4]);
    }

    #[test]
    fn in_a_short_list_they_fill_below_then_above() {
        assert_eq!(fan_slots(5, 2, 2), [1, 2, -1, -2, -3]);
        assert_eq!(fan_slots(0, 0, 0), Vec::<i32>::new());
    }
}
