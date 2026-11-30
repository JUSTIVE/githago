//! The right pane: the work in progress, split into unstaged and staged
//! files, and the commit composer under them.

use nsh_base::{button, theme};
use nsh_core::prelude::*;

use crate::git::{DiffSource, FileChange};
use crate::shell::details::file_label;
use crate::store::{FileView, Store, store};
use crate::ui::controls::{SMALL, icon_button, metro_input, segment, text_button};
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
        Side::Unstaged => ("unstaged files", "Stage All Changes"),
        Side::Staged => ("staged files", "Unstage All"),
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
        .px_3()
        .pt_2()
        .pb_3()
        .gap_2()
        .child(
            nsh_metro::check_box(move || store.amend.get())
                .label("amend previous commit")
                .on_change(move |_| store.toggle_amend()),
        )
        .child(
            view()
                .relative()
                .child(
                    metro_input("commit summary")
                        .value(move || store.summary.get())
                        .on_change(move |text: &str| store.summary.set(text.to_owned()))
                        .on_submit(move |_: &str| store.commit())
                        .h(px(34.0))
                        .pr(px(36.0))
                        .text_size(px(15.0)),
                )
                .child(
                    text(move || left().to_string())
                        .absolute()
                        .right(px(8.0))
                        .top(px(9.0))
                        .text_size(px(SMALL))
                        .tabular_nums()
                        .text_color(move || if left() < 0 { theme().destructive } else { color(t::field_ink()).opacity(0.5).into() }),
                ),
        )
        .child(
            metro_input("description")
                .value(move || store.description.get())
                .on_change(move |text: &str| store.description.set(text.to_owned()))
                .multiline(true)
                .h(px(96.0))
                .py_1(),
        )
        .child(
            text_button(
                move || {
                    let staged = store.snapshot.with(|s| s.staged.len());
                    SharedString::from(match (store.busy.get(), store.amend.get(), staged) {
                        (true, _, _) => "working…".to_owned(),
                        (_, true, _) => "Amend Commit".to_owned(),
                        (_, _, 0) => "Stage changes to commit".to_owned(),
                        (_, _, 1) => "Commit changes to 1 file".to_owned(),
                        (_, _, n) => format!("Commit changes to {n} files"),
                    })
                },
                true,
                move || store.commit(),
            )
            .h(px(36.0))
            .disabled(move || !store.can_commit()),
        )
}

pub fn changes() -> AnyElement {
    let store = store();
    on_key("mod+enter", move |_| store.commit());
    let unstaged = computed(move || store.snapshot.with(|s| s.unstaged.clone()));
    let staged = computed(move || store.snapshot.with(|s| s.staged.clone()));
    let unstaged_open = signal(true);
    let staged_open = signal(true);
    view()
        .flex_1()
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
                                .rounded(px(3.0))
                                .bg(t::ref_chip)
                                .child(text(move || store.head_name()).text_sm()),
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
                        .child(segment("Path", move || store.file_view.get() == FileView::Path, move || {
                            store.file_view.set(FileView::Path);
                        }))
                        .child(segment("Tree", move || store.file_view.get() == FileView::Tree, move || {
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
        .into_element()
}
