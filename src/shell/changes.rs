//! The right pane: the work in progress, split into unstaged and staged
//! files, and the commit composer under them. A clean tree says so.

use nsh_base::{alert_dialog, input, theme};
use nsh_core::prelude::*;

use crate::git::{Change, DiffSource, Discard, FileChange};
use crate::shell::details::{file_list, first_files, glyph_of, pane_header, path_of, show_all};
use crate::store::{FileView, Store, store};
use crate::ui::controls::{tracks_editing, 
    Size, Variant, button, checkbox, empty_state, file_row_bound, glide, icon_button, icon_button_bound, section_header, segment, skeleton,
    skeleton_bar,
};
use crate::ui::icons::Icon;
use crate::ui::theme::{self as t, motion, radius, size, typography::Type};

const SUMMARY_MAX: usize = 72;

/// Which list a file is in, and so what its action does.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Unstaged,
    Staged,
}

impl Side {
    fn act(self, store: Store, paths: Vec<String>) {
        // The user's doing: the row leaves one group and the groups reflow.
        glide(motion::BASE);
        match self {
            Side::Unstaged => store.stage(paths),
            Side::Staged => store.unstage(paths),
        }
    }
}

/// "a.txt", "a.txt and b.txt", "a.txt, b.txt and 3 more files".
fn name_files(paths: &[&str]) -> String {
    const SHOWN: usize = 5;
    match paths {
        [] => "no files".to_owned(),
        [one] => (*one).to_owned(),
        _ if paths.len() <= SHOWN => format!("{} and {}", paths[..paths.len() - 1].join(", "), paths[paths.len() - 1]),
        _ => format!("{} and {} more files", paths[..SHOWN].join(", "), paths.len() - SHOWN),
    }
}

/// Asks before Discard throws `discard`'s changes away, naming the files;
/// a copy goes on the stash list first, which the alert says.
pub fn confirm_discard(store: Store, discard: Discard) {
    let (title, lost) = if discard.all {
        let mut paths: Vec<String> = store.snapshot.with_untracked(|s| s.staged.iter().chain(&s.unstaged).map(|f| f.path.clone()).collect());
        paths.sort();
        paths.dedup();
        let names: Vec<&str> = paths.iter().map(String::as_str).collect();
        let n = names.len();
        (
            if n == 1 { "Discard all changes to 1 file?".to_owned() } else { format!("Discard all changes to {n} files?") },
            format!("Every change to {}, staged or not, is thrown away; new files are deleted.", name_files(&names)),
        )
    } else {
        let names: Vec<&str> = discard.files.iter().map(|(p, _)| p.as_str()).collect();
        let new: Vec<&str> = discard.files.iter().filter(|(_, u)| *u).map(|(p, _)| p.as_str()).collect();
        let lost = if new.len() == names.len() {
            format!("{} {} deleted.", name_files(&new), if new.len() == 1 { "is" } else { "are" })
        } else {
            format!("The unstaged changes to {} are thrown away; staged changes stay.", name_files(&names))
        };
        (format!("Discard changes to {}?", name_files(&names)), lost)
    };
    let description = format!("{lost} A copy goes on the stash list as “{}”: apply it there to get them back.", discard.message());
    spawn(async move {
        let answer =
            alert_dialog().title(title).description(description).cancel("cancel", "Cancel").destructive("ok", "Discard").show().await;
        if matches!(answer, Ok(r) if r.action.as_deref() == Some("ok")) {
            glide(motion::BASE);
            store.discard(discard);
        }
    });
}

fn change_row(store: Store, side: Side, file: Memo<Option<FileChange>>) -> nsh_base::ButtonElement {
    let path = path_of(file);
    let source = computed(move || file.with(|f| f.as_ref().map(|f| DiffSource::of_file(f, side == Side::Staged))));
    let (glyph, tone) = glyph_of(file);
    let (action_glyph, verb) = match side {
        Side::Unstaged => (Icon::Plus, "Stage"),
        Side::Staged => (Icon::Minus, "Unstage"),
    };
    let action = icon_button_bound(action_glyph, move || SharedString::from(format!("{verb} {}", path())), move || {
        side.act(store, vec![path().to_string()]);
    })
    .disabled(move || store.busy.get());
    let mut actions = Vec::new();
    // A conflicted file is resolved, not discarded.
    if side == Side::Unstaged {
        let conflicted = move || file.with(|f| f.as_ref().is_some_and(|f| f.change == Change::Conflicted));
        actions.push(
            icon_button_bound(Icon::Trash, move || SharedString::from(format!("Discard changes to {}", path())), move || {
                if let Some(f) = file.get_untracked() {
                    confirm_discard(store, Discard { files: vec![(f.path, f.change == Change::Untracked)], all: false });
                }
            })
            .disabled(move || store.busy.get())
            .style_when(conflicted, Styled::hidden),
        );
    }
    actions.push(action);
    file_row_bound(
        glyph,
        tone,
        path,
        move || source.with(|s| s.is_some() && store.diff.with(|d| d == s)),
        move || {
            if let Some(source) = source.get_untracked() {
                store.open_diff(source);
            }
        },
        actions,
    )
}

/// Two skeleton rows, for a group before the first read.
fn skeleton_rows() -> impl IntoElement {
    skeleton(view().children([0.55, 0.38].map(|w| {
        view()
            .flex_row()
            .items_center()
            .gap_2()
            .h(px(size::LIST_ROW))
            .px_3()
            .child(view().size(px(size::GLYPH_SM)).rounded(radius::sm()).bg(t::skeleton))
            .child(skeleton_bar(percentage(w)))
    })))
}

/// A collapsible list of files with a title, a count and an action on all.
fn file_group(store: Store, side: Side, files: Memo<Vec<FileChange>>, open: Signal<bool>) -> impl IntoElement {
    let (title, action) = match side {
        Side::Unstaged => ("UNSTAGED FILES", "Stage all"),
        Side::Staged => ("STAGED FILES", "Unstage all"),
    };
    let all = signal(false);
    view()
        .pb_2()
        .child(
            view()
                .flex_row()
                .items_center()
                .pr_3()
                .child(section_header(title, move || files.with(Vec::len), open, true).flex_1())
                .child(
                    button(action, Variant::Ghost, Size::Sm, move || side.act(store, Vec::new()))
                        .disabled(move || store.busy.get())
                        .style_when(move || files.with(Vec::is_empty), Styled::hidden),
                ),
        )
        .child(
            view()
                .style_when(move || !open.get(), Styled::hidden)
                .child(when(move || !store.loaded.get(), skeleton_rows))
                .child(file_list(first_files(files, all), move |f| change_row(store, side, f)))
                .child(show_all(files, all)),
        )
}

/// What the commit button says, and so why it is disabled.
fn commit_label(store: Store) -> SharedString {
    let staged = store.snapshot.with(|s| s.staged.len());
    let summary = store.summary.with(|s| !s.trim().is_empty());
    SharedString::from(match (store.busy.get(), store.amend.get(), staged, summary) {
        (true, _, _, _) => "Committing…".to_owned(),
        (_, true, _, _) => "Amend last commit".to_owned(),
        (_, _, 0, _) => "Stage files to commit".to_owned(),
        (_, _, _, false) => "Write a summary to commit".to_owned(),
        (_, _, 1, true) => "Commit 1 file".to_owned(),
        (_, _, n, true) => format!("Commit {n} files"),
    })
}

fn composer(store: Store) -> impl IntoElement {
    let left = move || SUMMARY_MAX as i64 - store.summary.with(|s| s.chars().count() as i64);
    let commit = button(move || commit_label(store), Variant::Primary, Size::Lg, move || {
        glide(motion::BASE);
        store.commit();
    })
    .disabled(move || !store.can_commit())
    .style_when(move || store.busy.get(), |s| s.opacity(0.85));
    view()
        .flex_shrink_0()
        .border_t_1()
        .border_color(move || theme().border)
        .p_3()
        .gap_2()
        .child(checkbox("Amend previous commit", move || store.amend.get(), move |_| store.toggle_amend()))
        .child(
            view()
                .rounded(radius::md())
                .bg(move || theme().secondary)
                .border_1()
                .border_color(move || theme().secondary)
                .transition_colors()
                .duration(motion::INSTANT)
                .focus_within(|s| s.border_color(move || theme().ring).bg(move || theme().background))
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .pr_3()
                        .child(
                            tracks_editing(input())
                                .value(move || store.summary.get())
                                .on_change(move |text: &str| store.summary.set(text.to_owned()))
                                .placeholder("Commit summary")
                                .on_submit(move |_: &str| store.commit())
                                .placeholder_color(|| color(theme().muted_foreground))
                                .caret_color(|| color(theme().primary))
                                .flex_1()
                                .h(px(size::LG))
                                .px_3()
                                .text_sm(),
                        )
                        .child(
                            Type::Meta
                                .apply(text(move || left().to_string()))
                                .tabular_nums()
                                .label(move || SharedString::from(format!("{} characters left", left())))
                                .text_color(move || if left() < 0 { theme().destructive } else { theme().muted_foreground }),
                        ),
                )
                .child(
                    tracks_editing(input())
                        .value(move || store.description.get())
                        .on_change(move |text: &str| store.description.set(text.to_owned()))
                        .placeholder("Description")
                        .placeholder_color(|| color(theme().muted_foreground))
                        .caret_color(|| color(theme().primary))
                        .multiline(true)
                        .h(px(96.0))
                        .px_3()
                        .py_1()
                        .text_sm(),
                ),
        )
        .child(commit.w_full())
}

pub fn changes() -> impl IntoElement {
    let store = store();
    let prefs = crate::prefs::prefs();
    on_key("mod+enter", move |_| {
        if !prefs.shown.get_untracked() {
            store.commit();
        }
    });
    let unstaged = computed(move || store.snapshot.with(|s| s.unstaged.clone()));
    let staged = computed(move || store.snapshot.with(|s| s.staged.clone()));
    let unstaged_open = signal(true);
    let staged_open = signal(true);
    let count = move || store.change_count();
    // Nothing to commit (and not amending): the groups and the composer go.
    let clean = computed(move || store.loaded.get() && count() == 0 && !store.amend.get());
    // Coming back from a commit's details: a cross-fade.
    let arrive = motion().entering(motion::fade());
    view()
        .w(px(t::CHANGES_W))
        .flex_1()
        .flex_shrink_0()
        .bind_motion(&arrive)
        .bg(move || theme().background)
        .border_l_1()
        .border_color(move || theme().border)
        .child(
            pane_header(false)
                .gap(px(6.0))
                .child(Type::Heading.apply(text("Changes")))
                .child(
                    Type::Meta
                        .apply(text(move || match count() {
                            1 => "1 file".to_owned(),
                            n => format!("{n} files"),
                        }))
                        .tabular_nums()
                        .style_when(move || count() == 0, Styled::hidden),
                )
                .child(view().flex_1())
                .child(segment(Icon::List, "Path", move || store.file_view.get() == FileView::Path, move || {
                    store.file_view.set(FileView::Path);
                }))
                .child(segment(Icon::Tree, "Tree", move || store.file_view.get() == FileView::Tree, move || {
                    store.file_view.set(FileView::Tree);
                }))
                .child(
                    icon_button(Icon::Trash, "Discard all changes", move || {
                        let files = store.snapshot.with_untracked(|s| {
                            s.unstaged.iter().map(|f| (f.path.clone(), f.change == Change::Untracked)).collect::<Vec<_>>()
                        });
                        confirm_discard(store, Discard { files, all: true });
                    })
                    .disabled(move || store.busy.get() || count() == 0)
                    .ml_1(),
                ),
        )
        .child(when(
            move || clean.get(),
            move || {
                let arrive = motion().entering(motion::rise());
                empty_state(
                    "Working tree clean",
                    Type::Title,
                    move || SharedString::from(format!("Nothing to commit on {}.", store.head_name())),
                    None,
                )
                .bind_motion(&arrive)
            },
        ))
        .child(
            view()
                .flex_1()
                .min_h(px(0.0))
                .style_when(move || clean.get(), Styled::hidden)
                .child(
                    scroll().flex_1().child(
                        view()
                            .pb_2()
                            .child(file_group(store, Side::Unstaged, unstaged, unstaged_open))
                            .child(file_group(store, Side::Staged, staged, staged_open)),
                    ),
                )
                .child(view().style_when(move || !store.loaded.get(), Styled::hidden).child(composer(store))),
        )
}
