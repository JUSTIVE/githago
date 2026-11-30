//! The right pane: the work in progress, split into unstaged and staged
//! files, and the commit composer under them.

use nsh_base::{button, input, theme};
use nsh_core::prelude::*;

use crate::git::{DiffSource, FileChange};
use crate::shell::details::file_label;
use crate::store::{FileView, Store, store};
use crate::ui::controls::{icon_button, segment, text_button};
use crate::ui::icons::{Icon, icon};
use crate::ui::theme as t;

const SUMMARY_MAX: usize = 72;

/// Which list a file is in, and so what its action does.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Unstaged,
    Staged,
}

impl Side {
    fn act(self, store: Store, paths: Vec<String>) {
        match self {
            Side::Unstaged => store.stage(paths),
            Side::Staged => store.unstage(paths),
        }
    }

    fn file_action(self) -> &'static str {
        match self {
            Side::Unstaged => "Stage File",
            Side::Staged => "Unstage File",
        }
    }
}

fn file_row(store: Store, side: Side, file: FileChange) -> impl IntoElement {
    let path = file.path.clone();
    let source = DiffSource::of_file(&file, side == Side::Staged);
    let open = source.clone();
    let selected = move || store.diff.with(|d| d.as_ref() == Some(&source));
    view()
        .group()
        .flex_row()
        .items_center()
        .gap_2()
        .h(px(26.0))
        .pl_3()
        .pr_2()
        .role(AccessibilityRole::Button)
        .label(file.path.clone())
        .on_press(move || store.open_diff(open.clone()))
        .hover(|s| s.bg(move || theme().muted))
        .style_with(move |s| if selected() { s.bg(t::selection()) } else { s })
        .child(file_label(&file))
        .child(
            // Shown while the row is hovered or the button has the keyboard.
            text_button(side.file_action(), side == Side::Unstaged, move || side.act(store, vec![path.clone()]))
                .h(px(20.0))
                .disabled(move || store.busy.get())
                .opacity(0.0)
                .group_hover(|s| s.opacity(1.0))
                .focus_visible(|s| s.opacity(1.0)),
        )
}

/// A collapsible list of files with a title, a count and an action on all.
fn file_group(store: Store, side: Side, files: Memo<Vec<FileChange>>, open: Signal<bool>) -> impl IntoElement {
    let (title, action) = match side {
        Side::Unstaged => ("Unstaged Files", "Stage All Changes"),
        Side::Staged => ("Staged Files", "Unstage All"),
    };
    view()
        .child(
            view()
                .flex_row()
                .items_center()
                .h(px(34.0))
                .px_2()
                .gap_1p5()
                .child(
                    button()
                        .on_press(move || open.update(|o| *o = !*o))
                        .accessibility_label(title)
                        .flex_1()
                        .flex_row()
                        .items_center()
                        .gap_1p5()
                        .child(
                            when(open, || icon(Icon::ChevronDown, 12.0)).otherwise(|| icon(Icon::ChevronRight, 12.0)),
                        )
                        .child(text(move || format!("{title} ({})", files.with(Vec::len))).text_sm()),
                )
                .child(
                    text_button(action, side == Side::Unstaged, move || side.act(store, Vec::new()))
                        .disabled(move || store.busy.get())
                        .style_when(move || files.with(Vec::is_empty), |s| s.hidden()),
                ),
        )
        .child(
            view().style_when(move || !open.get(), |s| s.hidden()).child(each(
                files,
                |f: &FileChange| f.path.clone(),
                move |f, _| file_row(store, side, f.get_untracked()),
            )),
        )
}

fn composer(store: Store) -> impl IntoElement {
    let left = move || SUMMARY_MAX as i64 - store.summary.with(|s| s.chars().count() as i64);
    view()
        .flex_shrink_0()
        .border_t_1()
        .border_color(move || theme().border)
        .p_3()
        .gap_2()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_1()
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_1p5()
                        .px_2()
                        .h(px(28.0))
                        .border_b(px(2.0))
                        .border_color(move || theme().primary)
                        .child(icon(Icon::Commit, 15.0))
                        .child(text("Commit").text_sm().font_weight(FontWeight::MEDIUM)),
                )
                .child(icon_button(Icon::Stash, "Stash changes", || {}))
                .child(icon_button(Icon::Cloud, "Share patch", || {})),
        )
        .child(
            button()
                .on_press(move || store.toggle_amend())
                .role(AccessibilityRole::Checkbox)
                .accessibility_label("Amend previous commit")
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    view()
                        .size(px(14.0))
                        .items_center()
                        .justify_center()
                        .rounded(px(4.0))
                        .bg(move || theme().input)
                        .style_with(move |s| if store.amend.get() { s.bg(move || theme().primary) } else { s })
                        .child(
                            icon(Icon::Check, 11.0)
                                .text_color(move || theme().primary_foreground)
                                .style_when(move || !store.amend.get(), |s| s.hidden()),
                        ),
                )
                .child(text("Amend previous commit").text_sm()),
        )
        .child(
            view()
                .rounded(move || theme().radius)
                .bg(move || theme().secondary)
                .border_1()
                .border_color(move || theme().secondary)
                .focus_within(|s| s.border_color(move || theme().ring).bg(move || theme().background))
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .pr_2()
                        .child(
                            input()
                                .value(move || store.summary.get())
                                .on_change(move |text: &str| store.summary.set(text.to_owned()))
                                .placeholder("Commit summary")
                                .on_submit(move |_: &str| store.commit())
                                .placeholder_color(|| color(theme().muted_foreground))
                                .flex_1()
                                .h(px(34.0))
                                .px_3()
                                .text_size(px(15.0)),
                        )
                        .child(
                            text(move || left().to_string())
                                .text_sm()
                                .tabular_nums()
                                .text_color(move || if left() < 0 { theme().destructive } else { theme().muted_foreground }),
                        ),
                )
                .child(
                    input()
                        .value(move || store.description.get())
                        .on_change(move |text: &str| store.description.set(text.to_owned()))
                        .placeholder("Description")
                        .placeholder_color(|| color(theme().muted_foreground))
                        .multiline(true)
                        .h(px(110.0))
                        .px_3()
                        .py_1()
                        .text_sm(),
                ),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_1()
                .text_color(move || theme().muted_foreground)
                .child(icon(Icon::ChevronRight, 12.0))
                .child(text("Commit options").text_sm()),
        )
        .child(
            text_button(
                move || {
                    let staged = store.snapshot.with(|s| s.staged.len());
                    SharedString::from(match (store.busy.get(), store.amend.get(), staged) {
                        (true, _, _) => "Working…".to_owned(),
                        (_, true, _) => "Amend Previous Commit".to_owned(),
                        (_, _, 0) => "Stage changes to commit".to_owned(),
                        (_, _, 1) => "Commit changes to 1 file".to_owned(),
                        (_, _, n) => format!("Commit changes to {n} files"),
                    })
                },
                true,
                move || store.commit(),
            )
            .h(px(34.0))
            .disabled(move || !store.can_commit()),
        )
}

pub fn changes() -> impl IntoElement {
    let store = store();
    on_key("mod+enter", move |_| store.commit());
    let unstaged = computed(move || store.snapshot.with(|s| s.unstaged.clone()));
    let staged = computed(move || store.snapshot.with(|s| s.staged.clone()));
    let unstaged_open = signal(true);
    let staged_open = signal(true);
    view()
        .w(px(t::CHANGES_W))
        .flex_1()
        .flex_shrink_0()
        .bg(move || theme().background)
        .border_l_1()
        .border_color(move || theme().border)
        .child(
            view()
                .h(px(30.0))
                .flex_shrink_0()
                .flex_row()
                .items_center()
                .gap_2()
                .px_2()
                .border_b_1()
                .border_color(move || theme().border)
                .child(icon_button(Icon::Trash, "Discard all changes", || {}).text_color(move || theme().destructive))
                .child(
                    view()
                        .flex_1()
                        .flex_row()
                        .items_center()
                        .justify_center()
                        .gap_1p5()
                        .child(text(move || format!("{} file changes on", store.change_count())).text_sm())
                        .child(
                            view()
                                .px_1p5()
                                .rounded(px(4.0))
                                .bg(t::ref_chip)
                                .child(text(move || store.head_name()).text_sm().font_weight(FontWeight::MEDIUM).text_color(t::ref_chip_ink)),
                        ),
                ),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .h(px(36.0))
                .px_2()
                .child(icon_button(Icon::Sort, "Sort", || {}))
                .child(
                    view()
                        .flex_1()
                        .flex_row()
                        .justify_center()
                        .gap_1()
                        .child(segment(Icon::List, "Path", move || store.file_view.get() == FileView::Path, move || {
                            store.file_view.set(FileView::Path);
                        }))
                        .child(segment(Icon::Tree, "Tree", move || store.file_view.get() == FileView::Tree, move || {
                            store.file_view.set(FileView::Tree);
                        })),
                )
                .child(view().w(px(24.0))),
        )
        .child(
            scroll().flex_1().child(
                view()
                    .pb_2()
                    .child(file_group(store, Side::Unstaged, unstaged, unstaged_open))
                    .child(view().h(px(1.0)).mx_2().bg(move || theme().border))
                    .child(file_group(store, Side::Staged, staged, staged_open)),
            ),
        )
        .child(composer(store))
}
