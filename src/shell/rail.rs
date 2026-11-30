//! The repository tabs: a vertical strip down the window's left edge, one
//! tab per open repository (its mark, name and branch), and a button to
//! open another. The window's controls sit at its top. One fill marks the
//! shown tab and slides to the next one shown.

use nsh_base::{button, theme};
use nsh_core::{element::desktop::title_bar, prelude::*};

use crate::ui::controls::{focus_ring, icon_button, monogram};
use crate::ui::icons::{Icon, icon};
use crate::ui::theme::{self as t, motion, radius, size, typography::Type};
use crate::store::Store;
use crate::workspace::{Repo, Workspace, workspace};

/// A tab's height, and the gap between tabs.
const TAB_H: f32 = 44.0;
const TAB_GAP: f32 = 2.0;

fn tab(ws: Workspace, id: u64, store: Store) -> impl IntoElement {
    let name = store.dir.with(|d| d.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
    let active = move || ws.active.get() == Some(id);
    let changed = move || store.change_count() > 0;
    let label = name.clone();
    button()
        .on_press(move || ws.show(id))
        .role(AccessibilityRole::Tab)
        .accessibility_label(move || Some(SharedString::from(if changed() { format!("{label}, has changes") } else { label.clone() })))
        .selected(active)
        .group()
        .relative()
        .flex_row()
        .items_center()
        .gap_2()
        .h(px(TAB_H))
        .mx_2()
        .px_2()
        .rounded(radius::md())
        .transition_colors()
        .duration(motion::INSTANT)
        .hover(|s| s.bg(move || theme().secondary))
        .focus_visible(focus_ring)
        .child(monogram(&name, size::SM))
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap(px(2.0))
                .child(
                    Type::Body
                        .apply(text(name.clone()))
                        .truncate()
                        .style_with(move |s| if active() { s.font_weight(FontWeight::MEDIUM) } else { s }),
                )
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .text_color(move || theme().muted_foreground)
                        .child(icon(Icon::Branch, 12.0))
                        .child(Type::Meta.apply(text(move || store.head_name())).truncate().min_w(px(0.0)))
                        .child(
                            // The work in progress, as a dot.
                            view()
                                .size(px(6.0))
                                .ml(px(2.0))
                                .flex_shrink_0()
                                .rounded_full()
                                .bg(t::modified)
                                .accessibility_elements_hidden(true)
                                .style_when(move || !changed(), Styled::hidden),
                        ),
                ),
        )
        .child(
            // Close, shown on the tab under the pointer or the keyboard.
            icon_button(Icon::Close, "Close repository", move || ws.close(id))
                .opacity(0.0)
                .transition_opacity()
                .duration(motion::INSTANT)
                .group_hover(|s| s.opacity(1.0))
                .group_focus_visible(|s| s.opacity(1.0))
                .focus_visible(|s| s.opacity(1.0)),
        )
}

/// The shown tab's fill: one view behind the tabs, sliding to the tab
/// shown (instant under reduced motion).
fn selection(ws: Workspace) -> impl IntoElement {
    let at = computed(move || {
        let active = ws.active.get()?;
        ws.repos.with(|r| r.iter().position(|r| r.id == active))
    });
    let y = animated_value(untracked(|| at.get()).map_or(0.0, |i| i as f32 * (TAB_H + TAB_GAP)));
    effect(move || {
        let Some(i) = at.get() else { return };
        let to = i as f32 * (TAB_H + TAB_GAP);
        if reduce_motion() {
            y.set(to);
        } else {
            y.timing(to, motion::BASE, Easing::EaseInOut);
        }
    });
    view()
        .absolute()
        .top(px(0.0))
        .left(px(8.0))
        .right(px(8.0))
        .h(px(TAB_H))
        .rounded(radius::md())
        .bg(t::rail_selection)
        .accessibility_elements_hidden(true)
        .bind_translate_y(&y)
        .style_when(move || at.get().is_none(), Styled::hidden)
}

pub fn rail() -> impl IntoElement {
    let ws = workspace();
    // ⌘1 … ⌘9 show the tabs; ⌘O opens a repository; ⌘W closes the shown one.
    for n in 1..=9_usize {
        on_key(&format!("mod+{n}"), move |_| ws.show_nth(n - 1));
    }
    on_key("mod+o", move |_| ws.pick());
    on_key("mod+w", move |_| {
        if let Some(id) = ws.active.get_untracked() {
            ws.close(id);
        }
    });
    view()
        .w(px(t::RAIL_W))
        .flex_shrink_0()
        .bg(t::rail)
        .pt(move || title_bar().top.max(px(t::TOOLBAR_H)))
        .window_drag(true)
        .child(Type::Eyebrow.apply(text("REPOSITORIES")).px_4().pb_2())
        .child(
            scroll().flex_1().child(
                view()
                    .relative()
                    .gap(px(TAB_GAP))
                    .child(selection(ws))
                    .child(each(ws.repos, |r: &Repo| r.id, move |r, _| {
                        let repo = r.get_untracked();
                        tab(ws, repo.id, repo.store)
                    })),
            ),
        )
        .child(
            button()
                .on_press(move || ws.pick())
                .accessibility_label("Open repository")
                .flex_row()
                .items_center()
                .gap_2()
                .h(px(36.0))
                .mx_2()
                .mb_3()
                .px_2()
                .rounded(radius::md())
                .text_color(move || theme().muted_foreground)
                .transition_colors()
                .duration(motion::INSTANT)
                .hover(|s| s.bg(move || theme().secondary).text_color(move || theme().foreground))
                .focus_visible(focus_ring)
                .child(
                    view()
                        .size(px(size::SM))
                        .items_center()
                        .justify_center()
                        .rounded(radius::md())
                        .bg(move || theme().secondary)
                        .child(icon(Icon::Plus, size::GLYPH_SM)),
                )
                .child(Type::Body.apply(text("Open repository"))),
        )
}
