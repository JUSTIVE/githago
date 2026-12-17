//! The right pane: the work in progress, split into unstaged and staged
//! files, and the commit composer under them. A clean tree says so.

use nsh_base::{alert_dialog, input, theme};
use nsh_core::prelude::*;

use crate::git::{Change, DiffSource, Discard, FileChange};
use crate::hunks::Take;
use crate::keymap::CommandId;
use crate::shell::KeyRefs;
use crate::shell::details::{Leaving, file_list, first_files, glyph_of, pane_header, path_of, show_all, tree_list};
use crate::store::{FileGroup, FileView, Store, store};
use crate::ui::controls::{
    Size, Variant, button, checkbox, empty_state, file_row_at, glide, hint_bound, icon_button, icon_button_bound, keep_place_on_zoom,
    section_header, segment_compact, skeleton, skeleton_bar, tracks_editing,
};
use crate::ui::icons::Icon;
use crate::ui::theme::{self as t, motion, radius, size, typography::Type};
use crate::ui::theme::{zpx, zpx_text};

const SUMMARY_MAX: usize = 72;

/// Which list a file is in, and so what its action does.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Conflicted,
    Unstaged,
    Staged,
}

impl Side {
    /// Its list's folders, as the store keeps them.
    fn group(self) -> FileGroup {
        match self {
            Side::Conflicted => FileGroup::Conflicted,
            Side::Unstaged => FileGroup::Unstaged,
            Side::Staged => FileGroup::Staged,
        }
    }

    fn act(self, store: Store, paths: Vec<String>) {
        // The user's doing: the row leaves one group and the groups reflow.
        glide(motion::BASE);
        match self {
            Side::Unstaged => store.stage(paths),
            Side::Staged => store.unstage(paths),
            Side::Conflicted => paths.into_iter().for_each(|p| store.mark_resolved(p)),
        }
    }
}

/// Where the keyboard goes when a conflicted row's action moves it out
/// of its group: the conflicted row now at its place, else the last one,
/// else the first UNSTAGED row, else the UNSTAGED header.
#[derive(Clone, Copy)]
struct RowFocusing {
    /// The conflicted (`true`) and unstaged rows, by path.
    rows: Stored<KeyRefs<(bool, String)>>,
    header: ElementRef,
    /// A conflicted row acted on: its path and place in the group.
    pending: Stored<Option<(String, usize)>>,
}

impl RowFocusing {
    fn new() -> Self {
        Self { rows: stored(KeyRefs::default()), header: element_ref(), pending: stored(None) }
    }

    /// A conflicted row's action, on `path`, at its place in `conflicted`.
    fn acting(self, path: &str, conflicted: &[FileChange]) {
        let at = conflicted.iter().position(|f| f.path == path).unwrap_or(0);
        self.pending.replace(Some((path.to_owned(), at)));
    }

    /// The group is read again: if the row acted on left it, the focus
    /// moves on.
    fn follow(self, conflicted: Memo<Vec<FileChange>>, unstaged: Memo<Vec<FileChange>>) {
        effect(move || {
            let paths: Vec<String> = conflicted.with(|c| c.iter().map(|f| f.path.clone()).collect());
            let Some((gone, at)) = self.pending.with(|p| p.clone()) else { return };
            if paths.contains(&gone) {
                return;
            }
            self.pending.replace(None);
            let next = paths.get(at).or_else(|| paths.last()).cloned();
            let first = untracked(|| unstaged.with(|u| u.first().map(|f| f.path.clone())));
            set_timeout(std::time::Duration::ZERO, move || {
                let row = self.rows.try_with(|r| next.and_then(|p| r.get(&(true, p))).or_else(|| first.and_then(|p| r.get(&(false, p)))));
                match row.flatten() {
                    Some(row) => row.focus(),
                    None => self.header.focus(),
                }
            });
        });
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

/// The header's width (points at 100 %) under which the files count goes.
const HEADER_COUNT: f32 = 330.0;
/// ... and under which the Path / Tree segments are their glyphs alone.
const HEADER_WORDS: f32 = 290.0;

/// Asks before Discard throws `discard`'s changes away, naming the files;
/// a copy goes on the stash list first, which the alert says.
pub fn confirm_discard(store: Store, discard: Discard) {
    confirm_discard_then(store, discard, || {});
}

/// [`confirm_discard`], `going` run once it goes ahead, just before it
/// starts (never when cancelled).
fn confirm_discard_then(store: Store, discard: Discard, going: impl FnOnce() + 'static) {
    let (title, lost) = if discard.all {
        let mut paths: Vec<String> =
            store.snapshot.with_untracked(|s| s.staged.iter().chain(&s.unstaged).map(|f| f.path.clone()).collect());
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
            going();
            glide(motion::BASE);
            store.discard(discard);
        }
    });
}

/// Mark resolved: at once while no conflict markers are left in the file,
/// else after a plain confirm that says they will be staged. `committed`
/// runs once it goes ahead, just before it starts (never when cancelled).
pub fn confirm_mark_resolved(store: Store, path: String, committed: impl FnOnce(&str) + 'static) {
    if store.busy.get_untracked() {
        return;
    }
    let root = store.snapshot.with_untracked(|s| s.root.clone());
    spawn(async move {
        let at = path.clone();
        let left = blocking(move || crate::operation::conflicts_in(&root, &at)).await.unwrap_or(0);
        if left > 0 {
            let name = path.rsplit('/').next().unwrap_or(&path).to_owned();
            let conflicts = if left == 1 { "1 conflict".to_owned() } else { format!("{left} conflicts") };
            let answer = alert_dialog()
                .title(format!("{name} still has {conflicts}. Mark it resolved?"))
                .description("It is staged with the conflict markers in it.")
                .cancel("cancel", "Cancel")
                .action("ok", "Mark resolved")
                .show()
                .await;
            if !matches!(answer, Ok(r) if r.action.as_deref() == Some("ok")) {
                return;
            }
        }
        committed(&path);
        glide(motion::BASE);
        store.mark_resolved(path);
    });
}

/// Takes `side` (its name, `main`) of conflicted `path` whole: at once
/// while the file is as git wrote it (`operation::edited_since_stop`
/// compares it with the conflict git writes from the index stages), else
/// after a red confirm, as the user's edits since are replaced.
/// `committed` runs once it goes ahead, just before it starts.
pub fn confirm_take(store: Store, path: String, take: Take, side: String, committed: impl FnOnce(&str) + 'static) {
    if store.busy.get_untracked() {
        return;
    }
    let root = store.snapshot.with_untracked(|s| s.root.clone());
    spawn(async move {
        let at = path.clone();
        // The file's id as checked: the take refuses if it changes before
        // it runs (an editor's save), unless the user agreed to replace it.
        let (edited, id) = blocking(move || {
            let edited = crate::operation::edited_since_stop(&root, &at);
            (edited, crate::operation::file_id(&root, &at))
        })
        .await
        .unwrap_or((true, None));
        let mut expected = id;
        if edited {
            expected = None;
            let name = path.rsplit('/').next().unwrap_or(&path).to_owned();
            let answer = alert_dialog()
                .title(format!("Replace your edits to {name} with {side}'s version?"))
                .description(format!("The file becomes {side}'s version, and is marked resolved."))
                .cancel("cancel", "Cancel")
                .destructive("ok", format!("Take {}", super::diff::cut(&side)))
                .show()
                .await;
            if !matches!(answer, Ok(r) if r.action.as_deref() == Some("ok")) {
                return;
            }
        }
        committed(&path);
        glide(motion::BASE);
        store.take_file(path, take, expected);
    });
}

/// A conflicted file's menu (its [⋯], a right-click, ⌃↩): take a side,
/// open it in an editor, mark it resolved, put its conflict back.
/// `resolving` runs when a Take or Mark resolved goes ahead: the row is
/// about to leave the group.
pub fn resolve_menu(store: Store, path: String, at: Point<Points>, resolving: impl Fn(&str) + Copy + 'static) {
    let root = store.snapshot.with_untracked(|s| s.root.clone());
    let (ours, theirs) = store.operation_untracked().map_or_else(|| ("ours".to_owned(), "theirs".to_owned()), |op| op.sides());
    let resolved = store.progress().resolved.with_untracked(|r| r.contains(&path));
    let busy = store.busy.get_untracked();
    spawn(async move {
        let check = path.clone();
        let deleted = blocking(move || {
            (crate::operation::side_deleted(&root, &check, Take::Ours), crate::operation::side_deleted(&root, &check, Take::Theirs))
        })
        .await
        .unwrap_or((false, false));
        let label = |name: &str, gone: bool| {
            if gone { format!("Take {name}'s version (deleted)") } else { format!("Take {name}'s version") }
        };
        let item = |text: String, f: Box<dyn Fn()>| nsh_core::element::desktop::MenuItem::new(text).disabled(busy).on_select(f);
        let (p1, p2, p3, p4, p5) = (path.clone(), path.clone(), path.clone(), path.clone(), path.clone());
        let (n1, n2) = (ours.clone(), theirs.clone());
        let mut items = vec![
            item(label(&ours, deleted.0), Box::new(move || confirm_take(store, p1.clone(), Take::Ours, n1.clone(), resolving))),
            item(label(&theirs, deleted.1), Box::new(move || confirm_take(store, p2.clone(), Take::Theirs, n2.clone(), resolving))),
            nsh_core::element::desktop::MenuItem::separator(),
            nsh_core::element::desktop::MenuItem::new("Open in editor").on_select(move || store.open_in_editor(&p3)),
            nsh_core::element::desktop::MenuItem::separator(),
            item("Mark resolved".to_owned(), Box::new(move || confirm_mark_resolved(store, p4.clone(), resolving))),
        ];
        if resolved {
            items.push(item("Restore conflict".to_owned(), Box::new(move || store.restore_conflict(p5.clone()))));
        }
        // The file's own menu after them: File History, Blame, Open in
        // Editor, Copy Path.
        items.push(nsh_core::element::desktop::MenuItem::separator());
        let committed = super::file_menu::committed(store, &path);
        items.extend(super::file_menu::items(store, &path, committed));
        nsh_core::element::desktop::popup_menu_at(items, at).await;
    });
}

/// A conflicted file's row: the conflict glyph in `destructive`, heard as
/// "store.rs, conflicted"; [⋯] opens its resolve menu, [✓] marks it
/// resolved. ⌃↩ or a right-click opens the menu too.
/// In a tree while `depth` is `Some` (indented, the name only); the row
/// carries `row_ref`.
fn conflict_row(
    store: Store,
    crowd: Memo<bool>,
    file: Memo<Option<FileChange>>,
    focusing: RowFocusing,
    depth: Option<Memo<usize>>,
    row_ref: ElementRef,
) -> View {
    let path = path_of(file);
    // A resolving action of this row's, gone ahead (its confirm answered):
    // once the row leaves the group, the focus moves on. Opening the menu,
    // a cancelled confirm or Open in editor records nothing.
    // It is handed the path, read at the press: it may run after an
    // await, when this row (and its memos) may be gone.
    let acting = move |p: &str| {
        store.snapshot.with_untracked(|s| {
            let conflicted: Vec<FileChange> = s.unstaged.iter().filter(|f| f.change == Change::Conflicted).cloned().collect();
            focusing.acting(p, &conflicted);
        });
    };
    let source = computed(move || file.with(|f| f.as_ref().map(|f| DiffSource::Conflict(f.path.clone()))));
    let name = move || {
        let p = path();
        SharedString::from(p.rsplit('/').next().unwrap_or(&p).to_owned())
    };
    let more = element_ref();
    let open_menu = move |at: Option<Point<Points>>| {
        let p = path().to_string();
        match at {
            Some(at) => resolve_menu(store, p, at, acting),
            None => {
                spawn(async move {
                    if let Some(place) = more.measure().await {
                        resolve_menu(store, p, Point::new(place.page.x, place.page.y + place.frame.size.height), acting);
                    }
                });
            }
        }
    };
    let actions = vec![
        icon_button_bound(Icon::More, move || SharedString::from(format!("More actions for {}", name())), move || open_menu(None))
            .element_ref(&more),
        icon_button_bound(
            Icon::Check,
            move || SharedString::from(format!("Mark {} resolved", name())),
            move || {
                confirm_mark_resolved(store, path().to_string(), acting);
            },
        )
        .disabled(move || store.busy.get()),
    ];
    let repo = super::flight::repo_id(store);
    let twin: crate::ui::controls::MakeTwin = std::rc::Rc::new(move |name| {
        let repo = repo.clone();
        super::flight::twin(
            store,
            move || source.with(|s| s.as_ref().and_then(|s| super::flight::name_key_of(&repo, s))),
            name,
            false,
            move || crowd.get(),
        )
        .into_element()
    });
    let row = file_row_at(
        move || depth.map(|d| d.get()),
        (|| Icon::Conflict, || theme().destructive),
        path,
        move || source.with(|s| s.is_some() && store.diff.with(|d| d == s)),
        move || {
            if let Some(source) = source.get_untracked() {
                store.open_diff(source);
            }
        },
        actions,
        Some((twin, super::flight::arming(row_ref))),
    )
    .accessibility_label(move || Some(SharedString::from(format!("{}, conflicted", path()))))
    .element_ref(&row_ref)
    .on_context_menu(move |e: &ContextMenuEvent| open_menu(Some(e.page_position)));
    focusing.rows.with(|r| r.bound_at(row_ref, move || (true, path().to_string())));
    view()
        .on_key_down(move |e: &KeyEvent| {
            let m = e.modifiers;
            if e.key == "Enter" && m.ctrl && !m.cmd && !m.alt && !m.shift {
                open_menu(None);
            }
        })
        .child(row)
}

/// In a tree while `depth` is `Some` (indented, the name only); the row
/// carries `row_ref`.
fn change_row(
    store: Store,
    crowd: Memo<bool>,
    side: Side,
    file: Memo<Option<FileChange>>,
    focusing: RowFocusing,
    depth: Option<Memo<usize>>,
    row_ref: ElementRef,
) -> View {
    let path = path_of(file);
    let source = computed(move || file.with(|f| f.as_ref().map(|f| DiffSource::of_file(f, side == Side::Staged))));
    let (glyph, tone) = glyph_of(file);
    let (action_glyph, verb) = match side {
        Side::Unstaged | Side::Conflicted => (Icon::Plus, "Stage"),
        Side::Staged => (Icon::Minus, "Unstage"),
    };
    let action = icon_button_bound(
        action_glyph,
        move || SharedString::from(format!("{verb} {}", path())),
        move || {
            side.act(store, vec![path().to_string()]);
        },
    )
    .disabled(move || store.busy.get());
    let mut actions = Vec::new();
    if side == Side::Unstaged {
        actions.push(
            icon_button_bound(
                Icon::Trash,
                move || SharedString::from(format!("Discard changes to {}", path())),
                move || {
                    if let Some(f) = file.get_untracked() {
                        confirm_discard(store, Discard { files: vec![(f.path, f.change == Change::Untracked)], all: false });
                    }
                },
            )
            .disabled(move || store.busy.get()),
        );
    }
    actions.push(action);
    let repo = super::flight::repo_id(store);
    let twin: crate::ui::controls::MakeTwin = std::rc::Rc::new(move |name| {
        let repo = repo.clone();
        super::flight::twin(
            store,
            move || source.with(|s| s.as_ref().and_then(|s| super::flight::name_key_of(&repo, s))),
            name,
            false,
            move || crowd.get(),
        )
        .into_element()
    });
    let row = file_row_at(
        move || depth.map(|d| d.get()),
        (glyph, tone),
        path,
        move || source.with(|s| s.is_some() && store.diff.with(|d| d == s)),
        move || {
            if let Some(source) = source.get_untracked() {
                store.open_diff(source);
            }
        },
        actions,
        Some((twin, super::flight::arming(row_ref))),
    );
    // The file's menu (a right-click, ⌃↩): File History, Blame, Open in
    // Editor, Copy Path.
    let me = element_ref();
    let row = row.on_context_menu(move |e: &ContextMenuEvent| super::file_menu::open(store, &path(), e.page_position));
    let row = row.element_ref(&row_ref);
    if side == Side::Unstaged {
        focusing.rows.with(|r| r.bound_at(row_ref, move || (false, path().to_string())));
    }
    view()
        .element_ref(&me)
        .on_key_down(move |e: &KeyEvent| {
            let m = e.modifiers;
            if e.key == "Enter" && m.ctrl && !m.cmd && !m.alt && !m.shift {
                super::file_menu::open_under(store, path().to_string(), me);
            }
        })
        .child(row)
}

/// A folder row's actions in the Tree view, on every file under it:
/// Discard all (unstaged, with the same confirm as a file's) and Stage
/// all or Unstage all. A conflicted folder has none: each conflict is
/// resolved on its own. Each tells `leaving` as it goes ahead, so the
/// keyboard goes on to the next row once the folder's row has left.
fn folder_actions(
    store: Store,
    side: Side,
    files: Memo<Vec<FileChange>>,
    folder: Memo<Option<String>>,
    leaving: Leaving,
) -> Vec<nsh_base::ButtonElement> {
    let name = move || folder.get().unwrap_or_default();
    // The files under the folder now, read at the press.
    let under = move || -> Vec<FileChange> {
        let Some(folder) = folder.get_untracked() else { return Vec::new() };
        files.with_untracked(|f| crate::tree::under(f.iter().map(|f| f.path.as_str()), &folder).into_iter().map(|i| f[i].clone()).collect())
    };
    let mut actions = Vec::new();
    if side == Side::Conflicted {
        return actions;
    }
    if side == Side::Unstaged {
        actions.push(
            icon_button_bound(
                Icon::Trash,
                move || SharedString::from(format!("Discard all changes in {}", name())),
                move || {
                    let files: Vec<(String, bool)> = under().into_iter().map(|f| (f.path, f.change == Change::Untracked)).collect();
                    if !files.is_empty() {
                        confirm_discard_then(store, Discard { files, all: false }, move || leaving.go());
                    }
                },
            )
            .disabled(move || store.busy.get()),
        );
    }
    let (glyph, verb) = if side == Side::Staged { (Icon::Minus, "Unstage all in") } else { (Icon::Plus, "Stage all in") };
    actions.push(
        icon_button_bound(
            glyph,
            move || SharedString::from(format!("{verb} {}", name())),
            move || {
                let paths: Vec<String> = under().into_iter().map(|f| f.path).collect();
                if !paths.is_empty() {
                    leaving.go();
                    side.act(store, paths);
                }
            },
        )
        .disabled(move || store.busy.get()),
    );
    actions
}

/// Two skeleton rows, for a group before the first read.
fn skeleton_rows() -> impl IntoElement {
    skeleton(view().children([0.55, 0.38].map(|w| {
        view()
            .flex_row()
            .items_center()
            .gap(zpx(8.0))
            .h(zpx(size::LIST_ROW))
            .px(zpx(12.0))
            .child(view().size(zpx(size::GLYPH_SM)).rounded(radius::sm).bg(t::skeleton))
            .child(skeleton_bar(percentage(w)))
    })))
}

/// A collapsible list of files with a title, a count and an action on all.
fn file_group(store: Store, side: Side, files: Memo<Vec<FileChange>>, open: Signal<bool>, focusing: RowFocusing) -> impl IntoElement {
    let (title, action) = match side {
        Side::Conflicted => ("CONFLICTED FILES", ""),
        Side::Unstaged => ("UNSTAGED FILES", "Stage all"),
        Side::Staged => ("STAGED FILES", "Unstage all"),
    };
    // The header takes the keyboard when a folder's action empties the
    // group (and, for UNSTAGED, a conflicted row's: `RowFocusing`).
    let header_ref = if side == Side::Unstaged { focusing.header } else { element_ref() };
    let header = section_header(title, move || files.with(Vec::len), open, true).element_ref(&header_ref);
    let all = signal(false);
    view()
        .pb(zpx(8.0))
        .child(
            view().flex_row().items_center().pr(zpx(12.0)).child(header.flex_1().min_w(px(0.0)).overflow_hidden()).child(
                button(action, Variant::Ghost, Size::Sm, move || side.act(store, Vec::new()))
                    .disabled(move || store.busy.get())
                    .style_when(move || side == Side::Conflicted || files.with(Vec::is_empty), Styled::hidden),
            ),
        )
        .child(
            view()
                .style_when(move || !open.get(), Styled::hidden)
                .child(when(move || !store.loaded.get() && !store.quiet().get(), skeleton_rows))
                .child(dynamic(move || {
                    let shown = first_files(files, all);
                    let crowd = computed(move || super::flight::crowded(files.with(Vec::len)));
                    let row = move |f, depth, at| {
                        if side == Side::Conflicted {
                            conflict_row(store, crowd, f, focusing, depth, at).into_element()
                        } else {
                            change_row(store, crowd, side, f, focusing, depth, at).into_element()
                        }
                    };
                    match store.file_view() {
                        FileView::Path => untracked(|| file_list(shown, move |f, at| row(f, None, at))).into_element(),
                        FileView::Tree => untracked(|| {
                            let group = side.group();
                            tree_list(
                                shown,
                                computed(move || store.closed_in(group)),
                                move |path, open| store.set_folder_open(group, path, open),
                                move |folder, leaving| folder_actions(store, side, shown, folder, leaving),
                                move |f, depth, at| row(f, Some(depth), at),
                                Some(header_ref),
                            )
                        })
                        .into_element(),
                    }
                }))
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
    let commit = button(
        move || commit_label(store),
        Variant::Primary,
        Size::Lg,
        move || {
            glide(motion::BASE);
            store.commit();
        },
    )
    .disabled(move || !store.can_commit())
    .style_when(move || store.busy.get(), |s| s.opacity(0.85));
    view()
        .flex_shrink_0()
        .border_t_1()
        .border_color(move || theme().border)
        .p(zpx(12.0))
        // Room for the dock when it covers the pane.
        .pb(super::dock::pane_clearance(12.0))
        .gap(zpx(8.0))
        .child(checkbox("Amend previous commit", move || store.amend.get(), move |_| store.toggle_amend()))
        .child(
            view()
                .rounded(radius::md)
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
                        .pr(zpx(12.0))
                        .child(
                            tracks_editing(input())
                                .value(move || store.summary.get())
                                .on_change(move |text: &str| store.summary.set(text.to_owned()))
                                .placeholder("Commit summary")
                                .on_submit(move |_: &str| store.commit())
                                .placeholder_color(|| color(theme().muted_foreground))
                                .caret_color(|| color(theme().primary))
                                .flex_1()
                                .h(zpx(size::LG))
                                .px(zpx(12.0))
                                .text_size(zpx_text(14.0))
                                .line_height(zpx_text(20.0)),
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
                        .h(zpx(96.0))
                        .px(zpx(12.0))
                        .py(zpx(4.0))
                        .text_size(zpx_text(14.0))
                        .line_height(zpx_text(20.0)),
                ),
        )
        .child(commit.w_full())
}

pub fn changes() -> impl IntoElement {
    let store = store();
    let prefs = crate::prefs::prefs();
    // ⌘↩ commits; while an operation is in progress, it continues it.
    // With the caret in the summary or the description too: nsh's default
    // (`When::Auto`) gives Return-with-modifiers to a focused text input,
    // which is exactly where the message is written.
    super::keys::bind(CommandId::Commit, KeyOptions { when: nsh_core::keymap::When::Always, ..KeyOptions::default() }, move || {
        if prefs.shown.get_untracked() {
            return;
        }
        if store.operation_untracked().is_some() {
            if store.conflicted_now() == 0 && !store.busy.get_untracked() {
                glide(motion::BASE);
                store.continue_op();
            }
        } else {
            store.commit();
        }
    });
    // Conflicted files are listed first, in their own group, and not in
    // UNSTAGED (A11).
    let conflicted = computed(move || {
        store.snapshot.with(|s| s.unstaged.iter().filter(|f| f.change == Change::Conflicted).cloned().collect::<Vec<_>>())
    });
    let unstaged = computed(move || {
        store.snapshot.with(|s| s.unstaged.iter().filter(|f| f.change != Change::Conflicted).cloned().collect::<Vec<_>>())
    });
    let staged = computed(move || store.snapshot.with(|s| s.staged.clone()));
    let focusing = RowFocusing::new();
    focusing.follow(conflicted, unstaged);
    let conflicted_open = signal(true);
    let unstaged_open = signal(true);
    let staged_open = signal(true);
    let in_progress = computed(move || store.operation().is_some());
    // The group and the composer come and go with the operation's read:
    // they glide (the user's doing; a watcher read is instant anyway, as
    // `glide` plays only with the commit it goes out with).
    let had_conflicts = computed(move || conflicted.with(|c| !c.is_empty()));
    let count = move || store.change_count();
    // Nothing to commit (and not amending): the groups and the composer go.
    let clean = computed(move || store.loaded.get() && count() == 0 && !store.amend.get());
    // Coming back from a commit's details: a cross-fade.
    let arrive = motion().entering(motion::fade());
    let list_at = element_ref();
    // The header's width at 100 %: in a narrow pane its parts give way in
    // order (the count, then the segments' words), so Discard stays in it.
    let header_w = signal(f32::INFINITY);
    let no_count = move || header_w.get() < HEADER_COUNT;
    let compact = move || header_w.get() < HEADER_WORDS;
    view()
        .flex_1()
        .flex_shrink_0()
        .bind_motion(&arrive)
        .bg(move || theme().background)
        .border_l_1()
        .border_color(move || theme().border)
        .child(
            pane_header(false)
                .gap(zpx(6.0))
                .on_layout(move |b: &Bounds<Points>| {
                    let w = b.size.width.0 / t::z();
                    if (header_w.get_untracked() - w).abs() > 0.5 {
                        header_w.set(w);
                    }
                })
                .child(Type::Heading.apply(text("Changes")).truncate().min_w(px(0.0)).flex_shrink(1.0))
                .child(
                    Type::Meta
                        .apply(text(move || match count() {
                            1 => "1 file".to_owned(),
                            n => format!("{n} files"),
                        }))
                        .tabular_nums()
                        .style_when(move || count() == 0 || no_count(), Styled::hidden),
                )
                .child(view().flex_1())
                .child(segment_compact(
                    Icon::List,
                    "Path",
                    move || store.file_view() == FileView::Path,
                    move || {
                        store.set_file_view(FileView::Path);
                    },
                    compact,
                ))
                .child(segment_compact(
                    Icon::Tree,
                    "Tree",
                    move || store.file_view() == FileView::Tree,
                    move || {
                        store.set_file_view(FileView::Tree);
                    },
                    compact,
                ))
                .child(
                    view()
                        .tooltip(hint_bound(move || {
                            SharedString::from(match store.operation() {
                                Some(op) if had_conflicts.get() => format!("Finish or abort the {} first", op.noun()),
                                _ => "Discard all changes".to_owned(),
                            })
                        }))
                        .child(
                            icon_button(Icon::Trash, "Discard all changes", move || {
                                let files = store.snapshot.with_untracked(|s| {
                                    s.unstaged.iter().map(|f| (f.path.clone(), f.change == Change::Untracked)).collect::<Vec<_>>()
                                });
                                confirm_discard(store, Discard { files, all: true });
                            })
                            .disabled(move || store.busy.get() || count() == 0 || had_conflicts.get())
                            .ml(zpx(4.0)),
                        ),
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
                    scroll().flex_1().element_ref(&list_at).on_scroll(keep_place_on_zoom(list_at)).child(
                        view()
                            // Room for the dock when it covers the pane.
                            .pb(super::dock::pane_clearance(8.0))
                            .child(view().style_when(move || !had_conflicts.get(), Styled::hidden).child(file_group(
                                store,
                                Side::Conflicted,
                                conflicted,
                                conflicted_open,
                                focusing,
                            )))
                            .child(file_group(store, Side::Unstaged, unstaged, unstaged_open, focusing))
                            .child(file_group(store, Side::Staged, staged, staged_open, focusing)),
                    ),
                )
                // Committing mid-operation is what Continue does: the
                // composer is hidden, what was typed kept.
                .child(view().style_when(move || !store.loaded.get() || in_progress.get(), Styled::hidden).child(composer(store))),
        )
}
