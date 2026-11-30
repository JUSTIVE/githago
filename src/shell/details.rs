//! The right pane while a commit is selected: its message, author, ids
//! and the files it changed. A file opens its diff in the middle pane.

use nsh_base::{button, theme};
use nsh_core::prelude::*;

use crate::git::{Change, Commit, DiffSource, FileChange};
use crate::shell::history::format_date;
use crate::store::{Load, Store, store};
use crate::ui::controls::{avatar, icon_button, text_button};
use crate::ui::icons::{Icon, icon};
use crate::ui::theme as t;

pub(super) fn change_glyph(change: Change) -> (Icon, fn() -> AdaptiveColor) {
    match change {
        Change::Added | Change::Untracked => (Icon::Plus, t::added),
        Change::Deleted | Change::Conflicted => (Icon::Minus, t::deleted),
        Change::Modified | Change::Renamed => (Icon::Pencil, t::modified),
    }
}

/// A file's glyph, directory and name: the body of a file row.
pub(super) fn file_label(file: &FileChange) -> View {
    let (glyph, tone) = change_glyph(file.change);
    let (dir, name) = match file.path.rfind('/') {
        Some(i) => (file.path[..=i].to_owned(), file.path[i + 1..].to_owned()),
        None => (String::new(), file.path.clone()),
    };
    view()
        .flex_1()
        .min_w(px(0.0))
        .flex_row()
        .items_center()
        .gap_2()
        .child(icon(glyph, 13.0).text_color(tone))
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .flex_row()
                .child(text(dir).flex_shrink(1.0).min_w(px(0.0)).truncate().text_sm().text_color(move || theme().muted_foreground))
                .child(text(name).flex_shrink_0().text_sm()),
        )
}

fn file_row(store: Store, commit: Commit, file: FileChange) -> impl IntoElement {
    let source = DiffSource::Commit { id: commit.id, parent: commit.parents.first().cloned(), path: Some(file.path.clone()) };
    let open = source.clone();
    let selected = move || store.diff.with(|d| d.as_ref() == Some(&source));
    button()
        .on_press(move || store.open_diff(open.clone()))
        .accessibility_label(file.path.clone())
        .flex_row()
        .items_center()
        .h(px(26.0))
        .px_3()
        .hover(|s| s.bg(move || theme().muted))
        .style_with(move |s| if selected() { s.bg(t::selection()) } else { s })
        .child(file_label(&file))
}

fn body(store: Store, commit: Commit) -> impl IntoElement {
    let id = commit.id.clone();
    let all = DiffSource::Commit { id: commit.id.clone(), parent: commit.parents.first().cloned(), path: None };
    let parents = commit.parents.iter().map(|p| p[..p.len().min(7)].to_owned()).collect::<Vec<_>>().join(" ");
    let message = move || match store.detail.get() {
        Load::Ready(d) => d.message,
        _ => String::new(),
    };
    let files = computed(move || match store.detail.get() {
        Load::Ready(d) => d.files,
        _ => Vec::new(),
    });
    let state = move || match store.detail.get() {
        Load::Loading => Some(SharedString::from("Loading…")),
        Load::Failed(e) => Some(e),
        Load::Ready(_) => None,
    };
    let row_commit = commit.clone();
    // One scroll for the message and the files: a long message must not
    // push the files out of reach.
    scroll().flex_1().child(
        view()
        .child(
            view()
                .p_3()
                .gap_3()
                .border_b_1()
                .border_color(move || theme().border)
                .child(
                    text(move || message().lines().next().unwrap_or_default().to_owned())
                        .text_size(px(15.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .selectable(true),
                )
                .child(
                    text(move || {
                        let m = message();
                        m.split_once('\n').map(|(_, rest)| rest.trim().to_owned()).unwrap_or_default()
                    })
                    .text_sm()
                    .selectable(true)
                    .text_color(move || theme().muted_foreground)
                    .style_when(move || !message().contains('\n'), |s| s.hidden()),
                )
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(avatar(&commit.author, &commit.email, 28.0))
                        .child(
                            view()
                                .flex_1()
                                .min_w(px(0.0))
                                .child(text(commit.author.clone()).text_sm().font_weight(FontWeight::MEDIUM))
                                .child(
                                    text(format!("authored {}", format_date(commit.time)))
                                        .text_xs()
                                        .text_color(move || theme().muted_foreground),
                                ),
                        ),
                )
                .child(
                    view()
                        .flex_row()
                        .gap_3()
                        .child(text(format!("commit {}", &id[..id.len().min(7)])).text_xs().selectable(true))
                        .child(
                            text(if parents.is_empty() { "root commit".to_owned() } else { format!("parent {parents}") })
                                .text_xs()
                                .text_color(move || theme().muted_foreground),
                        ),
                ),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .h(px(36.0))
                .px_3()
                .child(text(move || format!("{} changed files", files.with(Vec::len))).flex_1().text_sm())
                .child(text_button("View all changes", false, move || store.open_diff(all.clone()))),
        )
        .child(
            view()
                .pb_2()
                .child(when(move || state().is_some(), move || {
                    text(move || state().unwrap_or_default()).px_3().text_sm().text_color(move || theme().muted_foreground)
                }))
                .child(each(files, |f: &FileChange| f.path.clone(), move |f, _| {
                    file_row(store, row_commit.clone(), f.get_untracked())
                })),
        ),
    )
}

pub fn details() -> impl IntoElement {
    let store = store();
    let commit = computed(move || store.selected.get().and_then(|i| store.commit_at(i)));
    view()
        .w(px(t::CHANGES_W))
        .flex_1()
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
                .child(icon_button(Icon::Close, "Back to work in progress", move || store.select(None)))
                .child(text("Commit").text_sm().font_weight(FontWeight::MEDIUM)),
        )
        // The body is made again for each commit: its texts are the commit's.
        .child(dynamic(move || match commit.get() {
            Some(c) => untracked(|| body(store, c)).into_element(),
            None => view().into_element(),
        }))
}
