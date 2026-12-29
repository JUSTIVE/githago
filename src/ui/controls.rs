//! The app's styled controls, flat and quiet: fills instead of borders,
//! no shadows, one accent. Features compose these; they never style
//! `nsh_base` controls themselves.

use std::rc::Rc;
use std::time::Duration;

use nsh_base::{button as base_button, checkbox as base_checkbox, input, theme, tooltip};
use nsh_core::{LayoutAnimation, LayoutCurve, LayoutTransition, element::StyleRefinement, prelude::*};

use super::icons::{Icon, icon, icon_bound};
use super::theme::{self as t, motion, radius, size, typography::Type};
use super::theme::{zpx, zpx_text};

pub fn focus_ring(s: StyleRefinement) -> StyleRefinement {
    s.outline(px(t::zf(2.0))).outline_color(move || theme().ring)
}

/// A full-width row's focus ring: inset, so the list's clip keeps it.
pub fn focus_ring_inset(s: StyleRefinement) -> StyleRefinement {
    s.outline(px(t::zf(2.0))).outline_offset(px(-t::zf(2.0))).outline_color(move || theme().ring)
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

/// Whether a history row is a match of the open search, and whether it is
/// the match the search points at (docs/design/search-highlight.md §3).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Found {
    #[default]
    No,
    Match,
    Current,
}

/// A search match's fill: like [`selection_fill`], a layer behind the
/// row's content, from wherever the caller places its left edge. `Match`
/// is `find_match`, `Current` is `find_current`, `No` is clear. Placed
/// after the row's `selection_fill`, so it covers the row's hover and
/// press fills and the selection's wash: a `Current` row is the selected
/// row, and its fill stands in for the selection's.
///
/// `animate` says whether this change is the same row's state changing
/// (a match landing, the current match moving, the band closing): then it
/// washes over `INSTANT` (`FAST` into or out of `Current`). A list cell
/// that comes to show another row passes `false`, and its fill is set at
/// once, so scrolling never shows a wash. At once under reduced motion.
/// Never a frame, ring, shadow or badge.
pub fn find_fill(found: impl Fn() -> Found + Copy + 'static, animate: impl Fn() -> bool + Copy + 'static) -> View {
    let ms = move || {
        if reduce_motion() || !animate() {
            0.0
        } else if found() == Found::Current {
            motion::FAST
        } else {
            motion::INSTANT
        }
    };
    view()
        .absolute()
        .top(px(0.0))
        .bottom(px(0.0))
        .left(px(0.0))
        .right(px(0.0))
        .accessibility_elements_hidden(true)
        .transition_colors()
        .duration(ms)
        .ease_out()
        .bg(move || match found() {
            Found::No => t::find_match().opacity(0.0),
            Found::Match => t::find_match(),
            Found::Current => t::find_current(),
        })
}

/// Runs the layout changes of the commit this call goes out with as a
/// glide of `ms` (sections folding, the error bar coming and going);
/// nothing under reduced motion.
pub fn glide(ms: f32) {
    if !reduce_motion() {
        animate_layout(LayoutAnimation::all(LayoutTransition::new(LayoutCurve::EaseInEaseOut, ms)));
    }
}

/// [`glide`] for a commit that moves a shared element
/// (docs/design/shared-element-transitions.md): the layout changes of the
/// commit this call goes out with glide over `ms`, and nothing else. A
/// view made or removed in it appears and goes at once, so neither a create
/// fade over the new header nor a delete fade left in the old one touches
/// the element flying between them. Nothing under reduced motion.
pub fn glide_frames(ms: f32) {
    if !reduce_motion() {
        animate_layout(LayoutAnimation {
            update: Some(LayoutTransition::new(LayoutCurve::EaseInEaseOut, ms)),
            ..LayoutAnimation::default()
        });
    }
}

/// The views the commit this call goes out with removes fade out over
/// `ms` (a tip going away); the rest of it changes at once. Nothing
/// under reduced motion: they go at once.
pub fn fade_out(ms: f32) {
    if !reduce_motion() {
        animate_layout(LayoutAnimation { delete: Some(LayoutTransition::new(LayoutCurve::Linear, ms)), ..LayoutAnimation::default() });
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
        .px(zpx(8.0))
        .py(zpx(4.0))
        .rounded(radius::sm)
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
        .px(zpx(8.0))
        .py(zpx(4.0))
        .rounded(radius::sm)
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
    icon_frame_on(label, sz, false)
}

/// [`icon_frame`], on the window's frame (`on_rail`: the rail and the
/// title bar, in the `rail` fill) its glyph at rest in `rail-muted` and its
/// hover and press in `rail-hover`, as the rail's own rows.
fn icon_frame_on(label: SharedString, sz: IconSize, on_rail: bool) -> nsh_base::ButtonElement {
    let dock = sz == IconSize::Dock;
    let wash = move || {
        if dock {
            t::dock_hover()
        } else if on_rail {
            t::rail_hover()
        } else {
            theme().secondary
        }
    };
    let rest_fg = move || {
        if dock {
            t::dock_muted()
        } else if on_rail {
            t::rail_muted()
        } else {
            theme().muted_foreground
        }
    };
    let hover_fg = move || if dock { t::dock_fg() } else { theme().foreground };
    base_button()
        .accessibility_label(label)
        .items_center()
        .justify_center()
        .size(zpx(sz.box_size()))
        .flex_shrink_0()
        .rounded(move || if dock { px(t::zf(t::dock::BUTTON / 2.0)) } else { radius::md() })
        .text_color(rest_fg)
        .map(|b| if dock { b.transition().duration(motion::INSTANT).ease_out() } else { b.transition_colors().duration(motion::INSTANT) })
        .hover(move |s| s.bg(wash).text_color(hover_fg))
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
        .cursor_pointer()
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
    icon_frame(label.into(), sz).cursor_pointer().on_press(on_press).child(icon(glyph, sz.glyph()))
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
        .gap(zpx(t::dock::GROUP_GAP))
        .h(zpx(t::dock::H))
        .px(zpx(t::dock::PAD))
        .rounded(zpx(t::dock::H / 2.0))
        .bg(t::dock_bg)
        .border_1()
        .border_color(t::dock_border)
        .role(AccessibilityRole::Toolbar)
        .label(label)
        .children(groups)
}

/// One group of a [`dock_bar`]: its items in a row, `dock::GAP` apart.
pub fn dock_group(items: impl IntoIterator<Item = View>) -> View {
    view().flex_row().items_center().gap(zpx(t::dock::GAP)).children(items)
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
        .cursor_pointer()
        .on_press(on_press)
        .disabled(move || disabled() || running())
        .flex_row()
        .items_center()
        .justify_center()
        .gap(zpx(t::dock::COUNT_GAP))
        .h(zpx(t::dock::BUTTON))
        .min_w(zpx(t::dock::ACTION_MIN_W))
        .px(zpx(t::dock::ACTION_PX))
        .flex_shrink_0()
        .rounded(zpx(t::dock::BUTTON / 2.0))
        .text_color(t::dock_fg)
        .bg(fill)
        .transition()
        .duration(motion::INSTANT)
        .ease_out()
        .hover(|s| s.bg(t::dock_hover))
        .active(|s| s.bg(t::dock_hover).scale(press(motion::PRESS)))
        .focus_visible(focus_ring)
        .disabled_style(move |s| s.bg(fill).opacity(move || if running() { 1.0_f32 } else { 0.4 }))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(zpx(t::dock::GLYPH_GAP))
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
        .h(zpx(t::dock::COUNT_H))
        .min_w(zpx(t::dock::COUNT_H))
        .px(zpx(t::dock::COUNT_PX))
        .flex_shrink_0()
        .rounded(zpx(t::dock::COUNT_H / 2.0))
        .bg(move || theme().primary)
        .child(
            view().bind_motion(&number).child(
                text(move || {
                    SharedString::from(match count().unwrap_or(0) {
                        n if n > 999 => "999+".to_owned(),
                        n => n.to_string(),
                    })
                })
                .text_size(zpx_text(12.0))
                .line_height(zpx_text(16.0))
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

/// [`with_hint`] whose words follow `tip` (a shortcut the user can change).
pub fn with_hint_bound(control: impl IntoElement, tip: impl Fn() -> SharedString + 'static) -> View {
    view().tooltip(hint_bound(tip)).child(control)
}

/// A dock action whose label follows `label` (what it would do now),
/// read by screen readers and shown as its tooltip with `shortcut`;
/// disabled while `disabled` holds.
/// Its tooltip also says why it is disabled now (`Undo commit “Fix it”
/// (⌘Z) · finish or abort the merge first`) while `why` gives a reason.
pub fn tool_button_why(
    glyph: Icon,
    label: impl Fn() -> SharedString + Copy + 'static,
    shortcut: impl Fn() -> Option<String> + 'static,
    why: impl Fn() -> Option<String> + 'static,
    disabled: impl Fn() -> bool + 'static,
    on_press: impl Fn() + 'static,
) -> View {
    let button = icon_button_sized(glyph, label(), IconSize::Dock, on_press).accessibility_label(move || Some(label())).disabled(disabled);
    view()
        .tooltip(hint_bound(move || {
            let words = match shortcut() {
                Some(key) => format!("{} ({key})", label()),
                None => label().to_string(),
            };
            SharedString::from(match why() {
                Some(why) => format!("{words} · {why}"),
                None => words,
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
        .cursor_pointer()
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
        .cursor_pointer()
        .on_press(on_press)
        .flex_row()
        .items_center()
        .justify_center()
        .gap(zpx(6.0))
        .h(zpx(sz.height()))
        .flex_shrink_0()
        .px(zpx(match sz {
            Size::Xs => 6.0,
            Size::Sm => 8.0,
            Size::Md | Size::Lg => 12.0,
        }))
        .rounded(move || if xs { radius::sm() } else { radius::md() })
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
                .map(|t| {
                    if xs {
                        t.text_size(zpx_text(12.0)).line_height(zpx_text(16.0))
                    } else {
                        t.text_size(zpx_text(14.0)).line_height(zpx_text(20.0))
                    }
                })
                .font_weight(if primary { FontWeight::MEDIUM } else { FontWeight::NORMAL })
                .number_of_lines(1)
                // A label wider than its button ends in an ellipsis inside
                // the padding instead of running to the edges.
                .truncate()
                .flex_shrink(1.0)
                .min_w(px(0.0)),
        )
}

/// An XS [`button`] for inside a list's row: the same look, but not a Tab
/// stop of its own (the list is one; a row's menu and the sidebar reach the
/// same action by keyboard). Screen readers still find it by `label` and
/// press it.
pub fn row_button(
    text_label: impl IntoReactive<SharedString>,
    label: impl IntoReactive<SharedString>,
    on_press: impl Fn() + 'static,
) -> View {
    view()
        .h(zpx(Size::Xs.height()))
        .flex_row()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .px(zpx(6.0))
        .rounded(radius::sm)
        .role(AccessibilityRole::Button)
        .label(label)
        .focusable(false)
        .cursor_pointer()
        .on_press(on_press)
        .bg(move || theme().secondary)
        .text_color(move || theme().foreground)
        .transition_colors()
        .duration(motion::INSTANT)
        .hover(|s| s.bg(move || theme().input))
        .active(|s| s.bg(move || theme().input).scale(motion::PRESS))
        .child(
            text(text_label)
                .text_size(zpx_text(12.0))
                .line_height(zpx_text(16.0))
                .number_of_lines(1)
                .truncate()
                .flex_shrink(1.0)
                .min_w(px(0.0)),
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
        .gap(zpx(8.0))
        .h(zpx(size::DIFF_LINE))
        .pl(zpx(8.0))
        .pr(zpx(1.0))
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
        .child(view().flex_row().items_center().gap(zpx(2.0)).flex_shrink_0().children(actions))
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
        .gap(zpx(8.0))
        .px(zpx(12.0))
        .py(zpx(8.0))
        .min_h(zpx(size::BANNER))
        .flex_shrink_0()
        .bg(move || theme().accent)
        // A seam where its tint meets the panes under it.
        .border_b(t::seam_w)
        .border_color(t::seam)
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
                .gap(zpx(8.0))
                .accessibility_elements_hidden(true)
                .child(Type::Heading.apply(text(title)).truncate().min_w(px(0.0)).flex_shrink(1.0))
                .child(Type::Meta.apply(text(detail)).tabular_nums().number_of_lines(1).flex_shrink_0()),
        )
        .child(view().flex_row().items_center().gap(zpx(8.0)).flex_shrink_0().children(actions))
}

/// One of a few choices (Path / Tree, Unified / Split): SM, the chosen one
/// on a `secondary` fill that washes in. It drops its words for its glyph
/// alone while `compact` (a header too narrow for them); it is still said
/// by its label.
pub fn segment_compact(
    glyph: Icon,
    label: &'static str,
    selected: impl Fn() -> bool + Copy + 'static,
    on_press: impl Fn() + 'static,
    compact: impl Fn() -> bool + Copy + 'static,
) -> impl IntoElement {
    // The glyph alone says little: hovering names it.
    with_hint(
        base_button()
            .cursor_pointer()
            .on_press(on_press)
            .selected(selected)
            .accessibility_label(label)
            .flex_row()
            .items_center()
            .gap(zpx(6.0))
            .h(zpx(size::SM))
            .px(zpx(8.0))
            .rounded(radius::md)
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
            .child(text(label).text_size(zpx_text(14.0)).line_height(zpx_text(20.0)).style_when(compact, Styled::hidden))
            .style_when(compact, |s| s.gap(px(0.0))),
        label,
    )
}

/// A [`segment_compact`] that is an action, not a choice (docs/design/file-history-from-diff.md):
/// the single-file diff's History and Blame, which open the file view on
/// that lens, where the same pair stands chosen. It looks as an unchosen
/// segment at rest (no fill, `muted_foreground`), names itself in
/// `foreground` on hover, is said as a button by `said`, and drops its
/// words for its glyph while `compact`. While `why_not` gives a reason it
/// is disabled: 0.35 opacity, no hover, its hint saying the reason
/// (`History · not committed yet`); otherwise its hint is `hint` (the
/// label and its shortcut).
pub fn segment_button(
    (glyph, label): (Icon, &'static str),
    at: ElementRef,
    hint: impl Fn() -> SharedString + 'static,
    said: impl Fn() -> SharedString + 'static,
    why_not: impl Fn() -> Option<SharedString> + Copy + 'static,
    compact: impl Fn() -> bool + Copy + 'static,
    on_press: impl Fn() + 'static,
) -> View {
    view()
        .tooltip(hint_bound(move || match why_not() {
            Some(why) => SharedString::from(format!("{label} · {why}")),
            None => hint(),
        }))
        .child(
            base_button()
                .element_ref(&at)
                .cursor_pointer()
                .on_press(on_press)
                .disabled(move || why_not().is_some())
                .accessibility_label(move || Some(said()))
                .flex_row()
                .items_center()
                .gap(zpx(6.0))
                .h(zpx(size::SM))
                .px(zpx(8.0))
                .rounded(radius::md)
                .transition_colors()
                .duration(if reduce_motion() { 0.0 } else { motion::INSTANT })
                .text_color(move || theme().muted_foreground)
                .hover(|s| s.text_color(move || theme().foreground))
                .active(|s| s.bg(move || theme().secondary).text_color(move || theme().foreground))
                .focus_visible(focus_ring)
                .disabled_style(|s| s.opacity(0.35).text_color(move || theme().muted_foreground))
                .child(icon(glyph, size::GLYPH_SM))
                .child(text(label).text_size(zpx_text(14.0)).line_height(zpx_text(20.0)).style_when(compact, Styled::hidden))
                .style_when(compact, |s| s.gap(px(0.0))),
        )
}

/// [`segment_compact`] in words alone (All time / 1 year / 90 days): SM, the
/// chosen one on a `secondary` fill that washes in.
pub fn word_segment(label: &'static str, selected: impl Fn() -> bool + Copy + 'static, on_press: impl Fn() + 'static) -> impl IntoElement {
    base_button()
        .cursor_pointer()
        .on_press(on_press)
        .selected(selected)
        .accessibility_label(label)
        .flex_row()
        .items_center()
        .h(zpx(size::SM))
        .px(zpx(8.0))
        .rounded(radius::md)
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
        .child(text(label).text_size(zpx_text(14.0)).line_height(zpx_text(20.0)))
}

/// A row of segments for one choice, said as a radio group named `label`.
pub fn segments(label: &'static str, items: impl IntoIterator<Item = AnyElement>) -> View {
    view().flex_row().gap(zpx(4.0)).role(AccessibilityRole::Radiogroup).label(label).children(items)
}

/// A figure: a number in Hero (24 light, tabular) over its label in Meta,
/// said as one ("Commits, 8,123").
pub fn figure(value: impl Fn() -> SharedString + Clone + 'static, label: impl Into<SharedString>) -> View {
    let label: SharedString = label.into();
    let said = value.clone();
    let name = label.clone();
    figure_rich(
        Type::Hero.apply(text(value)).tabular_nums().number_of_lines(1),
        move || SharedString::from(format!("{name}, {}", said())),
        label,
    )
}

/// A figure whose value is any element (a number with its sign in
/// another colour, a skeleton block), over its label in Meta; `spoken`
/// says the whole.
pub fn figure_rich(value: impl IntoElement, spoken: impl Fn() -> SharedString + 'static, label: impl Into<SharedString>) -> View {
    view()
        .gap(zpx(4.0))
        .min_w(px(0.0))
        .role(AccessibilityRole::Text)
        .label(spoken)
        .child(view().min_w(px(0.0)).accessibility_elements_hidden(true).child(value))
        .child(Type::Meta.apply(text(label.into())).number_of_lines(1).accessibility_elements_hidden(true))
}

/// A signed count in Hero: the sign in `tone`, the digits in `foreground`.
pub fn signed_hero(sign: &'static str, digits: String, tone: fn() -> AdaptiveColor) -> View {
    view()
        .flex_row()
        .items_baseline()
        .min_w(px(0.0))
        .child(Type::Hero.apply(text(sign)).text_color(move || tone()).tabular_nums())
        .child(Type::Hero.apply(text(digits)).tabular_nums().number_of_lines(1))
}

/// "+412k −88k" in Meta, tabular: the signs coloured, as lines say what
/// they are in the page's one key.
pub fn lines_text(added: &str, removed: &str) -> View {
    view()
        .flex_row()
        .items_baseline()
        .gap(zpx(6.0))
        .flex_shrink_0()
        .child(
            view()
                .flex_row()
                .child(Type::Meta.apply(text("+")).text_color(move || t::added()))
                .child(Type::Meta.apply(text(added.to_owned())).tabular_nums()),
        )
        .child(
            view()
                .flex_row()
                .child(Type::Meta.apply(text("−")).text_color(move || t::deleted()))
                .child(Type::Meta.apply(text(removed.to_owned())).tabular_nums()),
        )
}

/// A changed file's "+12 −3" at its row's end (docs/design/commit-file-lines.md):
/// [`lines_text`] that follows `lines`, as a list cell is reused for
/// another file; nothing for a binary file (`None`). A side with no lines
/// is dimmed, so the row says at a glance which way the file went.
pub fn file_lines_bound(lines: impl Fn() -> Option<(usize, usize)> + 'static) -> View {
    let lines = computed(lines);
    let side = |sign: &'static str, tone: fn() -> AdaptiveColor, pick: fn((usize, usize)) -> usize| {
        let n = move || lines.get().map_or(0, pick);
        view()
            .flex_row()
            .opacity(move || if n() == 0 { 0.45_f32 } else { 1.0 })
            .child(Type::Meta.apply(text(sign)).text_color(move || tone()))
            .child(Type::Meta.apply(text(move || SharedString::from(crate::stats::compact(n())))).tabular_nums())
    };
    view()
        .flex_row()
        .items_baseline()
        .gap(zpx(6.0))
        .flex_shrink_0()
        .label(move || lines.get().map_or_else(SharedString::default, |(a, r)| SharedString::from(format!("{a} lines added, {r} removed"))))
        .child(side("+", t::added, |(a, _)| a))
        .child(side("−", t::deleted, |(_, r)| r))
        .style_when(move || lines.get().is_none(), Styled::hidden)
}

/// One block of a skeleton, `width` by `height` (a chart's bar).
pub fn skeleton_block(width: impl IntoReactive<Length>, height: f32) -> View {
    view().w(width).h(zpx(height)).flex_shrink_0().rounded(radius::sm).bg(t::skeleton)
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
        .cursor_pointer()
        .on_press(move || {
            open.update(|o| *o = !*o);
        })
        .role(AccessibilityRole::Button)
        .label(move || SharedString::from(format!("{name} ({})", count())))
        .accessibility_state(move || AccessibilityState { expanded: Some(open.get()), ..AccessibilityState::default() })
        .flex_row()
        .items_center()
        .gap(zpx(6.0))
        .h(zpx(size::LIST_ROW))
        .flex_shrink_0()
        .px(zpx(12.0))
        .text_color(move || theme().muted_foreground)
        .hover(|s| s.text_color(move || theme().foreground))
        .focus_visible(focus_ring_inset)
        .when(chevron_first, |b| b.child(chevron(move || open.get())))
        .child(Type::Eyebrow.apply(text(title)).text_color(move || theme().muted_foreground))
        .child(Type::Meta.apply(text(move || count().to_string())).tabular_nums())
        .when(!chevron_first, |b| b.child(view().flex_1()).child(chevron(move || open.get())))
}

/// A collapsible group of the sidebar: an Eyebrow title, a count and a
/// chevron that turns. The body hides cleanly when closed.
#[allow(dead_code)]
pub fn section(title: &'static str, count: impl Fn() -> usize + Copy + 'static, open: Signal<bool>, body: impl IntoElement) -> View {
    view()
        .pb(zpx(8.0))
        .overflow_hidden()
        .child(section_header(title, count, open, false))
        .child(view().overflow_hidden().style_when(move || !open.get(), Styled::hidden).child(body))
}

/// [`section`] whose header carries `header`, so the focus can be put on
/// it (the last row of a list gone, docs/design/everyday-git-1.md).
#[allow(dead_code)]
pub fn section_with_header(
    title: &'static str,
    count: impl Fn() -> usize + Copy + 'static,
    open: Signal<bool>,
    header: ElementRef,
    body: impl IntoElement,
) -> View {
    view()
        .pb(zpx(8.0))
        .overflow_hidden()
        .child(section_header(title, count, open, false).element_ref(&header))
        .child(view().overflow_hidden().style_when(move || !open.get(), Styled::hidden).child(body))
}

/// Keeps a scroll view's place through a zoom step: the content at the top
/// stays at the top, as the offset follows the content's scale (taken at the
/// step, before the layout can clamp it, and applied on the next frame).
/// Give the returned listener to the scroll view's `on_scroll`, and its
/// `element_ref` to `at`.
pub fn keep_place_on_zoom(at: ElementRef) -> impl Fn(&ScrollEvent) + 'static {
    let offset = stored(0.0_f32);
    let from = stored(untracked(t::z));
    effect(move || {
        let zoom = t::z();
        let old = from.replace(zoom);
        if (old - zoom).abs() <= f32::EPSILON || old <= 0.0 {
            return;
        }
        let y = offset.with(|y| *y) * zoom / old;
        if y > 0.0 {
            set_timeout(Duration::ZERO, move || at.scroll_to(Point::new(px(0.0), px(y)), false));
        }
    });
    move |e| {
        offset.replace(e.offset.y.0);
    }
}

/// Where Tab and Shift+Tab go from a section's header when a neighbouring
/// section's list virtualizes its rows: a list's rows that are not made
/// are not in the platform's tab order, so the header sends the keyboard
/// into the list itself. Each way is `(whether, go)`: Tab on the header
/// goes into the section's own list (`forward`), Shift+Tab into the list
/// of the section above (`back`), while `whether` holds.
#[derive(Clone, Default)]
pub struct HeaderTabs {
    pub forward: Option<TabInto>,
    pub back: Option<TabInto>,
}

/// Whether a header's Tab has somewhere to go, and going there.
pub type TabInto = (Rc<dyn Fn() -> bool>, Rc<dyn Fn()>);

impl HeaderTabs {
    pub fn on(&self, hdr: View) -> View {
        if self.forward.is_none() && self.back.is_none() {
            return hdr;
        }
        let capture = self.clone();
        let heard = self.clone();
        hdr.capture_keys(move || {
            let mut keys = Vec::new();
            if capture.forward.as_ref().is_some_and(|(whether, _)| whether()) {
                keys.extend(nsh_core::keymap::Keystroke::parse_with("tab", false));
            }
            if capture.back.as_ref().is_some_and(|(whether, _)| whether()) {
                keys.extend(nsh_core::keymap::Keystroke::parse_with("shift+tab", false));
            }
            KeyCapture::keys(keys)
        })
        .on_key_down(move |e: &KeyEvent| {
            let m = e.modifiers;
            if e.key != "Tab" || m.cmd || m.ctrl || m.alt {
                return;
            }
            let way = if m.shift { &heard.back } else { &heard.forward };
            if let Some((whether, go)) = way
                && whether()
            {
                go();
            }
        })
    }
}

/// A sticky accordion section for the sidebar: its header is always visible
/// (`flex_shrink_0`), and when open its body scrolls inside the available
/// space without pushing other section headers out of view.
pub fn sticky_section(
    title: &'static str,
    count: impl Fn() -> usize + Copy + 'static,
    open: Signal<bool>,
    header: Option<ElementRef>,
    ideal_body_h: impl Fn() -> f32 + Copy + 'static,
    body: impl IntoElement,
) -> View {
    let body_at = element_ref();
    let keep = keep_place_on_zoom(body_at);
    let scrolled = scroll()
        .flex_1()
        .min_h(px(0.0))
        .element_ref(&body_at)
        .on_scroll(keep)
        .style_when(move || !open.get(), Styled::hidden)
        .child(view().pb(zpx(4.0)).child(body));
    section_chrome(title, count, open, header, ideal_body_h, HeaderTabs::default(), scrolled)
}

/// A signal that turns true the first time `open` is, and stays.
pub fn ever_open(open: Signal<bool>) -> Signal<bool> {
    let made = signal(open.get_untracked());
    effect(move || {
        if open.get() && !made.get_untracked() {
            made.set(true);
        }
    });
    made
}

/// A section of the sidebar whose body is a list that virtualizes its own
/// rows (`list`, a `list` with its own scroll): the body is
/// `ideal_body_h()` tall (rows at this zoom and the 4 pt pad under them), so
/// the section is as tall as [`sticky_section`]'s is with the same rows
/// mounted, and shrinks the same way in a short window. The list is made
/// the first time the section opens.
pub fn sticky_section_list(
    title: &'static str,
    count: impl Fn() -> usize + Copy + 'static,
    open: Signal<bool>,
    header: Option<ElementRef>,
    ideal_body_h: impl Fn() -> f32 + Copy + 'static,
    tabs: HeaderTabs,
    list: impl Fn() -> AnyElement + 'static,
) -> View {
    let made = ever_open(open);
    let body = view()
        .flex_shrink(1.0)
        .min_h(px(0.0))
        .overflow_hidden()
        .style_with(move |s| {
            let rows = (ideal_body_h().max(size::LIST_ROW) / size::LIST_ROW).max(1.0);
            let h = if rows.fract() == 0.0 { t::zf(size::LIST_ROW) * rows + t::zf(4.0) } else { t::zf(rows * size::LIST_ROW + 4.0) };
            if open.get() { s.h(px(h)) } else { s.hidden() }
        })
        .child(when(move || made.get(), list));
    section_chrome(title, count, open, header, ideal_body_h, tabs, body)
}

/// The chrome of a sticky section: the header and the body's cap.
fn section_chrome(
    title: &'static str,
    count: impl Fn() -> usize + Copy + 'static,
    open: Signal<bool>,
    header: Option<ElementRef>,
    ideal_body_h: impl Fn() -> f32 + Copy + 'static,
    tabs: HeaderTabs,
    body: impl IntoElement,
) -> View {
    // The handle stands a step off the sidebar's fill, in the repository's
    // hue, so the sections read as folds (docs/design/sidebar-tabs.md).
    let mut hdr = section_header(title, count, open, false)
        .bg(t::sidebar_hover)
        // Eases into the next repository's hue with the sidebar.
        .transition_colors()
        .duration(if reduce_motion() { 0.0 } else { motion::RECOLOUR })
        .ease_in_out();
    if let Some(h) = header {
        hdr = hdr.element_ref(&h);
    }
    let hdr = tabs.on(hdr);
    view()
        .overflow_hidden()
        .border_t_1()
        .border_color(move || theme().border.opacity(0.5))
        .style_with(move |s| {
            if open.get() {
                // Whole rows at this zoom: each row is `zf(LIST_ROW)` (on the
                // half point), so the cap counts rows rather than scaling
                // their sum, which would end a row short or long.
                let body = ideal_body_h().max(size::LIST_ROW);
                let rows = body / size::LIST_ROW;
                let max_h = if rows.fract() == 0.0 {
                    t::zf(size::LIST_ROW) * (1.0 + rows) + t::zf(4.0) + 2.0
                } else {
                    t::zf(size::LIST_ROW + body + 6.0)
                };
                // `flex: 1 1 0`: the open sections share the height evenly,
                // each up to its own rows, and what a short one leaves goes
                // to the long ones. Grown from their own heights instead,
                // they would shrink in proportion to them, and a few
                // worktrees under hundreds of branches would get no row
                // (docs/design/sidebar-share.md).
                s.flex_1().min_h(zpx(size::LIST_ROW)).max_h(px(max_h))
            } else {
                s.flex_grow(0.0).flex_shrink(0.0).h(zpx(size::LIST_ROW))
            }
        })
        .child(hdr)
        .child(body)
}

/// Wraps a press handler so a second press within 350 ms invokes
/// `on_double_click` while the first press runs `on_press` immediately.
pub fn with_double_click(on_press: impl Fn() + 'static, on_double_click: impl Fn() + 'static) -> impl Fn() + 'static {
    let last = stored(None::<nsh_core::time::Instant>);
    move || {
        let now = nsh_core::time::now();
        let is_double = last.with(|l| l.is_some_and(|prev| now.saturating_duration_since(prev) <= Duration::from_millis(350)));
        if is_double {
            last.replace(None);
            on_double_click();
        } else {
            last.replace(Some(now));
            on_press();
        }
    }
}

/// Where a ref's row stands in a sidebar tree: how deep (0 at the top
/// level), and the byte of its name where what the row shows starts.
pub struct TreeLeaf {
    pub depth: Box<dyn Fn() -> usize>,
    pub from: Box<dyn Fn() -> usize>,
}

/// A ref's row of a sidebar tree, for a `list` cell: indented under its
/// folder, showing the part of `label` (the whole ref name, which screen
/// readers hear) from `leaf.from`, its folder part muted first. `meta`
/// is the lane, when it has one.
pub fn sidebar_leaf_bound(
    glyph: Icon,
    label: impl Fn() -> SharedString + Clone + 'static,
    current: impl Fn() -> bool + Copy + 'static,
    meta: Option<Box<dyn Fn() -> RowMeta>>,
    selected: impl Fn() -> bool + 'static,
    on_press: impl Fn() + 'static,
    leaf: TreeLeaf,
) -> View {
    let name = label.clone();
    let meta = meta.map(|m| (Rc::new(name) as Rc<dyn Fn() -> SharedString>, m));
    row_of_sidebar(glyph, label, current, meta, selected, on_press, Some(leaf))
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

/// A row of the sidebar's lists: a glyph on the 12 pt spine, a name and a
/// trailing Meta lane that follows `meta` (docs/design/everyday-git-1.md).
/// The lane is end-aligned in tabular figures and never shrinks; the name
/// truncates first. `current` (the checked-out branch) is medium in the
/// hue's ink with a dot after it, no fill; `selected` is the
/// `sidebar_selected` fill in the repository's hue, and the name, glyph,
/// lane and dot take its ink (docs/design/sidebar-tree-and-accent-
/// selection.md, 3.2).
pub fn sidebar_row_meta(
    glyph: Icon,
    label: impl Into<SharedString>,
    current: bool,
    meta: impl Fn() -> RowMeta + 'static,
    selected: impl Fn() -> bool + 'static,
    on_press: impl Fn() + 'static,
) -> View {
    let label = label.into();
    let name = label.clone();
    row_of_sidebar(glyph, label, move || current, Some((Rc::new(move || name.clone()), Box::new(meta))), selected, on_press, None)
}

/// The fill of a sidebar row's hover and press: the selected fill while
/// it is selected (no second fill), else `rest`.
fn row_fill(selected: impl Fn() -> bool + Copy + 'static, rest: fn() -> AdaptiveColor) -> impl Fn() -> AdaptiveColor {
    move || if selected() { t::sidebar_selected() } else { rest() }
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn row_of_sidebar(
    glyph: Icon,
    label: impl IntoReactive<SharedString>,
    current: impl Fn() -> bool + Copy + 'static,
    meta: Option<(Rc<dyn Fn() -> SharedString>, Box<dyn Fn() -> RowMeta>)>,
    selected: impl Fn() -> bool + 'static,
    on_press: impl Fn() + 'static,
    leaf: Option<TreeLeaf>,
) -> View {
    let selected = computed(selected);
    let selected = move || selected.get();
    let meta = meta.map(|(name, meta)| (name, computed(meta)));
    let pressed = move || theme().sidebar_accent;
    let ink = t::sidebar_selected_foreground;
    // The name shown, split into the folder part (muted) and the name,
    // when the row is in a tree.
    let tree = leaf.map(|l| {
        let depth = computed(move || (l.depth)().min(crate::ui::theme::SIDEBAR_TREE_MAX_DEPTH));
        let from = computed(move || (l.from)());
        (depth, from)
    });
    let label = {
        let f = match label.into_reactive() {
            Reactive::Static(v) => Rc::new(move || v.clone()) as Rc<dyn Fn() -> SharedString>,
            Reactive::Bound(f) => f,
        };
        computed(move || f())
    };
    let row = view()
        .cursor_pointer()
        .on_press(on_press)
        .role(AccessibilityRole::Button)
        .flex_row()
        .items_center()
        .gap(zpx(8.0))
        .h(zpx(size::LIST_ROW))
        .mx(zpx(6.0))
        .px(zpx(6.0))
        .rounded(radius::md)
        .transition_colors()
        .duration(motion::INSTANT)
        .hover(move |s| s.bg(row_fill(selected, t::sidebar_hover)))
        .active(move |s| s.bg(move || if selected() { t::sidebar_selected() } else { pressed() }))
        .style_with(move |s| if selected() { s.bg(t::sidebar_selected) } else { s })
        .focus_visible(focus_ring)
        // The checked-out branch's or worktree's glyph takes the accent.
        .child(icon(glyph, size::GLYPH_SM).text_color(move || {
            if selected() {
                ink()
            } else if current() {
                theme().primary
            } else {
                theme().muted_foreground
            }
        }));
    let row = match tree {
        Some((depth, from)) => {
            // The folder part (muted) and the name; most rows have no
            // folder part, and show the name alone, as a flat row does.
            let parts = computed(move || {
                label.with(|l| {
                    let (prefix, name) = crate::ref_tree::split_shown(l, from.get());
                    (SharedString::from(prefix.to_owned()), SharedString::from(name.to_owned()))
                })
            });
            let has_prefix = computed(move || parts.with(|p| !p.0.is_empty()));
            let name = move |grow: bool| {
                let shown = Type::Body.apply(text(move || parts.with(|p| p.1.clone())));
                let shown = if grow { shown.flex_1() } else { shown.flex_shrink(1.0) };
                shown
                    .min_w(px(0.0))
                    .truncate()
                    .style_when(move || selected() || current(), |s| s.text_color(t::sidebar_selected_foreground))
                    .style_when(current, |s| s.font_weight(FontWeight::MEDIUM))
            };
            row.pl(move || px(t::zf(6.0 + TREE_STEP * depth.get() as f32)))
                // A button, as the sidebar's rows have been (the app's tests and
                // the platform's presses find them so), at its depth.
                .accessibility_level(move || depth.get() as u32 + 1)
                .child(
                    when(
                        move || has_prefix.get(),
                        move || {
                            view()
                                .flex_1()
                                .min_w(px(0.0))
                                .flex_row()
                                .items_center()
                                .child(
                                    Type::Body
                                        .apply(text(move || parts.with(|p| p.0.clone())))
                                        // The prefix gives way first: a long name keeps
                                        // its own ellipsis and the lane stays whole.
                                        .flex_shrink(100.0)
                                        .min_w(px(0.0))
                                        .truncate()
                                        .text_color(move || if selected() { ink() } else { theme().muted_foreground }),
                                )
                                .child(name(false))
                        },
                    )
                    .otherwise(move || name(true)),
                )
        }
        None => row.child(
            Type::Body
                .apply(text(move || label.get()))
                .flex_1()
                .min_w(px(0.0))
                .truncate()
                .style_when(move || selected() || current(), |s| s.text_color(t::sidebar_selected_foreground))
                .style_when(current, |s| s.font_weight(FontWeight::MEDIUM)),
        ),
    };
    let in_tree = tree.is_some();
    let row = match meta {
        // Screen readers hear the name, then the lane's spoken part.
        Some((name, meta)) => row
            .label(move || {
                meta.with(|m| {
                    let name = name();
                    if m.spoken.is_empty() { name } else { SharedString::from(format!("{name}, {}", m.spoken)) }
                })
            })
            .child(
                Type::Meta
                    .apply(text(move || meta.with(|m| m.shown.clone())))
                    .tabular_nums()
                    .flex_shrink_0()
                    .number_of_lines(1)
                    .accessibility_elements_hidden(true)
                    .style_when(selected, |s| s.text_color(t::sidebar_selected_foreground))
                    .style_when(move || meta.with(|m| m.shown.is_empty()), Styled::hidden),
            ),
        // A tree row without a lane is still named by its whole ref.
        None if in_tree => row.label(move || label.get()),
        None => row,
    };
    row.accessibility_state(move || AccessibilityState {
        selected: selected(),
        current: current().then_some(nsh_core::AccessibilityCurrent::True),
        ..AccessibilityState::default()
    })
    .child(
        // The current branch's dot, in a fixed trailing slot.
        view()
            .size(zpx(6.0))
            .rounded_full()
            .bg(move || if selected() { ink() } else { theme().primary })
            .test_id("sidebar-dot")
            .accessibility_elements_hidden(true)
            .style_when(move || !current(), Styled::hidden),
    )
}

/// What a folder row of a sidebar tree shows now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SidebarFolder {
    pub name: SharedString,
    pub depth: usize,
    /// The refs under it, at any depth.
    pub count: usize,
    pub open: bool,
    /// What it holds, in one and in many ("branch", "branches").
    pub noun: (&'static str, &'static str),
}

/// A folder of a sidebar tree, for a `list` cell (it follows `folder`):
/// a chevron that turns, its name (truncating first) and the count of
/// refs under it, no glyph and no lane. A press toggles it (`on_toggle`;
/// the rows below glide); the second press of a double-click is ignored,
/// so a habitual double-click leaves it open. It is never selected, and
/// has no menu. Screen readers hear "feature, 110 branches, collapsed".
pub fn sidebar_folder_row_bound(folder: impl Fn() -> SidebarFolder + 'static, on_toggle: impl Fn() + 'static) -> View {
    let folder = computed(folder);
    let open = move || folder.with(|f| f.open);
    let label = move || {
        folder.with(|f| {
            let noun = if f.count == 1 { f.noun.0 } else { f.noun.1 };
            SharedString::from(format!("{}, {} {noun}, {}", f.name, f.count, if f.open { "expanded" } else { "collapsed" }))
        })
    };
    let press = with_double_click(
        move || {
            glide(motion::BASE);
            on_toggle();
        },
        || {},
    );
    view()
        .cursor_pointer()
        .on_press(press)
        .role(AccessibilityRole::TreeItem)
        .label(label)
        .accessibility_level(move || folder.with(|f| f.depth) as u32 + 1)
        .accessibility_state(move || AccessibilityState { expanded: Some(open()), ..AccessibilityState::default() })
        .group()
        .flex_row()
        .items_center()
        .gap(zpx(8.0))
        .h(zpx(size::LIST_ROW))
        .mx(zpx(6.0))
        .pr(zpx(6.0))
        .pl(move || px(t::zf(6.0 + TREE_STEP * folder.with(|f| f.depth).min(crate::ui::theme::SIDEBAR_TREE_MAX_DEPTH) as f32)))
        .rounded(radius::md)
        .transition_colors()
        .duration(motion::INSTANT)
        .hover(|s| s.bg(t::sidebar_hover))
        .active(|s| s.bg(move || theme().sidebar_accent))
        .focus_visible(focus_ring)
        .child(
            view()
                .size(zpx(size::GLYPH_SM))
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .text_color(move || theme().muted_foreground)
                .group_hover(|s| s.text_color(move || theme().foreground))
                .accessibility_elements_hidden(true)
                .child(chevron_turning(open, motion::INSTANT)),
        )
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .flex_row()
                .items_baseline()
                .gap(zpx(6.0))
                .accessibility_elements_hidden(true)
                .child(
                    Type::Body
                        .apply(text(move || folder.with(|f| f.name.clone())))
                        .flex_shrink(1.0)
                        .min_w(px(0.0))
                        .truncate()
                        .text_color(move || theme().foreground),
                )
                .child(
                    Type::Meta
                        .apply(text(move || folder.with(|f| f.count.to_string())))
                        .tabular_nums()
                        .flex_shrink_0()
                        .text_color(move || theme().muted_foreground),
                ),
        )
}

/// How far a tree's row at `depth` is indented: the 12 pt spine and a
/// [`TREE_STEP`] per level.
fn tree_inset(depth: usize) -> Points {
    px(t::zf(12.0 + TREE_STEP * depth as f32))
}

/// A level of a folder tree, in points.
pub const TREE_STEP: f32 = 12.0;

/// Makes the twin of a file row's name from the name's words: an element
/// laid over the name ([`flight_twin`] inside whatever mounts it).
pub type MakeTwin = Rc<dyn Fn(Rc<dyn Fn() -> SharedString>) -> AnyElement>;

/// A file of the changes or of a commit: its change glyph on the 12 pt
/// spine, its directory (muted, truncating first) and name, and actions
/// at the end (discard, stage, unstage) revealed on hover, on the
/// keyboard's focus or while the row is selected. A press opens its diff.
/// In a folder tree while `depth()` is `Some`: indented [`TREE_STEP`] per
/// level, only the file's name shown (screen readers still hear the full
/// path). `None` is the Path look.
///
/// `twin` (with the signal of the keyboard's focus being in the row) makes
/// the twin placed over the name's leading edge, a source for the name of
/// the diff the row opens (docs/design/shared-element-transitions.md);
/// `None` has no extra view. The twin is made only while the pointer is on
/// the row (heard here) or the keyboard's focus is (the caller's signal,
/// `flight::arming`), each its own signal so neither undoes the other, and
/// a list holds a twin or two, not one in every cell.
///
/// Made for a `list` cell, which shows other files as it is reused: its
/// glyph, tone and path follow the closures.
pub fn file_row_at(
    depth: impl Fn() -> Option<usize> + 'static,
    (glyph, tone): (impl Fn() -> Icon + 'static, impl Fn() -> AdaptiveColor + 'static),
    path: impl Fn() -> SharedString + 'static,
    selected: impl Fn() -> bool + 'static,
    on_open: impl Fn() + 'static,
    actions: Vec<nsh_base::ButtonElement>,
    twin: Option<(MakeTwin, Signal<bool>)>,
) -> nsh_base::ButtonElement {
    let depth = computed(depth);
    let selected = computed(selected);
    let selected = move || selected.get();
    let path = computed(path);
    let (twin, focused) = twin.unzip();
    let focused = focused.unwrap_or_else(|| signal(false));
    let hovered = signal(false);
    // Whether the pointer or the keyboard's focus is on the row: only then
    // does it hold a twin, so a list holds one (at most two) rather than a
    // twin in every cell it builds.
    let armed = computed(move || hovered.get() || focused.get());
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
        .cursor_pointer()
        .on_press(on_open)
        .on_mouse_enter(move |_: &MouseEvent| hovered.set(true))
        .on_mouse_leave(move |_: &MouseEvent| hovered.set(false))
        .accessibility_label(move || Some(path.get()))
        .selected(selected)
        .group()
        .relative()
        .flex_row()
        .items_center()
        .gap(zpx(8.0))
        .h(zpx(size::LIST_ROW))
        .pl(move || tree_inset(depth.get().unwrap_or(0)))
        .pr(zpx(6.0))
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
                .child(match twin {
                    // The name, with its twin laid over its leading edge.
                    Some(twin) => view()
                        .relative()
                        .flex_shrink_0()
                        .child(Type::Body.apply(text(move || split(false))))
                        .child(when(move || armed.get(), move || twin(Rc::new(move || split(false)))))
                        .into_element(),
                    None => Type::Body.apply(text(move || split(false))).flex_shrink_0().into_element(),
                }),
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

/// The twin of a file's name: a copy of it set in Heading (the role of the
/// header name it flies to, so both ends are the same size), laid over the
/// name's leading edge, never drawn (opacity 0), never hit and never
/// heard. It is keyed with `key` so the header name that comes in as the
/// row's diff opens starts where the row's name is. It has no states.
pub fn flight_twin(
    key: impl Fn() -> Option<std::sync::Arc<str>> + 'static,
    name: Rc<dyn Fn() -> SharedString>,
    me: ElementRef,
    laid: impl Fn(&Bounds<Points>) + 'static,
) -> View {
    view()
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .opacity(0.0)
        .pointer_events(nsh_core::PointerEvents::None)
        .accessibility_elements_hidden(true)
        .element_ref(&me)
        .on_layout(laid)
        .shared_element(key)
        .child(Type::Heading.apply(text(move || name())).truncate().flex_shrink_0())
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
/// Made for a `list` cell: it follows `folder`.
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
        .cursor_pointer()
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
        .gap(zpx(8.0))
        .h(zpx(size::LIST_ROW))
        .pl(move || tree_inset(folder.with(|f| f.depth)))
        .pr(zpx(6.0))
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
                .gap(zpx(6.0))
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
/// `selected` is the `sidebar_selected` fill and the ink, as a [`sidebar_row`]'s.
pub fn item_row(
    glyph: Icon,
    title: impl Into<SharedString>,
    meta: impl Into<SharedString>,
    role: AccessibilityRole,
    selected: impl Fn() -> bool + 'static,
    on_press: impl Fn() + 'static,
) -> nsh_base::ButtonElement {
    let title = title.into();
    let label = title.clone();
    let selected = computed(selected);
    item_row_with(
        icon(glyph, size::GLYPH_SM)
            .text_color(move || if selected.get() { t::sidebar_selected_foreground() } else { theme().muted_foreground })
            .into_element(),
        title,
        meta,
        move || label.clone(),
        role,
        move || selected.get(),
        on_press,
    )
}

/// Where a pull request stands, as its glyph wears it (GitHub's
/// convention): open in the added green, a draft muted with a dashed
/// glyph, merged in [`t::merged`]'s purple, closed in the deleted red.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PullMark {
    Open,
    Draft,
    Merged,
    Closed,
}

impl PullMark {
    fn glyph(self) -> Icon {
        match self {
            PullMark::Open => Icon::PullRequest,
            PullMark::Draft => Icon::PullRequestDraft,
            PullMark::Merged => Icon::PullRequestMerged,
            PullMark::Closed => Icon::PullRequestClosed,
        }
    }

    fn tone(self) -> AdaptiveColor {
        match self {
            PullMark::Open => t::added(),
            PullMark::Draft => theme().muted_foreground,
            PullMark::Merged => t::merged(),
            PullMark::Closed => t::deleted(),
        }
    }
}

/// The diameter of a pull request glyph's checks dot, and the ring of the
/// row's fill around it that parts it from the glyph's strokes.
const CHECKS_DOT: f32 = 6.0;
const CHECKS_RING: f32 = 1.5;

/// A pull request's [`item_row`]: its glyph wears `mark`'s shape and tone,
/// and a dot on the glyph's top corner says its checks together in the
/// [`Status`] tones (passed, failed, running; none for no checks or
/// neutral ones). Both follow the item as it changes. Screen readers hear
/// `spoken` ("#7 Fix the login, Draft, checks failed").
pub fn pull_row(
    mark: impl Fn() -> PullMark + 'static,
    checks: impl Fn() -> Option<Status> + 'static,
    title: impl Into<SharedString>,
    meta: impl Into<SharedString>,
    spoken: impl Fn() -> SharedString + 'static,
    selected: impl Fn() -> bool + 'static,
    on_press: impl Fn() + 'static,
) -> nsh_base::ButtonElement {
    let mark = computed(mark);
    let checks = computed(move || checks().filter(|s| *s != Status::Neutral));
    let selected = computed(selected);
    // The ring is the row's own fill: the sidebar at rest, its hover, the
    // selected row's.
    let dot = view()
        .absolute()
        .top(zpx(-CHECKS_RING - 1.0))
        .right(zpx(-CHECKS_RING - 1.0))
        .size(zpx(CHECKS_DOT + 2.0 * CHECKS_RING))
        .rounded_full()
        .border(zpx(CHECKS_RING))
        .border_color(move || if selected.get() { t::sidebar_selected() } else { theme().sidebar })
        .group_hover(|s| s.border_color(move || if selected.get() { t::sidebar_selected() } else { t::sidebar_hover() }))
        .bg(move || checks.get().map_or(theme().muted_foreground, Status::tone))
        .transition_colors()
        .duration(motion::INSTANT)
        .style_when(move || checks.get().is_none(), Styled::hidden);
    let glyph = view()
        .relative()
        .flex_shrink_0()
        .accessibility_elements_hidden(true)
        .child(icon_bound(move || mark.get().glyph(), size::GLYPH_SM).text_color(move || mark.get().tone()))
        .child(dot)
        .into_element();
    item_row_with(glyph, title.into(), meta, spoken, AccessibilityRole::Button, move || selected.get(), on_press)
}

/// An [`item_row`] with `glyph` (any element) on the spine and the label
/// `label`.
fn item_row_with(
    glyph: AnyElement,
    title: SharedString,
    meta: impl Into<SharedString>,
    label: impl Fn() -> SharedString + 'static,
    role: AccessibilityRole,
    selected: impl Fn() -> bool + 'static,
    on_press: impl Fn() + 'static,
) -> nsh_base::ButtonElement {
    let selected = computed(selected);
    let selected = move || selected.get();
    base_button()
        .group()
        .selected(selected)
        .flex_row()
        .items_center()
        .gap(zpx(8.0))
        .h(zpx(44.0))
        .mx(zpx(6.0))
        .px(zpx(6.0))
        .rounded(radius::md)
        .role(role)
        .accessibility_label(move || Some(label()))
        .cursor_pointer()
        .on_press(on_press)
        .transition_colors()
        .duration(motion::INSTANT)
        .hover(move |s| s.bg(row_fill(selected, t::sidebar_hover)))
        .active(move |s| s.bg(move || if selected() { t::sidebar_selected() } else { theme().sidebar_accent }))
        .style_with(move |s| if selected() { s.bg(t::sidebar_selected) } else { s })
        .focus_visible(focus_ring)
        .child(glyph)
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap(zpx(2.0))
                .child(Type::Body.apply(text(title)).truncate().style_when(selected, |s| s.text_color(t::sidebar_selected_foreground)))
                .child(Type::Meta.apply(text(meta.into())).truncate().style_when(selected, |s| s.text_color(t::sidebar_selected_foreground))),
        )
}

/// The count's width in a [`person_row_detail`].
pub const PERSON_COUNT_W: f32 = 64.0;

/// The lines column's width in a [`person_row_detail`], and a
/// [`path_row`]'s count and lines columns.
pub const PERSON_LINES_W: f32 = 96.0;
pub const PATH_BAR_W: f32 = 120.0;
pub const PATH_COL_W: f32 = 96.0;

/// A person's row with a second line (docs/design/insights-2.md, §3.2):
/// avatar (solid, 24), the name (Body) over `span` (Meta), a share bar
/// `share_w` wide, the count and, when `wide`, the lines column (a
/// skeleton while `lines` is `None`). Not `wide`, the lines join the span
/// line. 44 tall; a press does `on_press`, said by `spoken`.
#[allow(clippy::too_many_arguments)]
pub fn person_row_detail(
    name: &str,
    email: &str,
    span: &str,
    count: &str,
    lines: Option<(usize, usize)>,
    share: f32,
    spoken: SharedString,
    wide: bool,
    share_w: f32,
    on_press: impl Fn() + 'static,
) -> nsh_base::ButtonElement {
    let compact = |n| crate::stats::compact(n);
    let meta = view()
        .flex_row()
        .items_baseline()
        .gap(zpx(4.0))
        .min_w(px(0.0))
        .child(Type::Meta.apply(text(span.to_owned())).truncate().min_w(px(0.0)).flex_shrink(1.0));
    let meta = match lines {
        Some((a, r)) if !wide => meta.child(Type::Meta.apply(text("·")).flex_shrink_0()).child(lines_text(&compact(a), &compact(r))),
        _ => meta,
    };
    let row = base_button()
        .flex_row()
        .items_center()
        .gap(zpx(12.0))
        .h(zpx(44.0))
        .px(zpx(8.0))
        .rounded(radius::md)
        .accessibility_label(spoken)
        .cursor_pointer()
        .on_press(on_press)
        .transition_colors()
        .duration(motion::INSTANT)
        .hover(|s| s.bg(move || theme().secondary))
        .active(|s| s.bg(move || theme().input).scale(motion::PRESS))
        .focus_visible(focus_ring)
        .child(avatar(name, email, 24.0, Tone::Solid))
        .child(view().flex_1().min_w(px(0.0)).child(Type::Body.apply(text(name.to_owned())).truncate()).child(meta))
        .child(super::charts::share_bar(share, hue_of(email)).w(zpx(share_w)).flex_shrink_0())
        .child(Type::Meta.apply(text(count.to_owned())).tabular_nums().text_right().w(zpx(PERSON_COUNT_W)).flex_shrink_0());
    if !wide {
        return row;
    }
    row.child(match lines {
        Some((a, r)) => view().w(zpx(PERSON_LINES_W)).flex_row().justify_end().flex_shrink_0().child(lines_text(&compact(a), &compact(r))),
        None => view().w(zpx(PERSON_LINES_W)).flex_row().justify_end().flex_shrink_0().child(skeleton_bar(zpx(56.0))),
    })
}

/// A Most changed row (28 tall, docs/design/insights-2.md, §3.3): its path
/// in two tones (the folder `muted-foreground`, the name `foreground`),
/// truncated from the head so the name shows, a `lane-0` share bar, the
/// count and the lines. Pressable with `on_press`; without one it is a
/// plain row (a folder, a deleted file, whose `note` says so).
pub fn path_row(
    folder: &str,
    name: &str,
    note: Option<&'static str>,
    share: f32,
    count: &str,
    lines: Option<(usize, usize)>,
    spoken: SharedString,
    on_press: Option<Box<dyn Fn()>>,
    twin: Option<MakeTwin>,
) -> AnyElement {
    // A twin only while the pointer or the keyboard's focus is on the row,
    // as in [`file_row_at`]; a row that is not pressed has none.
    let (hovered, focused, row) = (signal(false), signal(false), element_ref());
    let twin = twin.filter(|_| on_press.is_some()).map(|twin| {
        row.on_focus_in(move || focused.set(true));
        row.on_focus_out(move || focused.set(false));
        (twin, computed(move || hovered.get() || focused.get()))
    });
    let path = path_label(folder, name, twin);
    let columns = view()
        .flex_row()
        .items_center()
        .gap(zpx(12.0))
        .flex_shrink_0()
        .child(super::charts::accent_bar(share).w(zpx(PATH_BAR_W)).flex_shrink_0())
        .child(Type::Meta.apply(text(count.to_owned())).tabular_nums().text_right().w(zpx(PATH_COL_W)).flex_shrink_0())
        .child(match lines {
            Some((a, r)) => view()
                .w(zpx(PATH_COL_W))
                .flex_row()
                .justify_end()
                .flex_shrink_0()
                .child(lines_text(&crate::stats::compact(a), &crate::stats::compact(r))),
            None => view().w(zpx(PATH_COL_W)).flex_row().justify_end().flex_shrink_0().child(skeleton_bar(zpx(56.0))),
        });
    let note = note.map(|n| Type::Meta.apply(text(n)).flex_shrink_0());
    match on_press {
        Some(on_press) => base_button()
            .flex_row()
            .items_center()
            .gap(zpx(12.0))
            .h(zpx(size::LIST_ROW))
            .px(zpx(8.0))
            .rounded(radius::md)
            .accessibility_label(spoken)
            .cursor_pointer()
            .on_press(on_press)
            .element_ref(&row)
            .on_mouse_enter(move |_: &MouseEvent| hovered.set(true))
            .on_mouse_leave(move |_: &MouseEvent| hovered.set(false))
            .transition_colors()
            .duration(motion::INSTANT)
            .hover(|s| s.bg(move || theme().secondary))
            .active(|s| s.bg(move || theme().input).scale(motion::PRESS))
            .focus_visible(focus_ring)
            .child(path)
            .children(note)
            .child(columns)
            .into_element(),
        None => view()
            .flex_row()
            .items_center()
            .gap(zpx(12.0))
            .h(zpx(size::LIST_ROW))
            .px(zpx(8.0))
            .role(AccessibilityRole::Text)
            .label(spoken)
            .child(path)
            .children(note)
            .child(columns)
            .into_element(),
    }
}

/// A path as two tones on one line: the folder muted, the name in the
/// foreground; it gives way from its head (`…`), never the name's end.
fn path_label(folder: &str, name: &str, twin: Option<(MakeTwin, Memo<bool>)>) -> View {
    let shown: SharedString = name.to_owned().into();
    let words = shown.clone();
    // The folder part shrinks and clips at its start; the name keeps its
    // width.
    view()
        .flex_row()
        .flex_1()
        .min_w(px(0.0))
        .accessibility_elements_hidden(true)
        .child(
            Type::Body
                .apply(text(folder.to_owned()))
                .text_color(move || theme().muted_foreground)
                .number_of_lines(1u32)
                .text_overflow(nsh_core::EllipsizeMode::Head)
                .min_w(px(0.0))
                .flex_shrink(1.0),
        )
        .child(match twin {
            // The name, with its twin laid over its leading edge.
            Some((twin, armed)) => view()
                .relative()
                .flex_shrink_0()
                .max_w(percentage(1.0))
                .child(Type::Body.apply(text(shown)).number_of_lines(1))
                .child(when(
                    move || armed.get(),
                    move || {
                        twin(Rc::new({
                            let words = words.clone();
                            move || words.clone()
                        }))
                    },
                ))
                .into_element(),
            None => Type::Body.apply(text(shown)).number_of_lines(1).flex_shrink_0().max_w(percentage(1.0)).into_element(),
        })
}

/// A branch row (28 tall) of Branches and tags: a glyph, the name
/// (`current`: in Heading), the tip's author as an avatar and the age; a
/// press does `on_press`.
pub fn branch_row(
    name: &str,
    current: bool,
    author: &str,
    email: &str,
    age: &str,
    spoken: SharedString,
    on_press: impl Fn() + 'static,
) -> nsh_base::ButtonElement {
    let label = if current { Type::Heading.apply(text(name.to_owned())) } else { Type::Body.apply(text(name.to_owned())) };
    base_button()
        .flex_row()
        .items_center()
        .gap(zpx(12.0))
        .h(zpx(size::LIST_ROW))
        .px(zpx(8.0))
        .rounded(radius::md)
        .accessibility_label(spoken)
        .cursor_pointer()
        .on_press(on_press)
        .transition_colors()
        .duration(motion::INSTANT)
        .hover(|s| s.bg(move || theme().secondary))
        .active(|s| s.bg(move || theme().input).scale(motion::PRESS))
        .focus_visible(focus_ring)
        .child(view().text_color(move || theme().muted_foreground).flex_shrink_0().child(icon(Icon::Branch, 14.0)))
        .child(label.truncate().flex_1().min_w(px(0.0)))
        .child(avatar(author, email, 20.0, Tone::Tint))
        .child(Type::Meta.apply(text(age.to_owned())).text_right().w(zpx(80.0)).flex_shrink_0())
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
/// Made for a `list` cell too: it follows `status`.
pub fn status_mark_bound(status: impl Fn() -> Option<(Status, SharedString)> + 'static) -> View {
    let status = computed(status);
    let state = move || status.with(|s| s.as_ref().map(|s| s.0));
    view()
        .size(zpx(size::GLYPH_SM))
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
            .gap(zpx(8.0))
            .h(zpx(size::LIST_ROW))
            .pl(zpx(12.0))
            .pr(zpx(12.0))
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
            .cursor_pointer()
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
        .gap(zpx(8.0))
        .min_h(zpx(20.0))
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
    Type::Meta.apply(text(message)).pl(zpx(12.0)).pr(zpx(12.0)).py(zpx(4.0))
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

/// The sidebar's Filter field: a text field (framed in the accent only
/// while focused) filled with the sidebar's next
/// step (`sidebar-hover`), as a grey field on the repository's tinted wash
/// would read as a hole.
pub fn sidebar_field(placeholder: &'static str, value: Signal<String>) -> nsh_base::Input {
    flat_input_on(placeholder, t::sidebar_hover).value(move || value.get()).on_change(move |text: &str| value.set(text.to_owned()))
}

/// A text field's look (a grey fill, framed in the accent only while
/// focused) on an input the caller wires.
pub fn flat_input(placeholder: &'static str) -> nsh_base::Input {
    flat_input_on(placeholder, || theme().secondary)
}

/// [`flat_input`] with `fill` at rest (and for its border).
fn flat_input_on(placeholder: &'static str, fill: fn() -> AdaptiveColor) -> nsh_base::Input {
    tracks_editing(input())
        .placeholder(placeholder)
        .placeholder_color(|| color(theme().muted_foreground))
        .caret_color(|| color(theme().primary))
        .h(zpx(size::MD))
        .px(zpx(8.0))
        .text_size(zpx_text(14.0))
        .line_height(zpx_text(20.0))
        .rounded(radius::md)
        .bg(fill)
        .border_1()
        .border_color(fill)
        .transition_colors()
        .duration(motion::INSTANT)
        .focus(|s| s.border_color(move || theme().ring).bg(move || theme().background))
}

/// A checkbox and its label: a 16 pt box, `primary` with a check while on.
pub fn checkbox(label: &'static str, checked: impl Fn() -> bool + Copy + 'static, on_change: impl Fn(bool) + 'static) -> impl IntoElement {
    base_checkbox()
        .checked(checked)
        .cursor_pointer()
        .on_change(move |v: &bool| on_change(*v))
        .accessibility_label(label)
        .flex_row()
        .items_center()
        .gap(zpx(8.0))
        .self_start()
        .rounded(radius::sm)
        .focus_visible(focus_ring)
        .disabled_style(|s| s.opacity(0.35))
        .indicator_style(|s| {
            s.size(zpx(16.0))
                .items_center()
                .justify_center()
                .rounded(radius::sm)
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

/// The hue a nickname or e-mail gets, uniformly distributed across the
/// 16-hue avatar palette via FNV-1a + `SplitMix64` avalanche mixing.
pub fn hue_of(key: &str) -> usize {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for ch in key.trim().chars().flat_map(char::to_lowercase) {
        let mut buf = [0u8; 4];
        for &b in ch.encode_utf8(&mut buf).as_bytes() {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    }
    // SplitMix64 avalanche finalizer so similar names spread evenly.
    h ^= h >> 30;
    h = h.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h ^= h >> 27;
    h = h.wrapping_mul(0x94d0_49bb_1331_11eb);
    h ^= h >> 31;
    h as usize
}

/// A person's initials: two at most, upper case.
pub fn initials(name: &str) -> String {
    name.split_whitespace().filter_map(|w| w.chars().next()).take(2).collect::<String>().to_uppercase()
}

/// A person's single first character (for compact 1-char display).
pub fn first_letter(name: &str) -> String {
    name.trim().chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default()
}

/// A round badge of a person's initials, in a color of their name/e-mail.
pub fn avatar(name: &str, email: &str, size: f32, tone: Tone) -> View {
    let key = if name.trim().is_empty() { email } else { name };
    let hue = hue_of(key);
    view()
        .size(zpx(size))
        .flex_shrink_0()
        .rounded_full()
        .items_center()
        .justify_center()
        .accessibility_elements_hidden(true)
        .bg(move || if tone == Tone::Solid { t::avatar_color(hue) } else { t::avatar_tint(hue) })
        .child(
            text(initials(name))
                .text_size(zpx_text(12.0))
                .line_height(zpx_text(16.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || if tone == Tone::Solid { theme().primary_foreground } else { t::avatar_color(hue) }),
        )
}

/// [`avatar`] in a recycled list cell: its initials and hue are bound.
pub fn avatar_bound(initials: impl Fn() -> SharedString + 'static, hue: impl Fn() -> usize + 'static, size: f32, tone: Tone) -> View {
    let hue = computed(hue);
    view()
        .size(zpx(size))
        .flex_shrink_0()
        .rounded_full()
        .items_center()
        .justify_center()
        .accessibility_elements_hidden(true)
        .bg(move || if tone == Tone::Solid { t::avatar_color(hue.get()) } else { t::avatar_tint(hue.get()) })
        .child(
            text(initials)
                .text_size(zpx_text(12.0))
                .line_height(zpx_text(16.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || if tone == Tone::Solid { theme().primary_foreground } else { t::avatar_color(hue.get()) }),
        )
}

/// A rounded square of a name's first letter, filled with the colour of
/// `accent` (the repository's own, not the one shown): a repository's mark
/// in the tabs, Settings and the palette. A change of accent crosses over
/// `INSTANT`.
pub fn monogram(name: &str, accent: impl Fn() -> t::Accent + Copy + 'static, size: f32) -> View {
    let letter: String = name.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().collect()).unwrap_or_default();
    view()
        .size(zpx(size))
        .flex_shrink_0()
        .rounded(radius::md)
        .items_center()
        .justify_center()
        .accessibility_elements_hidden(true)
        .test_id(&format!("monogram-{name}"))
        .transition_colors()
        .duration(if reduce_motion() { 0.0 } else { motion::INSTANT })
        .bg(move || accent().swatch())
        .child(
            text(letter)
                .text_size(zpx_text(12.0))
                .line_height(zpx_text(16.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || accent().swatch_foreground()),
        )
}

/// What a ref chip names.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RefKind {
    Local,
    Remote,
    Tag,
    /// An entry of the stash list (`stash@{0}`), on its row in the history
    /// (docs/design/stash-graph.md): neutral, not the lane's hue, as a
    /// stash is not on any branch. It is never checked out.
    Stash,
    /// Another worktree's work in progress (docs/design/worktree-wip.md):
    /// the worktree's folder name, on its HEAD commit's lane. Never checked
    /// out.
    Worktree,
}

/// A ref chip's geometry: its padding, glyphs, the gap between them and
/// its name's widest.
mod chip {
    pub const PAD: f32 = 6.0;
    pub const GLYPH: f32 = 12.0;
    pub const GAP: f32 = 4.0;
    pub const NAME_MAX: f32 = 160.0;
    /// An outlined chip's ring ([`super::chip_outlined`]).
    pub const RING: f32 = 1.0;
}

/// A ref's name on its commit's lane: a 20 pt chip tinted with the lane's
/// hue, a 12 pt glyph in the hue, the name in `foreground`, 12 pt medium.
/// HEAD's branch is tinted twice as strong, with a check. `remote_too`
/// adds a muted cloud (its remote branch points here as well). A selected
/// row keeps its chips' lane tint. Only the name gives way when space is short,
/// down to [`size::CHIP_NAME_MIN`] (a shorter name stays whole).
pub fn ref_chip(kind: RefKind, name: &str, lane: usize, head: bool, remote_too: bool) -> View {
    chip_body(kind, name, lane, head, remote_too, || t::zf(chip::NAME_MAX), || false)
        .min_w(px(0.0))
        .max_w(percentage(1.0))
        .flex_shrink(1.0)
        .tooltip(hint(name.to_owned()))
}

/// [`ref_chip`] that also supports double-clicking to check out a branch.
pub fn ref_chip_interactive(
    kind: RefKind,
    name: &str,
    lane: usize,
    head: bool,
    remote_too: bool,
    on_double_click: impl Fn() + 'static,
) -> View {
    ref_chip(kind, name, lane, head, remote_too).cursor_pointer().on_press(move |e: &PressEvent| {
        if e.clicks == 2 {
            on_double_click();
        }
    })
}

/// [`ref_chip_interactive`] with its ref's menu (docs/design/tag-menu.md):
/// a right-click calls `on_menu` (not the row's menu), and the chip's
/// fill deepens to HEAD's strength until `ChipMenu::done` is called.
pub fn ref_chip_menu(
    kind: RefKind,
    name: &str,
    lane: usize,
    head: bool,
    remote_too: bool,
    on_double_click: impl Fn() + 'static,
    on_menu: impl Fn(ChipMenu) + 'static,
) -> View {
    let held: Signal<Option<usize>> = signal(None);
    let chip = chip_body(kind, name, lane, head, remote_too, || t::zf(chip::NAME_MAX), move || held.get().is_some())
        .min_w(px(0.0))
        .max_w(percentage(1.0))
        .flex_shrink(1.0)
        .tooltip(hint(name.to_owned()))
        .cursor_pointer()
        .on_press(move |e: &PressEvent| {
            if e.clicks == 2 {
                on_double_click();
            }
        });
    with_chip_menu(chip, Some(ChipMenus { menu_for: Rc::new(|_| true), on_menu: Rc::new(on_menu) }), kind, name.to_owned(), held, 0)
}

/// A ref chip's glyph: a check on HEAD's, else its kind's. A worktree is
/// a checked-out folder, so its chip shows the folder (0.1.54; it showed
/// the sidebar's Worktree glyph, which read as a tag's at 12 pt).
fn chip_glyph(kind: RefKind, head: bool) -> Icon {
    match kind {
        _ if head => Icon::Check,
        RefKind::Local => Icon::Branch,
        RefKind::Remote => Icon::Cloud,
        RefKind::Tag => Icon::Tag,
        RefKind::Stash => Icon::Archive,
        RefKind::Worktree => Icon::Folder,
    }
}

/// Whether a ref chip is outlined rather than filled at rest: a worktree's
/// (docs/design/worktree-wip.md §3.1, 0.1.54), so it does not read as a
/// tag. It fills with the lane tint while HEAD's or held.
fn chip_outlined(kind: RefKind) -> bool {
    kind == RefKind::Worktree
}

/// A [`ref_chip`]'s look, its name shown up to `name_max()` wide and not
/// at all at 0 (the glyph alone). While `held()` (its menu is open,
/// docs/design/tag-menu.md) its fill deepens to HEAD's strength.
fn chip_body(
    kind: RefKind,
    name: &str,
    lane: usize,
    head: bool,
    remote_too: bool,
    name_max: impl Fn() -> f32 + Copy + 'static,
    held: impl Fn() -> bool + Copy + 'static,
) -> View {
    use chip::{GAP, GLYPH, PAD, RING};
    let glyph = chip_glyph(kind, head);
    let stash = kind == RefKind::Stash;
    let outlined = chip_outlined(kind);
    view()
        .flex_row()
        .items_center()
        .gap(zpx(GAP))
        .h(zpx(size::CHIP))
        // An outlined chip's ring sits inside its box: the padding gives
        // up the ring's width, so the chip is as wide as a filled one.
        .px(zpx(if outlined { PAD - RING } else { PAD }))
        .overflow_hidden()
        .rounded(radius::sm)
        .test_id(&format!("chip-{name}"))
        .when(outlined, |v| v.border(zpx(RING)).border_color(move || t::lane(lane)))
        .bg(move || {
            if stash {
                theme().secondary
            } else if outlined && !(head || held()) {
                t::lane(lane).opacity(0.0)
            } else {
                t::lane_tint(lane, head || held())
            }
        })
        .child(icon(glyph, GLYPH).flex_shrink_0().text_color(move || if stash { theme().muted_foreground } else { t::lane(lane) }))
        .child(
            text(name.to_owned())
                .text_size(zpx_text(12.0))
                .line_height(zpx_text(16.0))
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

/// One ref of a [`ref_stack_with_menu`]: what [`ref_chip`] takes.
#[derive(Clone, Debug, PartialEq)]
pub struct RefLabel {
    pub kind: RefKind,
    pub name: String,
    pub head: bool,
    pub remote_too: bool,
}

/// Between the cards of a fanned [`ref_stack_with_menu`]'s column.
#[cfg(test)]
const FAN_GAP: f32 = 2.0;
/// Round the cards of a fanned column, inside its plate.
#[cfg(test)]
const FAN_PAD: f32 = 3.0;
/// Between a row's edge and the plate of a fanned column's cards past it.
#[cfg(test)]
const FAN_RING_CLEAR: f32 = 1.0;

#[cfg(test)]
fn fan_clear(row_h: f32) -> f32 {
    let pitched = row_h / 2.0 + size::CHIP / 2.0 + FAN_GAP;
    (row_h + FAN_RING_CLEAR + FAN_PAD - pitched).max(0.0)
}

#[cfg(test)]
fn fan_y(slot: i32, clear: f32) -> f32 {
    slot as f32 * (size::CHIP + FAN_GAP) + slot.signum() as f32 * clear
}

#[cfg(test)]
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

#[cfg(test)]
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

/// Maximum number of chips shown in an expanded [`ref_stack_with_menu`] popover.
const STACK_POPOVER_MAX: usize = 12;

/// A commit's refs when it has two or more: a compact stack of cards against
/// the column's trailing edge (with ellipsis when narrow), and a clean
/// single popover card below/above on hover (or keyboard focus) listing every
/// ref with full names and double-click checkout support. The cards open
/// their own ref's menu (docs/design/tag-menu.md):
/// a right-click on the top card or on a popover chip of a kind
/// `menu_for` accepts calls `on_menu` instead of reaching the row (the
/// commit's menu). The chip deepens while its menu is open, and the
/// popover stays shown until `ChipMenu::done` is called.
#[allow(clippy::too_many_arguments)]
pub fn ref_stack_with_menu(
    labels: &[RefLabel],
    lane: usize,
    open: impl Fn() -> bool + 'static,
    rest: impl Fn() -> bool + 'static,
    room: impl Fn() -> f32 + 'static,
    area: ElementRef,
    on_checkout: impl Fn(RefKind, String) + Clone + 'static,
    menu_for: impl Fn(RefKind) -> bool + 'static,
    on_menu: impl Fn(ChipMenu) + 'static,
) -> View {
    ref_stack_menus(
        labels,
        lane,
        open,
        rest,
        room,
        area,
        on_checkout,
        Some(ChipMenus { menu_for: Rc::new(menu_for), on_menu: Rc::new(on_menu) }),
    )
}

// The tag whose chips the `history-tag-held` scene holds.
#[cfg(debug_assertions)]
thread_local! {
    static SCENE_HELD: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Holds every chip of tag `name` as if its menu were open (the
/// `history-tag-held` scene), besides those held already.
#[cfg(debug_assertions)]
pub fn hold_tag_chip_for_scene(name: &str) {
    SCENE_HELD.with(|h| h.borrow_mut().push(name.to_owned()));
}

/// A ref chip's menu being asked for: which ref, where to open it (the
/// window's coordinates), and `done`, to call once the menu has closed
/// (the chip stays deepened, a stack's popover shown, until then).
#[derive(Clone)]
pub struct ChipMenu {
    pub kind: RefKind,
    pub name: String,
    pub at: Point<Points>,
    pub done: Rc<dyn Fn()>,
}

/// Which chips of a [`ref_stack_with_menu`] have a menu, and what opens it.
#[derive(Clone)]
struct ChipMenus {
    menu_for: Rc<dyn Fn(RefKind) -> bool>,
    on_menu: Rc<dyn Fn(ChipMenu)>,
}

/// `chip` (slot `slot` of a stack) with its ref's menu on a right-click,
/// when `menus` gives its kind one; `held` names the slot whose menu is
/// open.
fn with_chip_menu(chip: View, menus: Option<ChipMenus>, kind: RefKind, name: String, held: Signal<Option<usize>>, slot: usize) -> View {
    match menus {
        // The fill deepens in INSTANT as the menu opens and eases back as
        // it closes (instant under reduced motion: a colour change only).
        Some(m) if (m.menu_for)(kind) => {
            // The `history-tag-held` scene (src/shell/scene.rs) holds a tag's
            // chip as if its menu were open, with no native menu.
            #[cfg(debug_assertions)]
            if kind == RefKind::Tag && SCENE_HELD.with(|h| h.borrow().contains(&name)) {
                untracked(|| held.set(Some(slot)));
            }
            chip.transition_colors().duration(if reduce_motion() { 0.0 } else { motion::INSTANT }).ease_out().on_context_menu(
                move |e: &ContextMenuEvent| {
                    held.set(Some(slot));
                    (m.on_menu)(ChipMenu {
                        kind,
                        name: name.clone(),
                        at: e.page_position,
                        done: Rc::new(move || {
                            // The chip may be gone (its row scrolled away) by now.
                            if untracked(|| held.try_get()) == Some(Some(slot)) {
                                held.try_set(None);
                            }
                        }),
                    });
                },
            )
        }
        _ => chip,
    }
}

#[allow(clippy::too_many_arguments)]
fn ref_stack_menus(
    labels: &[RefLabel],
    lane: usize,
    open: impl Fn() -> bool + 'static,
    rest: impl Fn() -> bool + 'static,
    room: impl Fn() -> f32 + 'static,
    area: ElementRef,
    on_checkout: impl Fn(RefKind, String) + Clone + 'static,
    on_menu: Option<ChipMenus>,
) -> View {
    let n = labels.len();
    let behind = n.saturating_sub(1).min(size::STACK_LAYERS - 1);
    let more = n.saturating_sub(1);
    let edge = size::STACK_EDGE;
    let me = element_ref();

    let stack_hovered = signal(false);
    let popover_hovered = signal(false);
    let rest = computed(rest);
    let room = computed(move || room().max(0.0));
    // The slot whose menu is open (0 the top card, else a popover row's
    // index + 1): it keeps the popover up until the menu closes.
    let held: Signal<Option<usize>> = signal(None);
    let want_open =
        computed(move || (stack_hovered.get() || popover_hovered.get() || open() || held.get().is_some_and(|i| i > 0)) && rest.get());

    // Keep the popover open briefly while the pointer moves from the stack to
    // the popover, and only open when the row is wholly inside the list viewport.
    let shown = signal(false);
    let close_gen = stored(0_u64);
    effect(move || {
        let on = want_open.get();
        let seq = close_gen.with(|g| {
            *g += 1;
            *g
        });
        if on {
            spawn(async move {
                let stack = me.measure().await;
                let viewport = area.measure().await;
                if !close_gen.try_with(|g| *g == seq).unwrap_or(false) {
                    return;
                }
                let inside = stack.zip(viewport).is_none_or(|(s, l)| {
                    let (top, bottom) = (l.page.y.0, l.page.y.0 + l.frame.size.height.0);
                    s.page.y.0 >= top - 0.5 && s.page.y.0 + s.frame.size.height.0 <= bottom + 0.5
                });
                if inside {
                    shown.set(true);
                }
            });
        } else if !untracked(|| rest.get()) {
            shown.set(false);
        } else {
            set_timeout(Duration::from_millis(120), move || {
                if close_gen.try_with(|g| *g == seq).unwrap_or(false) && !want_open.get_untracked() {
                    shown.set(false);
                }
            });
        }
    });

    let lift = behind as f32 * edge / 2.0;
    let inset = size::STACK_INSET;
    let edge_strip = |k: usize| {
        let k32 = k as f32;
        view()
            .absolute()
            .top(zpx(size::CHIP + (k32 - 1.0) * edge + 1.0))
            .h(zpx(edge - 1.0))
            .left(zpx(k32 * inset))
            .right(zpx(k32 * inset))
            .rounded_b(radius::sm)
            .bg(move || t::stack_edge(lane, k))
    };

    let top = &labels[0];
    let top_kind = top.kind;
    let top_name = top.name.clone();
    let top_head = top.head;
    let top_checkout = on_checkout.clone();
    let mut top_card =
        chip_body(top.kind, &top.name, lane, top.head, top.remote_too, || t::zf(chip::NAME_MAX), move || held.get() == Some(0))
            .min_w(px(0.0))
            .max_w(percentage(1.0))
            .flex_shrink(1.0)
            .cursor_pointer()
            .on_press({
                let top_name = top_name.clone();
                move |e: &PressEvent| {
                    if e.clicks == 2 && !top_head && matches!(top_kind, RefKind::Local | RefKind::Remote) {
                        top_checkout(top_kind, top_name.clone());
                    }
                }
            });
    top_card = with_chip_menu(top_card, on_menu.clone(), top_kind, top_name, held, 0);
    if more > 0 {
        top_card = top_card.child(
            text(format!("+{more}"))
                .text_size(zpx_text(12.0))
                .line_height(zpx_text(16.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || theme().muted_foreground)
                .flex_shrink_0(),
        );
    }

    let stack = view()
        .relative()
        .flex_row()
        .items_center()
        .flex_shrink(1.0)
        .min_w(px(0.0))
        .max_w(percentage(1.0))
        .mb(zpx(2.0 * lift))
        .children((1..=behind).map(edge_strip))
        .child(top_card);

    let collapsed = view().flex_row().items_center().justify_end().w(percentage(1.0)).h(percentage(1.0)).overflow_hidden().child(stack);

    let id = format!("refs-{}", labels[0].name);
    let labels_rc: std::rc::Rc<[RefLabel]> = labels.into();
    let popover_checkout = on_checkout;
    let popover_menu = on_menu.clone();

    let popover = move || {
        let arrive = if reduce_motion() {
            motion()
        } else {
            motion().entering(motion::enter(
                motion::FAST,
                Easing::EaseOut,
                &[(MotionChannel::Opacity, 0.0), (MotionChannel::TranslateY, -t::zf(3.0))],
            ))
        };
        let shown_count = labels_rc.len().min(STACK_POPOVER_MAX);
        let extra = labels_rc.len().saturating_sub(shown_count);
        let mut rows = Vec::with_capacity(shown_count + usize::from(extra > 0));
        for (i, l) in labels_rc.iter().take(shown_count).enumerate() {
            let kind = l.kind;
            let name = l.name.clone();
            let head = l.head;
            let remote_too = l.remote_too;
            let cb = popover_checkout.clone();
            let chip = chip_body(
                kind,
                &l.name,
                lane,
                head,
                remote_too,
                move || {
                    let bare = 2.0 * chip::PAD + chip::GLYPH + chip::GAP + if remote_too { chip::GAP + chip::GLYPH } else { 0.0 };
                    (room.get() - t::zf(14.0) - t::zf(bare)).max(t::zf(32.0))
                },
                move || held.get() == Some(i + 1),
            )
            .max_w(percentage(1.0))
            .tooltip(hint(l.name.clone()))
            .cursor_pointer()
            .on_press({
                let name = name.clone();
                move |e: &PressEvent| {
                    if e.clicks == 2 && !head && matches!(kind, RefKind::Local | RefKind::Remote) {
                        cb(kind, name.clone());
                    }
                }
            });
            let chip = with_chip_menu(chip, popover_menu.clone(), kind, name, held, i + 1);
            rows.push(chip);
        }
        if extra > 0 {
            rows.push(
                view()
                    .flex_row()
                    .items_center()
                    .h(zpx(size::CHIP))
                    .px(zpx(chip::PAD))
                    .child(Type::Meta.apply(text(format!("+{extra} more")))),
            );
        }
        overlay().anchor(&me).placement(Placement::Bottom).align(Align::Start).offset(zpx(2.0)).margin(zpx(8.0)).child(
            view()
                .items_start()
                .max_w(move || px(room.get().max(t::zf(120.0))))
                .p(zpx(6.0))
                .gap(zpx(4.0))
                .rounded(radius::md)
                .bg(move || theme().popover)
                .border_1()
                .border_color(move || theme().border)
                .bind_motion(&arrive)
                .test_id("ref-fan")
                .on_mouse_enter(move |_: &MouseEvent| popover_hovered.set(true))
                .on_mouse_leave(move |_: &MouseEvent| popover_hovered.set(false))
                .children(rows),
        )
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
        .on_mouse_enter(move |_: &MouseEvent| stack_hovered.set(true))
        .on_mouse_leave(move |_: &MouseEvent| stack_hovered.set(false))
        .child(collapsed)
        .child(when(move || shown.get(), popover))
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
pub fn skeleton_bar(width: impl IntoReactive<Length>) -> View {
    view().w(width).h(zpx(10.0)).flex_shrink_0().rounded(radius::sm).bg(t::skeleton)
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
        .gap(zpx(8.0))
        .role(AccessibilityRole::Group)
        .label(spoken)
        .child(Type::Eyebrow.apply(text(side.to_uppercase())))
        .child(
            view()
                .flex_1()
                .min_h(px(0.0))
                .p(zpx(16.0))
                .items_center()
                .justify_center()
                .rounded(radius::md)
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
        .px(zpx(16.0))
        .child(view().flex_grow(1.0))
        .child(ty.apply(text(title)).text_center())
        .child(Type::Meta.apply(text(hint)).text_center().mt(zpx(8.0)))
        .child(action.map(|a| view().mt(zpx(24.0)).child(a)))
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
        .child(view().mt(zpx(32.0)).gap(zpx(24.0)).children(settings))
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
    // A row's top at the window's zoom (tracked): the rows and the gap
    // between them are each on the half point, so the fill is too.
    let row_y = |i: usize| i as f32 * (t::zf(PAGE_ROW_H) + t::zf(PAGE_ROW_GAP));
    let y = animated_value(untracked(|| row_y(untracked(selected))));
    let last = stored(untracked(selected));
    effect(move || {
        let at = selected();
        let to = row_y(at);
        // A new page slides; a new zoom moves the fill at once with the rows.
        if reduce_motion() || last.replace(at) == at {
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
        .h(zpx(PAGE_ROW_H))
        .rounded(radius::md)
        .bg(t::rail_selection)
        .accessibility_elements_hidden(true)
        .bind_translate_y(&y);
    let rows = pages.into_iter().enumerate().map(move |(i, (glyph, name))| {
        let chosen = move || selected() == i;
        let me = refs[i];
        view()
            .element_ref(&me)
            .cursor_pointer()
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
            .gap(zpx(8.0))
            .h(zpx(PAGE_ROW_H))
            .px(zpx(8.0))
            .rounded(radius::md)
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
    view().role(AccessibilityRole::Tablist).label(label).relative().gap(zpx(PAGE_ROW_GAP)).child(fill).children(rows.collect::<Vec<_>>())
}

/// One tab of [`sidebar_tabs`]: its glyph, its spoken name and its hint.
pub type SidebarTabSpec = (Icon, Rc<dyn Fn() -> SharedString>, Rc<dyn Fn() -> SharedString>);

/// The sidebar's tab strip (docs/design/sidebar-tabs.md): a row of icon-only
/// tabs, `size::SM` squares 2 pt apart, one Tab stop (the chosen tab) whose
/// ← and → move and choose, stopping at either end (Home and End go to the
/// first and the last). One `sidebar-accent` fill slides to the chosen tab
/// (at once under reduced motion); a hovered tab washes `sidebar-hover`,
/// the chosen one adds nothing over the slide. Each change of `at` gives the
/// chosen tab the keyboard.
pub fn sidebar_tabs(
    label: &'static str,
    tabs: Vec<SidebarTabSpec>,
    selected: impl Fn() -> usize + Copy + 'static,
    on_change: impl Fn(usize) + Copy + 'static,
    at: Option<Signal<u64>>,
) -> View {
    let count = tabs.len();
    let refs: Vec<ElementRef> = tabs.iter().map(|_| element_ref()).collect();
    // A focus asked for before the tabs are laid out waits for them.
    let laid = stored(vec![false; count]);
    let pending = stored(false);
    if let Some(at) = at {
        let refs = refs.clone();
        // Each change gives the chosen tab the keyboard, not the first value:
        // a window opens with the keyboard where it was.
        let first = stored(true);
        effect(move || {
            at.get();
            if first.replace(false) {
                return;
            }
            let i = untracked(selected);
            if laid.with(|l| l.get(i).copied().unwrap_or(false)) {
                refs[i].focus();
            } else {
                pending.replace(true);
            }
        });
    }
    let focused = signal(false);
    let strip = element_ref();
    strip.on_focus_in(move || focused.set(true));
    strip.on_focus_out(move || focused.set(false));
    {
        let refs = refs.clone();
        effect(move || {
            if !focused.get() {
                return;
            }
            for (key, step) in [("right", Some(1_isize)), ("left", Some(-1)), ("home", None), ("end", None)] {
                let refs = refs.clone();
                on_key_with(key, KeyOptions { for_focus: true, ..KeyOptions::default() }, move |_| {
                    let next = match (key, step) {
                        ("home", _) => 0,
                        ("end", _) => count - 1,
                        (_, Some(by)) => untracked(selected).saturating_add_signed(by).min(count - 1),
                        _ => return,
                    };
                    on_change(next);
                    refs[next].focus();
                });
            }
        });
    }
    // A tab's left at the window's zoom (tracked): the cells and the gap are
    // each on the half point, so the fill is too.
    let x_of = |i: usize| i as f32 * (t::zf(size::SM) + t::zf(t::SIDEBAR_TAB_GAP));
    let x = animated_value(untracked(|| x_of(untracked(selected))));
    let last = stored(untracked(selected));
    effect(move || {
        let i = selected();
        let to = x_of(i);
        // A new tab slides; a new zoom moves the fill at once with the cells.
        if reduce_motion() || last.replace(i) == i {
            x.set(to);
        } else {
            x.timing(to, motion::BASE, Easing::EaseInOut);
        }
    });
    let fill = view()
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .size(zpx(size::SM))
        .rounded(radius::md)
        .bg(move || theme().sidebar_accent)
        .accessibility_elements_hidden(true)
        .test_id("sidebar-tab-fill")
        .bind_translate_x(&x);
    let cells = tabs.into_iter().enumerate().map(move |(i, (glyph, name, hint))| {
        let chosen = move || selected() == i;
        let me = refs[i];
        let cell = base_button()
            .element_ref(&me)
            .cursor_pointer()
            .on_press(move || on_change(i))
            .role(AccessibilityRole::Tab)
            .accessibility_label(move || Some(name()))
            .selected(chosen)
            .focusable(chosen)
            .on_layout(move |b: &Bounds<Points>| {
                let shown = b.size.width.0 > 0.0;
                laid.with(|l| {
                    if let Some(slot) = l.get_mut(i) {
                        *slot = shown;
                    }
                });
                if shown && untracked(selected) == i && pending.replace(false) {
                    me.focus();
                }
            })
            .items_center()
            .justify_center()
            .size(zpx(size::SM))
            .flex_shrink_0()
            .rounded(radius::md)
            .transition_colors()
            .duration(if reduce_motion() { 0.0 } else { motion::INSTANT })
            .text_color(move || if chosen() { theme().foreground } else { theme().muted_foreground })
            // The chosen tab's background is the sliding fill: its hover
            // wash is none, so a pointer left on it keeps the slide in sight.
            .hover(move |h| {
                h.text_color(move || theme().foreground)
                    .bg(move || if chosen() { t::sidebar_hover().opacity(0.0) } else { t::sidebar_hover() })
            })
            .active(move |a| a.bg(move || if chosen() { t::sidebar_hover().opacity(0.0) } else { theme().sidebar_accent }))
            .focus_visible(focus_ring)
            .child(icon(glyph, size::GLYPH_SM));
        with_hint_bound(cell, move || hint())
    });
    view()
        .element_ref(&strip)
        .role(AccessibilityRole::Tablist)
        .label(label)
        .relative()
        .flex_row()
        .gap(zpx(t::SIDEBAR_TAB_GAP))
        .flex_shrink_0()
        .child(fill)
        .children(cells.collect::<Vec<_>>())
}

/// One setting: its name (Heading), an optional description (Meta) 4
/// under it, then the control 8 under that. All on the column's spine.
pub fn setting(label: &'static str, description: Option<&'static str>, control: impl IntoElement) -> View {
    view()
        .gap(zpx(8.0))
        .child(view().gap(zpx(4.0)).child(Type::Heading.apply(text(label))).child(description.map(|d| Type::Meta.apply(text(d)))))
        .child(control)
}

/// [`setting`] whose description follows `description` (it names keys the
/// user can change).
pub fn setting_bound(label: &'static str, description: impl Fn() -> SharedString + 'static, control: impl IntoElement) -> View {
    view()
        .gap(zpx(8.0))
        .child(view().gap(zpx(4.0)).child(Type::Heading.apply(text(label))).child(Type::Meta.apply(text(description))))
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
    // The zoom stepped: the segments' frames change with it, so the fill is
    // set to its new frame while they settle, not glided between two scales.
    let settle = stored(false);
    effect(move || {
        t::z();
        settle.replace(true);
        set_timeout(Duration::from_millis(100), move || {
            settle.replace(false);
        });
    });
    effect(move || {
        let at = selected();
        let Some((to, width)) = frames.with(|f| f.get(at).copied()) else { return };
        if width <= 0.0 {
            return;
        }
        if reduce_motion() || !placed.replace(true) || settle.with(|s| *s) {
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
        .h(zpx(size::MD))
        .w(width)
        .rounded(radius::md)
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
            .cursor_pointer()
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
            .gap(zpx(6.0))
            .h(zpx(size::MD))
            .px(zpx(12.0))
            .rounded(radius::md)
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
            .child(text(caption).text_size(zpx_text(14.0)).line_height(zpx_text(20.0)))
    });
    view()
        .role(AccessibilityRole::Radiogroup)
        .label(label)
        .relative()
        .flex_row()
        .self_start()
        .gap(zpx(2.0))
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
        .cursor_pointer()
        .on_change(move |_: &bool| on_choose())
        .accessibility_label(accent.name())
        .hit_slop(EdgeInsets::all(px(4.0)))
        .size(zpx(20.0))
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(move || accent.swatch())
        .outline_offset(px(t::zf(2.0)))
        .transition_colors()
        .duration(motion::INSTANT)
        .hover(|s| s.outline(px(t::zf(2.0))).outline_color(move || theme().input))
        .active(|s| s.scale(0.9))
        .focus_visible(|s| s.outline(px(t::zf(2.0))).outline_offset(px(t::zf(2.0))).outline_color(move || theme().ring))
        .disabled_style(|s| s.opacity(0.35))
        .child(icon(Icon::Check, 12.0).text_color(move || accent.swatch_foreground()).bind_motion(&check))
}

/// The first radio of a repository's accent group: Auto, the colour its name
/// gives (`resolved`), docs/design/repo-accent-and-sidebar-width.md §3.3. A
/// 20 pt pill, a disc of `resolved` and "Auto" on `secondary`; chosen, it is
/// filled with `resolved`, its label in the colour for it, a check
/// growing in where the disc was (so the choice is not shown by colour
/// alone). Named "Auto, Violet".
pub fn swatch_auto(
    resolved: t::Accent,
    test_id: &str,
    selected: impl Fn() -> bool + Copy + 'static,
    on_choose: impl Fn() + 'static,
) -> impl IntoElement {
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
        .cursor_pointer()
        .on_change(move |_: &bool| on_choose())
        .accessibility_label(format!("Auto, {}", resolved.name()))
        .test_id(test_id)
        .hit_slop(EdgeInsets::all(px(4.0)))
        .h(zpx(20.0))
        .px(zpx(8.0))
        .flex_row()
        .items_center()
        .gap(zpx(6.0))
        .rounded_full()
        .text_color(move || if selected() { resolved.swatch_foreground() } else { theme().muted_foreground })
        .bg(move || if selected() { resolved.swatch() } else { theme().secondary })
        .outline_offset(px(t::zf(2.0)))
        .transition_colors()
        .duration(motion::INSTANT)
        .hover(|s| {
            s.outline(px(t::zf(2.0)))
                .outline_color(move || theme().input)
                .text_color(move || if selected() { resolved.swatch_foreground() } else { theme().foreground })
        })
        .active(|s| s.scale(motion::PRESS))
        .focus_visible(|s| s.outline(px(t::zf(2.0))).outline_offset(px(t::zf(2.0))).outline_color(move || theme().ring))
        .disabled_style(|s| s.opacity(0.35))
        .child(
            view()
                .relative()
                .size(zpx(12.0))
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .child(view().size(zpx(10.0)).rounded_full().bg(move || resolved.swatch()).style_when(selected, Styled::hidden))
                .child(
                    view()
                        .absolute()
                        .top(px(0.0))
                        .left(px(0.0))
                        .child(icon(Icon::Check, 12.0).text_color(move || resolved.swatch_foreground()).bind_motion(&check)),
                ),
        )
        .child(
            text("Auto")
                .text_size(zpx_text(12.0))
                .line_height(zpx_text(16.0))
                .font_weight(FontWeight::MEDIUM)
                .accessibility_elements_hidden(true),
        )
}

/// The last swatch of a repository's accent row, after the radio group
/// (docs/design/repo-accent-and-sidebar-width.md §3.8): a colour of the
/// user's own. A 20 pt disc: with none set, `secondary` with a plus in
/// `muted_foreground`; with one set (`picked`), that colour's derived base
/// with a check, the row's choice. Pressing it (or Return, Space) opens a
/// popover under it with the colour picker ([`colour_card`]), seeded with
/// `picked` or else `seed` (the colour the repository shows now); each
/// change of colour goes to `on_pick` as it happens, so the app recolours
/// live. Escape or a press outside closes it, the keyboard back on the
/// swatch. Screen readers hear a button "Custom colour" whose value is the
/// colour set, if any. `open` is whether the popover is open, which the
/// popover keeps (a scene sets it for its shot).
pub fn swatch_custom(
    test_id: &str,
    picked: impl Fn() -> Option<[u8; 3]> + Copy + 'static,
    seed: impl Fn() -> [u8; 3] + Copy + 'static,
    on_pick: impl Fn([u8; 3]) + 'static,
    open: Signal<bool>,
) -> impl IntoElement {
    let fill = move || picked().map_or_else(|| theme().secondary, |c| t::Accent::Custom(c).swatch());
    let ink = move || picked().map_or_else(|| theme().muted_foreground, |c| t::Accent::Custom(c).swatch_foreground());
    let trigger = view()
        .focusable(true)
        .accessible(true)
        .role(AccessibilityRole::Button)
        .label("Custom colour")
        .accessibility_value(move || {
            picked().map(|c| nsh_core::AccessibilityValue {
                text: Some(t::Accent::Custom(c).saved().into()),
                ..nsh_core::AccessibilityValue::default()
            })
        })
        .test_id(test_id)
        .cursor_pointer()
        .hit_slop(EdgeInsets::all(px(4.0)))
        .size(zpx(20.0))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(fill)
        .text_color(ink)
        .outline_offset(px(t::zf(2.0)))
        .transition_colors()
        .duration(motion::INSTANT)
        .hover(|s| s.outline(px(t::zf(2.0))).outline_color(move || theme().input))
        .active(|s| s.scale(0.9))
        .focus_visible(|s| s.outline(px(t::zf(2.0))).outline_offset(px(t::zf(2.0))).outline_color(move || theme().ring))
        .child(icon_bound(move || if picked().is_some() { Icon::Check } else { Icon::Plus }, 12.0));
    let field = element_ref();
    nsh_base::popover()
        .open(move || Some(open.get()))
        .on_open_change(move |e: &nsh_base::PopoverEvent| {
            if let nsh_base::PopoverEvent::OpenChange(now, _) = e {
                open.set(*now);
            }
        })
        .placement(Placement::Bottom)
        .align(Align::Start)
        .offset(zpx(8.0))
        .margin(zpx(8.0))
        .on_open(move || field.focus())
        .trigger(trigger)
        .child(colour_card(move || picked().unwrap_or_else(seed), on_pick, field))
}

/// The custom colour popover's card: `popover` with the 1 pt `border` and
/// `radius-lg`, 12 inside, 224 wide; a saturation and brightness area
/// (200 × 140) over a hue slider, then the colour as hex in a flat field
/// (`field`: the keyboard goes there as the popover opens; Return or
/// leaving it applies what was typed) beside an eyedropper (hidden where
/// the platform has none). `value` is the colour shown; each change goes
/// to `on_pick`.
pub fn colour_card(value: impl Fn() -> [u8; 3] + Copy + 'static, on_pick: impl Fn([u8; 3]) + 'static, field: ElementRef) -> View {
    let hsla = |c: [u8; 3]| Hsla::from(rgb((u32::from(c[0]) << 16) | (u32::from(c[1]) << 8) | u32::from(c[2])));
    let channels = |h: Hsla| {
        let c = h.to_rgb();
        [c.r, c.g, c.b].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
    };
    let thumb =
        |s: StyleRefinement| s.size(zpx(14.0)).rounded_full().border_2().border_color(|| AdaptiveColor::from(Hsla::from(rgb(0x00ff_ffff))));
    let picker = nsh_base::color_picker()
        .value(move || Some(hsla(value())))
        .on_change(move |e: &nsh_base::ColorPickerEvent| {
            let (nsh_base::ColorPickerEvent::Change(colour, _) | nsh_base::ColorPickerEvent::ChangeEnd(colour, _)) = e;
            on_pick(channels(*colour));
        })
        .flex_col()
        .gap(zpx(10.0))
        .child(
            nsh_base::color_area()
                .accessibility_label("Saturation and brightness")
                .w(zpx(200.0))
                .h(zpx(140.0))
                .panel_style(|s| s.rounded(radius::md))
                .thumb_style(thumb),
        )
        .child(
            nsh_base::color_slider()
                .color_space(nsh_base::ColorSpace::Hsb)
                .channel(nsh_base::ColorChannel::Hue)
                .accessibility_label("Hue")
                .w(zpx(200.0))
                .h(zpx(16.0))
                .justify_center()
                .px(zpx(7.0))
                .track_style(|s| s.h(zpx(10.0)).rounded_full())
                .thumb_style(thumb),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(zpx(8.0))
                .child(
                    nsh_base::color_field()
                        .accessibility_label("Hex colour")
                        .element_ref(&field)
                        .test_id("custom-colour-hex")
                        .flex_1()
                        .min_w(px(0.0))
                        .h(zpx(size::MD))
                        .px(zpx(8.0))
                        .text_size(zpx_text(14.0))
                        .line_height(zpx_text(20.0))
                        .font_family(move || theme().font_mono.clone().unwrap_or_else(|| "Menlo".into()))
                        .text_color(move || theme().foreground)
                        .rounded(radius::md)
                        .bg(move || theme().secondary)
                        .border_1()
                        .border_color(move || theme().secondary)
                        .focus(|s| s.border_color(move || theme().ring).bg(move || theme().background)),
                )
                .child(
                    nsh_base::color_eye_dropper()
                        .accessibility_label("Pick a colour on the screen")
                        .size(zpx(size::MD))
                        .flex_shrink_0()
                        .items_center()
                        .justify_center()
                        .rounded(radius::md)
                        .cursor_pointer()
                        .text_color(move || theme().muted_foreground)
                        .hover(|s| s.bg(move || theme().secondary).text_color(move || theme().foreground))
                        .focus_visible(focus_ring)
                        .disabled_style(Styled::hidden)
                        .child(icon(Icon::Eyedropper, 16.0)),
                ),
        );
    view()
        .w(zpx(224.0))
        .p(zpx(12.0))
        .rounded(radius::lg)
        .border_1()
        .border_color(move || theme().border)
        .bg(move || theme().popover)
        .role(AccessibilityRole::Dialog)
        .label("Custom colour")
        .child(picker)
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
        .cursor_pointer()
        .on_change(move |v: &bool| on_change(*v))
        .accessibility_label(label)
        .flex_row()
        .items_start()
        .gap(zpx(12.0))
        .self_start()
        .rounded(radius::sm)
        .focus_visible(|s| s.outline(px(t::zf(2.0))).outline_offset(px(t::zf(2.0))).outline_color(move || theme().ring))
        .disabled_style(|s| s.opacity(0.35))
        .track_style(|s| {
            s.w(zpx(28.0))
                .h(zpx(16.0))
                .mt(zpx(2.0))
                .p(zpx(2.0))
                .flex_shrink_0()
                .rounded_full()
                .bg(move || theme().input)
                .transition_colors()
                .duration(motion::FAST)
                .checked(|s| s.bg(move || theme().primary))
        })
        .thumb_style(|s| {
            s.size(zpx(12.0))
                .rounded_full()
                .bg(move || theme().muted_foreground)
                .transition_transform()
                .duration(if reduce_motion() { 0.0 } else { motion::FAST })
                .checked(|s| s.bg(move || theme().primary_foreground).translate_x(zpx(12.0)))
        })
        .child(view().gap(zpx(4.0)).child(Type::Heading.apply(text(label))).child(description.map(|d| Type::Meta.apply(text(d)))))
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
        .cursor_pointer()
        .on_change(move |_: &bool| on_choose())
        .accessibility_label(label)
        .group()
        .flex_row()
        .items_start()
        .gap(zpx(8.0))
        .self_start()
        .rounded(radius::sm)
        .focus_visible(|s| s.outline(px(t::zf(2.0))).outline_offset(px(t::zf(2.0))).outline_color(move || theme().ring))
        .disabled_style(|s| s.opacity(0.35))
        .child(
            view()
                .size(zpx(16.0))
                .mt(zpx(2.0))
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
                .child(view().size(zpx(6.0)).rounded_full().bg(move || theme().primary_foreground).bind_scale(&dot)),
        )
        .child(view().gap(zpx(4.0)).child(Type::Body.apply(text(label))).child(Type::Meta.apply(text(description))))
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
        .cursor_pointer()
        .on_press(move || {
            drop(set_clipboard_text(command));
            copied.set(true);
            set_timeout(Duration::from_millis(1500), move || copied.set(false));
        })
        .child(
            view()
                .relative()
                .size(zpx(size::GLYPH_SM))
                .child(view().absolute().child(glyph(Icon::Copy, false)))
                .child(view().absolute().child(glyph(Icon::Check, true))),
        );
    view()
        .flex_row()
        .items_center()
        .gap(zpx(4.0))
        .self_start()
        .h(zpx(size::MD))
        .pl(zpx(8.0))
        .pr(zpx(2.0))
        .rounded(radius::md)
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
pub fn fold_toggle(
    collapsed: impl Fn() -> bool + Copy + 'static,
    shortcut: impl Fn() -> Option<String> + 'static,
    on_press: impl Fn() + 'static,
) -> View {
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
    view()
        .tooltip(hint_bound(move || {
            SharedString::from(match shortcut() {
                Some(key) => format!("{} ({key})", label()),
                None => label().to_string(),
            })
        }))
        .child(
            icon_frame(SharedString::default(), IconSize::Sm)
                .accessibility_label(move || Some(label()))
                .cursor_pointer()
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
    hint: impl Fn() -> SharedString + 'static,
    selected: impl Fn() -> bool + Copy + 'static,
    fold: RailFold,
    at: ElementRef,
    on_press: impl Fn() + 'static,
) -> View {
    view().tooltip(hint_if(hint, move || fold.narrow.get())).child(rail_row(glyph, label, selected, fold, on_press).element_ref(&at))
}

fn rail_row(
    glyph: Icon,
    label: &'static str,
    selected: impl Fn() -> bool + Copy + 'static,
    fold: RailFold,
    on_press: impl Fn() + 'static,
) -> nsh_base::ButtonElement {
    base_button()
        .cursor_pointer()
        .on_press(on_press)
        .accessibility_label(label)
        .selected(selected)
        .flex_row()
        .items_center()
        .gap(zpx(8.0))
        .h(zpx(36.0))
        .mx(zpx(8.0))
        .px(zpx(8.0))
        .rounded(radius::md)
        .text_color(t::rail_muted)
        .transition_colors()
        .duration(motion::FAST)
        .hover(|s| s.bg(t::rail_hover).text_color(move || theme().foreground))
        // The rail is in the shown repository's hue: hover and press take
        // its own deeper step, not the neutral `secondary`.
        .active(|s| s.bg(t::rail_hover))
        .style_with(move |s| if selected() { s.bg(t::rail_selection).text_color(move || theme().foreground) } else { s })
        .focus_visible(focus_ring)
        .child(
            view()
                .size(zpx(size::SM))
                .items_center()
                .justify_center()
                .rounded(radius::md)
                // In the strip's hue (docs/design/rail.md §3): a step deeper
                // than the strip, the glyph in the accent itself.
                .bg(t::rail_hover)
                .text_color(move || theme().primary)
                // Eases into the next repository's hue with the rail.
                .transition_colors()
                .duration(if reduce_motion() { 0.0 } else { motion::RECOLOUR })
                .ease_in_out()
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
        .gap(zpx(8.0))
        .min_h(zpx(44.0))
        .label(format!("{name}, {url}"))
        .child(
            view()
                .size(zpx(size::SM))
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .rounded(radius::md)
                .bg(move || theme().secondary)
                .text_color(move || theme().muted_foreground)
                .accessibility_elements_hidden(true)
                .child(icon(Icon::Cloud, size::GLYPH_SM)),
        )
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap(zpx(2.0))
                .child(Type::Body.apply(text(name.to_owned())).truncate())
                .child(view().tooltip(hint(url.to_owned())).child(Type::Mono.apply(text(url.to_owned())).truncate().selectable(true))),
        )
        .child(view().flex_row().items_center().gap(zpx(4.0)).flex_shrink_0().children(actions))
}

/// An open repository in Settings: its monogram, name (Body) and path
/// (Mono, `~` for home, truncating at its end), and `actions` at the end,
/// always shown. Not pressable itself.
pub fn repository_row(
    name: &str,
    path: &std::path::Path,
    accent: impl Fn() -> t::Accent + Copy + 'static,
    actions: Vec<nsh_base::ButtonElement>,
) -> View {
    let full = path.display().to_string();
    view()
        .flex_row()
        .items_center()
        .gap(zpx(8.0))
        .min_h(zpx(44.0))
        .label(format!("{name}, {full}"))
        .child(monogram(name, accent, size::SM))
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap(zpx(2.0))
                .child(Type::Body.apply(text(name.to_owned())).truncate())
                .child(view().tooltip(hint(full)).child(Type::Mono.apply(text(tilde(path))).truncate().selectable(true))),
        )
        .child(view().flex_row().items_center().gap(zpx(4.0)).flex_shrink_0().children(actions))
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
    /// A repository's mark: its name and its accent.
    Monogram(String, t::Accent),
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
        PaletteGlyph::Monogram(name, accent) => monogram(&name, move || accent, 16.0).into_element(),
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
        .h(zpx(t::ROW_H))
        .px(zpx(10.0))
        .rounded(radius::sm)
        .transition_colors()
        .duration(if reduced { 0.0 } else { motion::INSTANT })
        .ease_out()
        .bg(move || if highlighted.get() && !disabled { t::selection() } else { t::selection().opacity(0.0) })
        .group_active(|s| s.bg(move || theme().secondary))
        .opacity(if disabled { 0.6 } else { 1.0 })
        .accessibility_elements_hidden(true)
        .child(view().size(zpx(16.0)).flex_shrink_0().items_center().justify_center().child(glyph_view))
        .child(view().w(zpx(12.0)).flex_shrink_0())
        .child(
            view().flex_row().items_baseline().flex_1().min_w(px(0.0)).child(label_view).child(
                view()
                    .flex_row()
                    .items_baseline()
                    .gap(zpx(4.0))
                    .ml(zpx(8.0))
                    .flex_shrink(1000.0)
                    .min_w(px(0.0))
                    .overflow_hidden()
                    .child(Type::Mono.apply(text(sha)).flex_shrink_0().style_when(move || sha().is_empty(), Styled::hidden))
                    .child(Type::Meta.apply(text(detail)).truncate().flex_shrink(1.0).min_w(px(0.0))),
            ),
        )
        .child(Type::Meta.apply(text(trailing)).tabular_nums().flex_shrink_0().ml(zpx(8.0)))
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
        .search_bar_style(|s| s.flex_row().items_center().h(zpx(t::PALETTE_FIELD_H)).flex_shrink_0().px(zpx(16.0)).gap(zpx(12.0)))
        .search_prefix(icon(Icon::Search, 16.0).text_color(move || theme().muted_foreground))
        .search_style(|s| {
            Type::Title
                .apply(s)
                .flex_1()
                .min_w(px(0.0))
                .h(zpx(t::PALETTE_FIELD_H))
                .text_color(move || theme().foreground)
                .bg(move || theme().popover.opacity(0.0))
                .border(px(0.0))
        })
        .list_style(|s| s.pb(zpx(6.0)))
        .item_style(|s| s.mx(zpx(6.0)).flex_row().group())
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
                        .h(zpx(size::LIST_ROW))
                        .pt(zpx(4.0))
                        .px(zpx(16.0))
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
        .rounded(radius::lg)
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
        .search_bar_style(|s| s.flex_row().items_center().h(zpx(t::RECENTS_FIELD_H)).flex_shrink_0().px(zpx(16.0)).gap(zpx(10.0)))
        .search_prefix(icon(Icon::Search, size::GLYPH_SM).text_color(move || theme().muted_foreground))
        .search_style(|s| {
            Type::Body
                .apply(s)
                .flex_1()
                .min_w(px(0.0))
                .h(zpx(t::RECENTS_FIELD_H))
                .text_color(move || theme().foreground)
                .bg(move || theme().popover.opacity(0.0))
                .border(px(0.0))
        })
        .list_style(|s| s.pb(zpx(6.0)))
        .item_style(|s| s.mx(zpx(6.0)).flex_row().group())
        .render_group(move |g: &nsh_base::CommandGroup| {
            let heading = g.heading.clone();
            view()
                .h(zpx(size::LIST_ROW))
                .pt(zpx(4.0))
                .px(zpx(16.0))
                .justify_center()
                .child(Type::Eyebrow.apply(text(heading.clone())).label(sentence(&heading)))
        })
        // Each row the card's width (its hairline and the rows' 6 pt insets
        // aside): in the overlay the list is laid out to its content
        // otherwise, and a long path would not truncate.
        .render_item(move |e: &nsh_base::CommandEntry| view().w(zpx(t::RECENTS_W - 14.0)).flex_row().child(palette_row(e, rows, lit)))
        .empty(no_matches(move || empty().unwrap_or_default()))
        .flex_shrink(1.0)
        .min_h(px(0.0));
    view()
        .w(zpx(t::RECENTS_W))
        .max_h(zpx(t::RECENTS_MAX_H))
        .rounded(radius::lg)
        .border_1()
        .border_color(move || theme().border)
        .bg(move || theme().popover)
        .overflow_hidden()
        .role(AccessibilityRole::Dialog)
        .label("Open a recent repository")
        .on_press(|| {})
        .child(command)
}

/// A tick box drawn in a row (the row takes the press and says the state):
/// 16 pt, `radius-sm`, `input`, or `primary` with a 12 pt check in
/// `primary_foreground` while `checked`.
pub fn tick_box(checked: impl Fn() -> bool + Copy + 'static) -> View {
    view()
        .size(zpx(16.0))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .rounded(radius::sm)
        .accessibility_elements_hidden(true)
        .transition_colors()
        .duration(if reduce_motion() { 0.0 } else { motion::INSTANT })
        .bg(move || if checked() { theme().primary } else { theme().input })
        .child(icon(Icon::Check, 12.0).text_color(move || theme().primary_foreground).style_when(move || !checked(), Styled::hidden))
}

/// What a row of the author picker shows besides the person's name (the
/// side table its rows read by id, their e-mail).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct PickRow {
    pub email: SharedString,
    pub commits: usize,
    pub hue: usize,
    pub initials: SharedString,
}

/// The author picker's side table, compared by identity.
#[derive(Clone, Default)]
pub struct PickRows(pub Rc<std::collections::HashMap<SharedString, PickRow>>);

impl PartialEq for PickRows {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// A column header that opens a picker (the history's AUTHOR;
/// docs/design/author-highlight.md §1): its Eyebrow `label`, then a 10 pt
/// chevron, or, while `count` is above 0, a 16 pt `primary` badge of it
/// with the label in `foreground`. In a `compact` column the label alone
/// at rest, the badge alone once set. A button (`name`, its value `N picked`)
/// with the pointer and the inset ring; a press, Return or Space opens
/// `card` in a popover under it, at its trailing edge, and `on_open` runs
/// as it shows (to put the keyboard in it). Escape or a press outside
/// closes it, the keyboard back on the header. `open` says whether it is
/// open (a scene sets it for its shot).
pub fn header_picker(
    label: &'static str,
    name: &'static str,
    compact: impl Fn() -> bool + Copy + 'static,
    count: impl Fn() -> usize + Copy + 'static,
    open: Signal<bool>,
    on_open: impl Fn() + 'static,
    card: impl Fn() -> View + 'static,
) -> impl IntoElement {
    let reduced = reduce_motion();
    let trigger = view()
        .focusable(true)
        .accessible(true)
        .role(AccessibilityRole::Button)
        .label(name)
        .accessibility_value(move || {
            let n = count();
            (n > 0).then(|| nsh_core::AccessibilityValue {
                text: Some(format!("{n} picked").into()),
                ..nsh_core::AccessibilityValue::default()
            })
        })
        .test_id("author-picker")
        .tooltip(hint(name))
        .cursor_pointer()
        .flex_1()
        .w(percentage(1.0))
        .min_w(px(0.0))
        .h(percentage(1.0))
        .overflow_hidden()
        .flex_row()
        .items_center()
        .justify_center()
        .gap(zpx(4.0))
        .px(zpx(2.0))
        .rounded(radius::sm)
        .transition_colors()
        .duration(if reduced { 0.0 } else { motion::INSTANT })
        .text_color(move || if count() > 0 || open.get() { theme().foreground } else { theme().muted_foreground })
        .hover(|s| s.text_color(move || theme().foreground))
        .focus_visible(focus_ring_inset)
        .child(
            Type::Eyebrow
                .apply(text(label))
                .text_color(move || if count() > 0 { theme().foreground } else { theme().muted_foreground })
                .truncate()
                .min_w(px(0.0))
                .flex_shrink(1.0)
                .style_when(move || compact() && count() > 0, Styled::hidden),
        )
        .child(icon(Icon::ChevronDown, 10.0).flex_shrink_0().style_when(move || compact() || count() > 0, Styled::hidden))
        .child(
            view()
                .h(zpx(16.0))
                .min_w(zpx(16.0))
                .px(zpx(4.0))
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(move || theme().primary)
                .accessibility_elements_hidden(true)
                .style_when(move || count() == 0, Styled::hidden)
                .child(
                    text(move || SharedString::from(count().to_string()))
                        .text_size(zpx_text(11.0))
                        .line_height(zpx_text(14.0))
                        .font_weight(FontWeight::MEDIUM)
                        .tabular_nums()
                        .number_of_lines(1)
                        .text_color(move || theme().primary_foreground),
                ),
        );
    nsh_base::popover()
        .open(move || Some(open.get()))
        .on_open_change(move |e: &nsh_base::PopoverEvent| {
            if let nsh_base::PopoverEvent::OpenChange(now, _) = e {
                open.set(*now);
            }
        })
        .placement(Placement::Bottom)
        .align(Align::End)
        .offset(zpx(4.0))
        .margin(zpx(8.0))
        .on_open(on_open)
        .trigger(trigger)
        .child(when(move || open.get(), card))
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .right(px(0.0))
        .bottom(px(0.0))
        .flex_row()
}

/// One row of the author picker (docs/design/author-highlight.md §2): on
/// the 16 pt spine, its tick box, 10, a 20 pt avatar, 8, the name (Body),
/// 6, the e-mail (Meta, truncating first), then the commit count (Meta,
/// tabular). The highlight is the `selection` fill, as the palette's.
fn pick_row(
    entry: &nsh_base::CommandEntry,
    rows: Memo<PickRows>,
    lit: Signal<Option<SharedString>>,
    picked: impl Fn(&str) -> bool + Copy + 'static,
) -> View {
    let id = entry.id.clone();
    let label = entry.label.clone();
    let row = {
        let id = id.clone();
        computed(move || rows.with(|r| r.0.get(&id).cloned().unwrap_or_default()))
    };
    let highlighted = {
        let id = id.clone();
        computed(move || lit.with(|l| l.as_ref() == Some(&id)))
    };
    let on = {
        let id = id.clone();
        computed(move || picked(&id))
    };
    let reduced = reduce_motion();
    view()
        .w(zpx(t::PICK_W - 14.0))
        .flex_row()
        .items_center()
        .h(zpx(t::ROW_H))
        .px(zpx(10.0))
        .rounded(radius::sm)
        .test_id(&format!("pick-{id}"))
        .transition_colors()
        .duration(if reduced { 0.0 } else { motion::INSTANT })
        .ease_out()
        .bg(move || if highlighted.get() { t::selection() } else { t::selection().opacity(0.0) })
        .group_active(|s| s.bg(move || theme().secondary))
        .accessibility_elements_hidden(true)
        .child(tick_box(move || on.get()))
        .child(view().w(zpx(10.0)).flex_shrink_0())
        .child(avatar_bound(move || row.with(|r| r.initials.clone()), move || row.with(|r| r.hue), 20.0, Tone::Tint))
        .child(view().w(zpx(8.0)).flex_shrink_0())
        .child(
            view()
                .flex_row()
                .items_baseline()
                .flex_1()
                .min_w(px(0.0))
                .child(Type::Body.apply(text(label)).number_of_lines(1).min_w(px(0.0)).flex_shrink(1.0))
                .child(
                    Type::Meta
                        .apply(text(move || row.with(|r| r.email.clone())))
                        .truncate()
                        .ml(zpx(6.0))
                        .flex_shrink(1000.0)
                        .min_w(px(0.0)),
                ),
        )
        .child(
            Type::Meta
                .apply(text(move || SharedString::from(row.with(|r| r.commits).to_string())))
                .tabular_nums()
                .flex_shrink_0()
                .ml(zpx(8.0)),
        )
}

/// The author picker's card (docs/design/author-highlight.md §2), on
/// `nsh_base::Command` as the palette is: `PICK_W` wide, at most
/// `PICK_MAX_H`, `popover` with the 1 pt `border` and `radius-lg`; the
/// Eyebrow `title` on the 16 pt spine; a filter band while `searchable`
/// (matching the name or the e-mail); the rows (`items`, one per person,
/// its id the e-mail; `rows` says what each shows, `picked` whether it is
/// ticked); `footer` under a hairline. ↑ ↓ move the highlight; ↩ (and
/// Space with no filter) or a press is `on_toggle`, the card staying open;
/// Escape clears the filter, then is `on_close`. `command` is the list,
/// for the keyboard to go into it as it opens.
#[allow(clippy::too_many_arguments)]
pub fn pick_card(
    title: &'static str,
    name: &'static str,
    items: Memo<Vec<nsh_base::CommandItem>>,
    rows: Memo<PickRows>,
    picked: impl Fn(&str) -> bool + Copy + 'static,
    searchable: impl Fn() -> bool + Copy + 'static,
    footer: View,
    on_toggle: impl Fn(SharedString) + 'static,
    on_close: impl Fn() + 'static,
    command: ComponentRef<nsh_base::Command>,
) -> View {
    let lit = signal(None::<SharedString>);
    let rows_list = nsh_base::command()
        .component_ref(&command)
        .items(move || items.get())
        .searchable(searchable)
        .separator(false)
        .on_highlight_change(move |id: &Option<SharedString>| lit.set(id.clone()))
        .on_select(move |id: &SharedString| on_toggle(id.clone()))
        .on_cancel(on_close)
        .placeholder("Filter authors")
        .accessibility_label(name)
        .search_accessibility_label("Filter authors by name or e-mail")
        .header(
            view()
                .h(zpx(32.0))
                .justify_center()
                .px(zpx(16.0))
                .flex_shrink_0()
                .child(Type::Eyebrow.apply(text(title)).label(sentence(title))),
        )
        .search_bar_style(|s| s.flex_row().items_center().h(zpx(t::RECENTS_FIELD_H)).flex_shrink_0().px(zpx(16.0)).gap(zpx(10.0)))
        .search_prefix(icon(Icon::Search, size::GLYPH_SM).text_color(move || theme().muted_foreground))
        .search_style(|s| {
            Type::Body
                .apply(s)
                .flex_1()
                .min_w(px(0.0))
                .h(zpx(t::RECENTS_FIELD_H))
                .text_color(move || theme().foreground)
                .bg(move || theme().popover.opacity(0.0))
                .border(px(0.0))
        })
        .list_style(|s| s.pb(zpx(6.0)))
        .item_style(|s| s.mx(zpx(6.0)).flex_row().group())
        .render_item(move |e: &nsh_base::CommandEntry| pick_row(e, rows, lit, picked))
        .empty(no_matches(|| SharedString::from("No author matches")))
        .footer(
            view()
                .flex_row()
                .items_center()
                .justify_end()
                .gap(zpx(4.0))
                .h(zpx(40.0))
                .px(zpx(8.0))
                .flex_shrink_0()
                .border_t_1()
                .border_color(move || theme().border)
                .child(footer),
        )
        .flex_shrink(1.0)
        .min_h(px(0.0));
    view()
        .w(zpx(t::PICK_W))
        .max_h(zpx(t::PICK_MAX_H))
        .rounded(radius::lg)
        .border_1()
        .border_color(move || theme().border)
        .bg(move || theme().popover)
        .overflow_hidden()
        .role(AccessibilityRole::Dialog)
        .label(name)
        .on_press(|| {})
        .child(rows_list)
}

/// The palette's line for a query nothing matched: 64 pt, Body in
/// `muted_foreground`, on the 16 pt spine.
fn no_matches(message: impl Fn() -> SharedString + 'static) -> View {
    view().h(zpx(64.0)).justify_center().px(zpx(16.0)).child(Type::Body.apply(text(message)).text_color(move || theme().muted_foreground))
}

/// The search band's field (`flat_input`'s look, MD 28): a leading 14 pt
/// search glyph (muted, `foreground` while focused), and a clear button
/// at its end while it holds text. `value` and `on_change` make it
/// controlled; `field` is put on its input. `hint` is the screen-reader
/// hint on its input: what the field looks in, when its short name does
/// not say it all (the history search's `Finds commits by message, sha,
/// author or path`).
pub fn search_field_hinted(
    placeholder: impl Fn() -> SharedString + 'static,
    name: impl Fn() -> SharedString + 'static,
    hint: impl Fn() -> Option<SharedString> + 'static,
    value: impl Fn() -> String + Copy + 'static,
    on_change: impl Fn(String) + Copy + 'static,
    field: ElementRef,
) -> View {
    search_field_with(placeholder, name, hint, value, on_change, field, true, signal(false))
}

/// [`search_field_hinted`] that takes the keyboard as it appears only when
/// `auto_focus` (a field on a page the user chose by arrows must not take
/// the keyboard from the list), and says through `focused` whether it has
/// it now.
#[allow(clippy::too_many_arguments)]
pub fn search_field_with(
    placeholder: impl Fn() -> SharedString + 'static,
    name: impl Fn() -> SharedString + 'static,
    hint: impl Fn() -> Option<SharedString> + 'static,
    value: impl Fn() -> String + Copy + 'static,
    on_change: impl Fn(String) + Copy + 'static,
    field: ElementRef,
    auto_focus: bool,
    focused: Signal<bool>,
) -> View {
    let input = tracks_editing(input())
        .element_ref(&field)
        .value(value)
        .on_change(move |t: &str| on_change(t.to_owned()))
        .placeholder(move || placeholder().to_string())
        .optional_label(move || Some(name()))
        .optional_hint(hint)
        .placeholder_color(|| color(theme().muted_foreground))
        .caret_color(|| color(theme().primary))
        .submit_behavior(SubmitBehavior::Submit)
        // It appears because the user asked to search (⌘F, the palette).
        .auto_focus(auto_focus)
        .on_focus(move || focused.set(true))
        .on_blur(move || focused.set(false))
        .h(zpx(size::MD))
        .flex_1()
        .min_w(px(0.0))
        .pl(zpx(28.0))
        .pr(zpx(24.0))
        .text_size(zpx_text(14.0))
        .line_height(zpx_text(20.0))
        .rounded(radius::md)
        .bg(move || theme().secondary)
        .border_1()
        .border_color(move || theme().secondary)
        .transition_colors()
        .duration(if reduce_motion() { 0.0 } else { motion::INSTANT })
        .focus(|s| s.border_color(move || theme().ring).bg(move || theme().background));
    let clear = icon_frame("Clear search".into(), IconSize::Sm)
        .size(zpx(20.0))
        .cursor_pointer()
        .on_press(move || on_change(String::new()))
        .child(icon(Icon::Close, 12.0));
    view()
        .relative()
        .flex_row()
        .items_center()
        .flex_1()
        .min_w(zpx(120.0))
        .child(input)
        .child(
            icon(Icon::Search, size::GLYPH_SM)
                .absolute()
                .left(zpx(8.0))
                .text_color(move || if focused.get() { theme().foreground } else { theme().muted_foreground })
                .accessibility_elements_hidden(true),
        )
        .child(view().absolute().right(zpx(2.0)).style_when(move || value().is_empty(), Styled::hidden).child(clear))
}

/// A chip that names what narrows the list and takes itself away (SM 24,
/// docs/design/branch-solo.md): a set [`filter_chip`]'s `secondary` fill
/// and `foreground` text, a 12 pt `glyph` in `muted_foreground` before
/// `label`, then a 20 pt ✕ (12 pt glyph, muted) whose hover washes `input`
/// and lights the glyph, pressed at `PRESS_ICON`; it calls `on_remove`.
/// Screen readers hear the chip as `name` and the ✕ as `remove`.
pub fn removable_chip(
    glyph: Icon,
    label: impl Fn() -> SharedString + 'static,
    name: impl Fn() -> SharedString + 'static,
    remove: impl Fn() -> SharedString + 'static,
    on_remove: impl Fn() + 'static,
) -> View {
    let close = base_button()
        .accessibility_label(remove)
        .items_center()
        .justify_center()
        .size(zpx(20.0))
        .flex_shrink_0()
        .rounded(radius::sm)
        .cursor_pointer()
        .text_color(move || theme().muted_foreground)
        .transition_colors()
        .duration(if reduce_motion() { 0.0 } else { motion::INSTANT })
        .hover(move |s| s.bg(move || theme().input).text_color(move || theme().foreground))
        .active(move |s| s.bg(move || theme().input).scale(press(motion::PRESS_ICON)))
        .focus_visible(focus_ring)
        .on_press(on_remove)
        .child(icon(Icon::Close, 12.0));
    view()
        .role(AccessibilityRole::Group)
        .label(name)
        .flex_row()
        .items_center()
        .gap(zpx(4.0))
        .h(zpx(size::SM))
        .pl(zpx(8.0))
        .pr(zpx(2.0))
        .flex_shrink(1.0)
        .min_w(px(0.0))
        .rounded(radius::md)
        .bg(move || theme().secondary)
        .text_color(move || theme().foreground)
        .child(icon(glyph, 12.0).flex_shrink_0().text_color(move || theme().muted_foreground).accessibility_elements_hidden(true))
        .child(
            text(label)
                .text_size(zpx_text(14.0))
                .line_height(zpx_text(20.0))
                .font_weight(FontWeight::NORMAL)
                .number_of_lines(1)
                .truncate()
                .flex_shrink(1.0)
                .min_w(px(0.0)),
        )
        .child(close)
}

/// The title bar's MD icon button with a selected look. The title bar is
/// the window's frame, in the rail's fill (docs/design/rail.md §4), so it
/// takes the rail's tones: the glyph in `rail-muted` at rest, `rail-hover`
/// under the pointer and pressed, and the `rail-selection` fill with a
/// `foreground` glyph while `selected` (exposed to screen readers), as the
/// rail's rows. Focus and disabled are [`icon_button`]'s.
pub fn tool_toggle(
    glyph: Icon,
    label: &'static str,
    selected: impl Fn() -> bool + Copy + 'static,
    on_press: impl Fn() + 'static,
) -> nsh_base::ButtonElement {
    icon_frame_on(label.into(), IconSize::Md, true)
        .cursor_pointer()
        .on_press(on_press)
        .selected(selected)
        .style_with(move |s| if selected() { s.bg(t::rail_selection).text_color(move || theme().foreground) } else { s })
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
        .h(zpx(44.0))
        .flex_row()
        .items_center()
        .gap(zpx(8.0))
        .pl(zpx(12.0))
        .pr(zpx(12.0))
        .relative()
        .role(AccessibilityRole::Button)
        .label(label)
        .accessibility_state(move || AccessibilityState { selected: selected(), ..AccessibilityState::default() })
        .focusable(false)
        .cursor_pointer()
        .on_press(on_press)
        .transition_colors()
        .duration(if reduce_motion() { 0.0 } else { motion::INSTANT })
        .hover(|s| s.bg(move || theme().muted))
        .active(|s| s.bg(move || theme().secondary))
        .child(selection_fill(selected, focused))
        .child(avatar_bound(initials, hue, 20.0, Tone::Tint).style_when(wip, Styled::hidden))
        .child(
            view()
                .size(zpx(20.0))
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .style_when(move || !wip(), Styled::hidden)
                .child(icon(Icon::Pencil, 12.0).text_color(t::modified)),
        )
        .child(
            view().flex_1().min_w(px(0.0)).gap(zpx(2.0)).child(Type::Body.apply(text(summary)).truncate()).child(
                view()
                    .flex_row()
                    .items_baseline()
                    .gap(zpx(4.0))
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
        .w(zpx(WIDTH))
        .h(zpx(size::DIFF_LINE))
        .flex_row()
        .items_center()
        .pl(zpx(12.0))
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
        .cursor_pointer()
        .on_press(on_press)
        .child(Type::Mono.apply(text(sha)).w(zpx(SHA_W)).flex_shrink_0().style_when(move || !first(), Styled::invisible))
        .child(
            Type::Meta
                .apply(text(author))
                .truncate()
                .w(zpx(AUTHOR_W))
                .ml(zpx(8.0))
                .flex_shrink_0()
                .style_when(move || !first(), Styled::invisible),
        )
        .child(
            Type::Meta
                .apply(text(age))
                .tabular_nums()
                .text_right()
                .w(zpx(AGE_W))
                .ml(zpx(8.0))
                .flex_shrink_0()
                .style_when(move || !first(), Styled::invisible),
        )
        .child(ring);
    view()
        .h(zpx(size::DIFF_LINE))
        .flex_row()
        .items_center()
        .relative()
        .child(view().w(zpx(WIDTH)).flex_shrink_0())
        .child(Type::Mono.apply(text(number)).text_right().w(zpx(LINE_W)).flex_shrink_0().accessibility_elements_hidden(true))
        .child(Type::Mono.apply(text(code)).text_color(move || theme().foreground).number_of_lines(1).ml(zpx(12.0)).flex_shrink_0())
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

/// The resize handle on a pane's leading edge, laid over the pane's seam
/// (`t::seam`, the pane is `relative`): a 6 pt strip with the column-resize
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
        .w(zpx(HIT))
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
                ..nsh_core::AccessibilityValue::default()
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
        .cursor_pointer()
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
                .w(zpx(LINE))
                .test_id("divider-line")
                .accessibility_elements_hidden(true)
                .transition_colors()
                .duration(if reduced { 0.0 } else { motion::INSTANT })
                .bg(move || if hot() { theme().primary } else { theme().primary.opacity(0.0) }),
        )
}

#[cfg(test)]
mod tests {
    use super::{FAN_PAD, FAN_RING_CLEAR, Icon, RefKind, chip_glyph, chip_outlined, fan_clear, fan_plates, fan_slots, fan_y};
    use crate::ui::theme::size;

    #[test]
    fn a_worktree_chip_is_an_outlined_folder_and_a_tag_chip_stays_filled() {
        assert!(chip_outlined(RefKind::Worktree));
        assert_eq!(chip_glyph(RefKind::Worktree, false), Icon::Folder);
        for kind in [RefKind::Local, RefKind::Remote, RefKind::Tag, RefKind::Stash] {
            assert!(!chip_outlined(kind), "{kind:?} stays filled");
        }
        assert_eq!(chip_glyph(RefKind::Tag, false), Icon::Tag);
        assert_ne!(chip_glyph(RefKind::Worktree, false), chip_glyph(RefKind::Tag, false));
    }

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

/// The percentage that shows after a zoom step (docs/design/ui-zoom.md,
/// 2.5): a pill on the dock's inverted surface and hairline, `label` in
/// Title numerals. It takes no pointer and no focus, and screen readers
/// are told the step instead (`Prefs::zoom_to`).
pub fn zoom_pill(label: impl Fn() -> SharedString + 'static) -> View {
    view()
        .h(zpx(t::zoom::INDICATOR_H))
        .px(zpx(t::zoom::INDICATOR_PX))
        .flex_row()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(t::dock_bg)
        .border_1()
        .border_color(t::dock_border)
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .test_id("zoom-pill")
        .child(Type::Title.apply(text(label)).tabular_nums().text_color(t::dock_fg))
}

/// What a key cell of the Shortcuts page shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeyCell {
    /// A key as menus write it (`⇧⌘P`), Medium while it differs from the
    /// default.
    Rest { label: SharedString, changed: bool },
    /// The command has no key: `None`, muted.
    Unbound,
    /// Waiting for keys: *Type shortcut* breathing, or the modifiers held so
    /// far (`⇧⌘…`).
    Recording { held: Option<String> },
}

/// One key cell (docs/design/shortcuts.md, 3.2): a flat `secondary` fill,
/// SM tall, `radius-md`; `input` while its row is `hot`; while recording a
/// `background` fill in the accent ring. Not a Tab stop and not a button:
/// the row is both. A new label rises in (not the first).
pub fn keycap(cell: impl Fn() -> KeyCell + Copy + 'static, hot: impl Fn() -> bool + Copy + 'static) -> View {
    let recording = move || matches!(cell(), KeyCell::Recording { .. });
    let first = stored(true);
    view()
        .h(zpx(size::SM))
        .px(zpx(8.0))
        .min_w(zpx(40.0))
        .flex_shrink_0()
        .flex_row()
        .items_center()
        .justify_center()
        .rounded(radius::md)
        .transition_colors()
        .duration(motion::INSTANT)
        .bg(move || {
            if recording() {
                theme().background
            } else if hot() {
                theme().input
            } else {
                theme().secondary
            }
        })
        .style_with(move |s| if recording() { focus_ring(s).min_w(px(t::zf(112.0))) } else { s })
        .child(dynamic(move || {
            let shown = cell();
            let animate = !first.replace(false);
            untracked(|| match shown {
                KeyCell::Rest { label, changed } => {
                    let words = Type::Body
                        .apply(text(label))
                        .tabular_nums()
                        .text_color(move || theme().foreground)
                        .style_with(move |s| if changed { s.font_weight(FontWeight::MEDIUM) } else { s });
                    if animate {
                        let arrive = motion().entering(motion::rise());
                        words.bind_motion(&arrive).into_element()
                    } else {
                        words.into_element()
                    }
                }
                KeyCell::Unbound => Type::Body.apply(text("None")).text_color(move || theme().muted_foreground).into_element(),
                KeyCell::Recording { held: None } => {
                    let breath = motion();
                    if reduce_motion() {
                        breath.value(MotionChannel::Opacity).set(1.0);
                    } else {
                        breath.play(motion::breath());
                    }
                    Type::Meta.apply(text("Type shortcut")).text_color(move || theme().muted_foreground).bind_motion(&breath).into_element()
                }
                KeyCell::Recording { held: Some(held) } => view()
                    .flex_row()
                    .child(Type::Body.apply(text(held)).font_weight(FontWeight::MEDIUM).text_color(move || theme().foreground))
                    .child(Type::Body.apply(text("…")).text_color(move || theme().muted_foreground))
                    .into_element(),
            })
        }))
}

/// A line under a shortcut's row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RowLine {
    /// The key is another command's: Replace or Cancel.
    Conflict { text: SharedString, replace: SharedString },
    /// The key cannot be used; the recorder keeps listening.
    Blocked { text: SharedString },
    /// Something to know about a key that works.
    Note { text: SharedString },
}

/// What a [`shortcut_row`] says.
pub struct ShortcutRow {
    /// The command's stable name.
    pub label: SharedString,
    /// One cell per key, or one unbound or recording cell.
    pub cells: Memo<Vec<KeyCell>>,
    /// `Some("⌘K")` while the keys differ from the default (`"None"` for a
    /// default with no key): the Reset button's words.
    pub default_label: Memo<Option<SharedString>>,
    /// `Fetch, Shift Command F`.
    pub spoken: Memo<SharedString>,
    /// Said for Reset: `Reset Fetch to Shift Command F`.
    pub reset_spoken: Memo<SharedString>,
    pub at: ElementRef,
}

/// What a [`shortcut_row`] follows.
pub struct RowState {
    /// The row has the keyboard: its selection fill and ring.
    pub focused: Memo<bool>,
    /// The list's one Tab stop.
    pub stop: Memo<bool>,
    /// Its cell is waiting for keys: every key is the recorder's.
    pub recording: Memo<bool>,
    /// The selection wash that shows once on a replaced row.
    pub flash: Memo<bool>,
    pub line: Memo<Option<RowLine>>,
}

/// What a [`shortcut_row`] does.
#[allow(clippy::struct_field_names)]
pub struct RowActions {
    pub on_record: Rc<dyn Fn()>,
    pub on_reset: Rc<dyn Fn()>,
    pub on_remove: Rc<dyn Fn()>,
    pub on_replace: Rc<dyn Fn()>,
    pub on_cancel: Rc<dyn Fn()>,
    pub on_key_down: Rc<dyn Fn(&KeyEvent)>,
    pub on_key_up: Rc<dyn Fn(&KeyEvent)>,
    pub on_focus: Rc<dyn Fn()>,
    pub on_blur: Rc<dyn Fn()>,
}

/// A command of the Shortcuts page: 32 tall, its name (Body) on the page's
/// spine, then Reset (only while changed) and its key cells, right-aligned;
/// the fills bleed 8 past the spine. A press, or Return or Space on it,
/// records a new key. With a line (a conflict, a blocked key, a note) it
/// grows under the name, inside the same `selection` fill.
pub fn shortcut_row(row: ShortcutRow, state: RowState, act: RowActions) -> View {
    let hot = signal(false);
    let ShortcutRow { label, cells, default_label, spoken, reset_spoken, at } = row;
    let RowState { focused, stop, recording, flash, line } = state;
    let RowActions { on_record, on_reset, on_remove, on_replace, on_cancel, on_key_down, on_key_up, on_focus, on_blur } = act;
    let replace_at = element_ref();
    let first_line = stored(true);
    // The Replace button takes the keyboard as the conflict line opens.
    effect(move || {
        if matches!(line.get(), Some(RowLine::Conflict { .. })) && !first_line.replace(false) {
            set_timeout(Duration::ZERO, move || replace_at.focus());
        }
        first_line.replace(false);
    });
    let focus_fill = selection_fill(move || focused.get(), move || focused.get());
    let wash = selection_fill(move || flash.get(), || false);
    let reset = {
        let on_reset = on_reset.clone();
        when(
            move || default_label.get().is_some(),
            move || {
                let arrive = motion().entering(motion::rise());
                let on_reset = on_reset.clone();
                button(
                    move || SharedString::from(format!("Reset to {}", default_label.get().unwrap_or_default())),
                    Variant::Ghost,
                    Size::Xs,
                    move || on_reset(),
                )
                .focusable(false)
                .accessibility_label(move || Some(reset_spoken.get()))
                .bind_motion(&arrive)
            },
        )
    };
    let caps = view().flex_row().items_center().justify_end().gap(zpx(4.0)).flex_shrink_0().min_w(zpx(112.0)).child(each(
        move || cells.get().into_iter().enumerate().collect::<Vec<_>>(),
        |(i, _): &(usize, KeyCell)| *i,
        move |item, _| {
            let at = item.get_untracked().0;
            keycap(move || cells.with(|c| c.get(at).cloned().unwrap_or(KeyCell::Unbound)), move || hot.get())
        },
    ));
    let name = Type::Body.apply(text(label)).truncate().flex_1().min_w(px(0.0)).text_color(move || theme().foreground);
    let top = view().flex_row().items_center().gap(zpx(8.0)).min_h(zpx(32.0)).child(name).child(reset).child(caps);
    let line_view = dynamic(move || match line.get() {
        None => view().into_element(),
        Some(shown) => {
            let on_replace = on_replace.clone();
            let on_cancel = on_cancel.clone();
            untracked(|| row_line(shown, replace_at, on_replace, on_cancel).into_element())
        }
    });
    view()
        .element_ref(&at)
        .relative()
        .overflow_hidden()
        .mx(zpx(-8.0))
        .px(zpx(8.0))
        .rounded(radius::md)
        .cursor_pointer()
        .role(AccessibilityRole::Button)
        .optional_label(move || Some(spoken.get()))
        .hint("Press to record a new shortcut")
        .accessibility_actions(vec![
            nsh_core::AccessibilityActionDef { name: "reset".into(), label: Some("Reset to default".into()) },
            nsh_core::AccessibilityActionDef { name: "remove".into(), label: Some("Remove shortcut".into()) },
        ])
        .on_accessibility_action({
            let on_record = on_record.clone();
            move |a: &str| match a {
                "reset" => on_reset(),
                "remove" => on_remove(),
                "activate" => on_record(),
                _ => {}
            }
        })
        .focusable(move || stop.get())
        .on_press(move || {
            // A conflict is settled by Replace or Cancel, not by a new recording.
            if !recording.get_untracked() && !matches!(line.get_untracked(), Some(RowLine::Conflict { .. })) {
                on_record();
            }
        })
        .on_mouse_enter(move |_: &MouseEvent| hot.set(true))
        .on_mouse_leave(move |_: &MouseEvent| hot.set(false))
        .on_key_down(move |e: &KeyEvent| on_key_down(e))
        .on_key_up(move |e: &KeyEvent| on_key_up(e))
        .capture_keys(move || if recording.get() { KeyCapture::All } else { KeyCapture::None })
        .on_focus(move || on_focus())
        .on_blur(move || on_blur())
        .transition_colors()
        .duration(motion::INSTANT)
        .hover(|s| s.bg(move || theme().secondary))
        .child(focus_fill)
        .child(wash)
        .child(top)
        .child(line_view)
}

fn row_line(line: RowLine, replace_at: ElementRef, on_replace: Rc<dyn Fn()>, on_cancel: Rc<dyn Fn()>) -> View {
    let arrive = motion().entering(motion::rise());
    let body = view().pb(zpx(8.0)).gap(zpx(8.0)).bind_motion(&arrive);
    match line {
        RowLine::Conflict { text: words, replace } => {
            body.child(Type::Meta.apply(text(words)).text_color(move || theme().foreground).role(AccessibilityRole::Alert)).child(
                view()
                    .flex_row()
                    .gap(zpx(8.0))
                    .child(
                        button("Replace", Variant::Primary, Size::Sm, move || on_replace())
                            .element_ref(&replace_at)
                            .accessibility_label(replace),
                    )
                    .child(button("Cancel", Variant::Ghost, Size::Sm, move || on_cancel())),
            )
        }
        RowLine::Blocked { text: words } => {
            body.child(Type::Meta.apply(text(words)).text_color(move || theme().destructive).role(AccessibilityRole::Alert))
        }
        RowLine::Note { text: words } => body.child(Type::Meta.apply(text(words)).text_color(move || theme().muted_foreground)),
    }
}

/// A command of the Shortcuts page whose key cannot change (FIXED): the
/// same 32 pt row, its keys muted Meta with no cell, and the reason in
/// Meta after the name. No hover, not focusable.
pub fn fixed_row(label: &'static str, keys: &'static str, reason: &'static str, spoken: &'static str) -> View {
    view()
        .mx(zpx(-8.0))
        .px(zpx(8.0))
        .h(zpx(32.0))
        .flex_row()
        .items_center()
        .gap(zpx(8.0))
        .label(format!("{label}, {spoken}, can't be changed, {reason}"))
        .hint("Can't be changed")
        .child(Type::Body.apply(text(label)).truncate().min_w(px(0.0)).text_color(move || theme().foreground))
        .child(Type::Meta.apply(text(reason)).truncate().flex_shrink_0().text_color(move || theme().muted_foreground))
        .child(view().flex_1())
        .child(Type::Meta.apply(text(keys)).flex_shrink_0().tabular_nums().text_color(move || theme().muted_foreground))
}
