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

/// The size of an icon button: SM (24, 14 pt glyph) in rows and pane
/// headers, MD (28, 16 pt glyph) in the toolbar.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum IconSize {
    #[default]
    Sm,
    Md,
}

impl IconSize {
    fn box_size(self) -> f32 {
        match self {
            IconSize::Sm => size::SM,
            IconSize::Md => size::MD,
        }
    }
    fn glyph(self) -> f32 {
        match self {
            IconSize::Sm => size::GLYPH_SM,
            IconSize::Md => size::GLYPH_TOOL,
        }
    }
}

/// The frame every icon button shares: a square that washes `secondary`
/// under the pointer and settles smaller while pressed.
fn icon_frame(label: SharedString, sz: IconSize) -> nsh_base::ButtonElement {
    base_button()
        .accessibility_label(label)
        .items_center()
        .justify_center()
        .size(px(sz.box_size()))
        .flex_shrink_0()
        .rounded(radius::md())
        .text_color(move || theme().muted_foreground)
        .transition_colors()
        .duration(motion::INSTANT)
        .hover(|s| s.bg(move || theme().secondary).text_color(move || theme().foreground))
        .active(|s| s.bg(move || theme().secondary).scale(motion::PRESS_ICON))
        .focus_visible(focus_ring)
        .disabled_style(|s| s.opacity(0.35).bg(move || theme().background.opacity(0.0)))
}

/// A small square button holding one glyph (SM).
pub fn icon_button(glyph: Icon, label: impl Into<SharedString>, on_press: impl Fn() + 'static) -> nsh_base::ButtonElement {
    icon_button_sized(glyph, label, IconSize::Sm, on_press)
}

/// [`icon_button`] whose label follows `label` (a reused list cell's).
pub fn icon_button_bound(glyph: Icon, label: impl Fn() -> SharedString + 'static, on_press: impl Fn() + 'static) -> nsh_base::ButtonElement {
    icon_frame(SharedString::default(), IconSize::Sm).accessibility_label(move || Some(label())).on_press(on_press).child(icon(glyph, size::GLYPH_SM))
}

/// An icon button of size `sz`.
pub fn icon_button_sized(glyph: Icon, label: impl Into<SharedString>, sz: IconSize, on_press: impl Fn() + 'static) -> nsh_base::ButtonElement {
    icon_frame(label.into(), sz).on_press(on_press).child(icon(glyph, sz.glyph()))
}

/// A toolbar action: an MD icon button with a tooltip of its label (and
/// shortcut), no caption.
pub fn tool_button(glyph: Icon, label: &'static str, on_press: impl Fn() + 'static) -> nsh_base::ButtonElement {
    icon_button_sized(glyph, label, IconSize::Md, on_press)
}

/// `control` with a tooltip saying `tip` (its label, a shortcut).
pub fn with_hint(control: impl IntoElement, tip: impl Into<SharedString>) -> View {
    view().tooltip(hint(tip)).child(control)
}

/// A toolbar action whose label follows `label` (what it would do now),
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
    let button = icon_button_sized(glyph, label(), IconSize::Md, on_press)
        .accessibility_label(move || Some(label()))
        .disabled(disabled);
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
pub fn button(label: impl IntoReactive<SharedString>, variant: Variant, sz: Size, on_press: impl Fn() + 'static) -> nsh_base::ButtonElement {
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
pub fn segment(glyph: Icon, label: &'static str, selected: impl Fn() -> bool + Copy + 'static, on_press: impl Fn() + 'static) -> impl IntoElement {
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

/// "PULL REQUESTS" as screen readers say a title: "Pull requests".
fn sentence(title: &str) -> String {
    let lower = title.to_lowercase();
    let mut chars = lower.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

/// A chevron that turns from pointing right (closed) to down (open).
pub fn chevron(open: impl Fn() -> bool + Copy + 'static) -> impl IntoElement {
    let angle = animated_value(if untracked(open) { 90.0 } else { 0.0 });
    effect(move || {
        let to = if open() { 90.0 } else { 0.0 };
        if reduce_motion() {
            angle.set(to);
        } else {
            angle.timing(to, motion::FAST, Easing::EaseInOut);
        }
    });
    icon(Icon::ChevronRight, 12.0).bind_transform(nsh_core::TransformKind::Rotate, &angle)
}

/// A collapsible group's header: the title in Eyebrow, its count, then
/// `trailing` (a chevron at the end in the sidebar; in the right pane the
/// chevron leads). Screen readers hear "Local (1)" and whether it is open.
pub fn section_header(
    title: &'static str,
    count: impl Fn() -> usize + Copy + 'static,
    open: Signal<bool>,
    chevron_first: bool,
) -> View {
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
    view()
        .pb_2()
        .child(section_header(title, count, open, false))
        .child(view().style_when(move || !open.get(), Styled::hidden).child(body))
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
        .child(
            Type::Body
                .apply(text(label))
                .flex_1()
                .min_w(px(0.0))
                .truncate()
                .when(current, |t| t.font_weight(FontWeight::MEDIUM)),
        );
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
        view()
            .size(px(6.0))
            .rounded_full()
            .bg(move || theme().primary)
            .accessibility_elements_hidden(true)
            .when(!current, Styled::hidden),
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
    let selected = computed(selected);
    let selected = move || selected.get();
    let path = computed(path);
    // The folder (to its last slash) and the file's name.
    let split = move |dir: bool| {
        path.with(|p| {
            let at = p.rfind('/').map_or(0, |i| i + 1);
            SharedString::from(if dir { &p[..at] } else { &p[at..] }.to_owned())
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
        .pl_3()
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
        .indicator(
            icon(Icon::Check, 12.0)
                .text_color(move || theme().primary_foreground)
                .style_when(move || !checked(), Styled::hidden),
        )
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
        .child(text(initials(name)).text_xs().font_weight(FontWeight::MEDIUM).text_color(move || {
            if tone == Tone::Solid { theme().primary_foreground } else { theme().foreground }
        }))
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
        .child(text(initials).text_xs().font_weight(FontWeight::MEDIUM).text_color(move || {
            if tone == Tone::Solid { theme().primary_foreground } else { theme().foreground }
        }))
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

/// A ref's name on its commit's lane: a 20 pt chip tinted with the lane's
/// hue, a 12 pt glyph in the hue, the name in `foreground`, 12 pt medium.
/// HEAD's branch is tinted twice as strong, with a check. `remote_too`
/// adds a muted cloud (its remote branch points here as well). On a
/// `selected` row the chip takes the `background` fill, so its shape holds
/// on the selection's tint. Only the name gives way when space is short.
pub fn ref_chip(kind: RefKind, name: &str, lane: usize, head: bool, remote_too: bool, selected: impl Fn() -> bool + 'static) -> View {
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
        .gap_1()
        .h(px(size::CHIP))
        .px(px(6.0))
        .min_w(px(0.0))
        .flex_shrink(1.0)
        .overflow_hidden()
        .rounded(radius::sm())
        .bg(move || if selected() { theme().background } else { t::lane(lane).opacity(tint) })
        .child(icon(glyph, 12.0).flex_shrink_0().text_color(move || t::lane(lane)))
        .child(
            text(name.to_owned())
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || theme().foreground)
                .truncate()
                .flex_shrink(1.0)
                .min_w(px(0.0))
                .max_w(px(160.0)),
        )
        .when(remote_too, |v| v.child(icon(Icon::Cloud, 12.0).flex_shrink_0().text_color(move || theme().muted_foreground)))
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

/// A pane's empty state: a title (Title, or Hero for the window), a hint
/// in Meta and an optional action under it, centred at a third of the
/// pane's height.
pub fn empty_state(title: impl IntoReactive<SharedString>, ty: Type, hint: impl IntoReactive<SharedString>, action: Option<AnyElement>) -> View {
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

/// A section of Settings: its title (Title, a header for screen readers),
/// 16 below it the first setting, and 24 between settings.
pub fn settings_section(title: &'static str, settings: impl IntoIterator<Item = View>) -> View {
    view()
        .gap_4()
        .child(Type::Title.apply(text(title)).role(AccessibilityRole::Header))
        .child(view().gap_6().children(settings))
}

/// One setting: its name (Heading), an optional description (Meta) 4
/// under it, then the control 8 under that. All on the column's spine.
pub fn setting(label: &'static str, description: Option<&'static str>, control: impl IntoElement) -> View {
    view()
        .gap_2()
        .child(
            view()
                .gap_1()
                .child(Type::Heading.apply(text(label)))
                .child(description.map(|d| Type::Meta.apply(text(d)))),
        )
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
                h.text_color(move || theme().foreground)
                    .bg(move || if chosen() { theme().muted.opacity(0.0) } else { theme().muted })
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
        .child(
            view()
                .gap_1()
                .child(Type::Heading.apply(text(label)))
                .child(description.map(|d| Type::Meta.apply(text(d)))),
        )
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
                    if checked() { s.bg(move || theme().primary.opacity(0.9)) } else { s.bg(move || theme().muted_foreground.opacity(0.35)) }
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

/// A footer row of the rail (Open repository, Settings): a 24 pt
/// `secondary` well with a glyph, then the label; the `rail_selection`
/// fill and a medium label while `selected`.
pub fn rail_item(
    glyph: Icon,
    label: &'static str,
    selected: impl Fn() -> bool + Copy + 'static,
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
        .child(Type::Body.apply(text(label)).style_with(move |s| if selected() { s.font_weight(FontWeight::MEDIUM) } else { s }))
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
