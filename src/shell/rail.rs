//! The repository tabs: a vertical strip down the window's left edge, one
//! tab per open repository (its mark, name and branch), and a button to
//! open another. The window's controls sit at its top.

use nsh_base::{button, theme};
use nsh_core::{element::desktop::title_bar, prelude::*};

use crate::ui::controls::{icon_button, monogram};
use crate::ui::icons::{Icon, icon};
use crate::ui::theme as t;
use crate::workspace::{Repo, Workspace, workspace};

fn tab(ws: Workspace, repo: Repo) -> impl IntoElement {
    let store = repo.store;
    let id = repo.id;
    let name = store.dir.with(|d| d.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
    let active = move || ws.active.get() == Some(id);
    view()
        .group()
        .relative()
        .flex_row()
        .items_center()
        .gap_2()
        .h(px(44.0))
        .mx_2()
        .px_2()
        .rounded(move || theme().radius)
        .role(AccessibilityRole::Tab)
        .label(name.clone())
        .on_press(move || ws.show(id))
        .hover(|s| s.bg(move || theme().secondary))
        .style_with(move |s| if active() { s.bg(move || theme().background) } else { s })
        .child(monogram(&name, 26.0))
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap(px(1.0))
                .child(
                    text(name.clone())
                        .text_sm()
                        .truncate()
                        .style_with(move |s| if active() { s.font_weight(FontWeight::SEMIBOLD) } else { s }),
                )
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .text_color(move || theme().muted_foreground)
                        .child(icon(Icon::Branch, 10.0))
                        .child(text(move || store.head_name()).text_size(px(11.0)).truncate().min_w(px(0.0)))
                        .child(
                            // The work in progress, as a dot.
                            view()
                                .size(px(6.0))
                                .rounded_full()
                                .bg(t::modified)
                                .style_when(move || store.change_count() == 0, |s| s.hidden()),
                        ),
                ),
        )
        .child(
            // Close, shown on the tab under the pointer.
            icon_button(Icon::Close, "Close repository", move || ws.close(id))
                .size(px(20.0))
                .opacity(0.0)
                .group_hover(|s| s.opacity(1.0))
                .focus_visible(|s| s.opacity(1.0)),
        )
}

pub fn rail() -> impl IntoElement {
    let ws = workspace();
    // ⌘1 … ⌘9 show the tabs; ⌘O opens a repository.
    for n in 1..=9_usize {
        on_key(&format!("mod+{n}"), move |_| ws.show_nth(n - 1));
    }
    on_key("mod+o", move |_| ws.pick());
    view()
        .w(px(t::RAIL_W))
        .flex_shrink_0()
        .bg(t::rail)
        .pt(move || title_bar().top.max(px(t::TOOLBAR_H)))
        .window_drag(true)
        .child(
            text("REPOSITORIES")
                .px_4()
                .pb_2()
                .text_size(px(10.5))
                .font_weight(FontWeight::SEMIBOLD)
                .letter_spacing(px(0.7))
                .text_color(move || theme().muted_foreground),
        )
        .child(
            scroll().flex_1().child(view().gap_0p5().child(each(
                ws.repos,
                |r: &Repo| r.id,
                move |r, _| tab(ws, r.get_untracked()),
            ))),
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
                .rounded(move || theme().radius)
                .text_color(move || theme().muted_foreground)
                .hover(|s| s.bg(move || theme().secondary).text_color(move || theme().foreground))
                .child(
                    view()
                        .size(px(26.0))
                        .items_center()
                        .justify_center()
                        .rounded(px(7.0))
                        .border_1()
                        .border_dashed()
                        .border_color(move || theme().input)
                        .child(icon(Icon::Plus, 14.0)),
                )
                .child(text("Open repository").text_sm()),
        )
}
