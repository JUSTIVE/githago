//! Stashes (A12, docs/design/everyday-git-1.md): the right pane while one
//! is selected (its message, branch and age, Pop / Apply / Drop, its
//! files), and the dialogs the dock, the menu bar and the sidebar share.

use std::rc::Rc;

use nsh_base::{alert_dialog, theme};
use nsh_core::prelude::*;

use crate::git::{self, DiffSource, FileChange, StashOp};
use crate::shell::details::{file_list, first_files, glyph_of, loading, pane_header, path_of, show_all};
use crate::store::{Load, Prompt, PromptField, Store, store};
use crate::ui::controls::{Size, Variant, button, file_row_at, glyph_button, icon_button};
use crate::ui::icons::Icon;
use crate::ui::theme::zpx;
use crate::ui::theme::{motion, typography::Type};

/// Seconds since the epoch, now.
pub(super) fn unix_now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// "1 change", "3 changes".
fn changes(n: usize) -> String {
    if n == 1 { "1 change".to_owned() } else { format!("{n} changes") }
}

/// Stash (the dock's More menu, ⌥⌘S): a dialog with an optional message, then every
/// change goes on the stash list.
pub fn ask_stash(store: Store) {
    let n = store.snapshot.with_untracked(|s| s.staged.len() + s.unstaged.len());
    if n == 0 || store.busy.get_untracked() {
        return;
    }
    let back_to = store.snapshot.with_untracked(|s| {
        s.head
            .clone()
            .unwrap_or_else(|| s.commits.iter().find(|c| c.is_head()).map_or_else(|| "HEAD".to_owned(), |c| c.short_id().to_owned()))
    });
    store.ask(Prompt {
        title: format!("Stash {}", changes(n)),
        confirm: "Stash",
        fields: vec![PromptField { optional: true, ..PromptField::line("Message (optional)", "") }],
        on_confirm: Rc::new(move |v: Vec<String>| store.stash_changes(v.first().cloned().unwrap_or_default())),
        note: Some(format!(
            "Staged, unstaged and new files go on the stash list, and the working copy goes back to {back_to}. Pop brings them back."
        )),
        check: None,
    });
}

/// Pop (the dock's More menu, ⇧⌥⌘S): the newest stash, at once (git keeps it on a
/// conflict).
pub fn pop_newest(store: Store) {
    store.pop_newest_stash();
}

/// Drop (the pane, the row's menu, ⌘⌫ on its row): a red alert that says
/// it can't be undone, then the stash goes.
pub fn confirm_drop(store: Store, id: String) {
    confirm_drop_in(store, id, false);
}

/// [`confirm_drop`], the keyboard staying in the history when it was
/// asked for from a row there.
pub fn confirm_drop_in(store: Store, id: String, in_history: bool) {
    // As Delete branch: no alert while an operation runs, whose answer
    // the busy gate would then ignore.
    if store.busy.get_untracked() {
        return;
    }
    let Some(stash) = store.snapshot.with_untracked(|s| s.stashes.iter().find(|s| s.id == id).cloned()) else { return };
    let root = store.snapshot.with_untracked(|s| s.root.clone());
    spawn(async move {
        let lookup = id.clone();
        let files = blocking(move || git::stash_files(&root, &lookup).map(|f| f.len())).await.ok().and_then(Result::ok);
        let held = match files {
            Some(1) => "Its 1 changed file leaves".to_owned(),
            Some(n) => format!("Its {n} changed files leave"),
            None => "Its changes leave".to_owned(),
        };
        let answer = alert_dialog()
            .title(format!("Drop stash “{}”?", stash.label()))
            .description(format!("{held} the stash list. This can't be undone."))
            .cancel("cancel", "Cancel")
            .destructive("ok", "Drop")
            .show()
            .await;
        if matches!(answer, Ok(r) if r.action.as_deref() == Some("ok")) {
            if in_history {
                store.stash_op_in_history(id, StashOp::Drop);
            } else {
                store.stash_op(id, StashOp::Drop);
            }
        }
    });
}

/// A stash's row menu: the pane's actions.
pub fn menu_items(store: Store, id: &str) -> Vec<nsh_core::element::desktop::MenuItem> {
    row_menu(store, id, false)
}

/// The menu of a stash's row in the history: the same actions, a Pop or
/// Drop leaving the keyboard in the history.
pub fn history_menu_items(store: Store, id: &str) -> Vec<nsh_core::element::desktop::MenuItem> {
    row_menu(store, id, true)
}

fn row_menu(store: Store, id: &str, in_history: bool) -> Vec<nsh_core::element::desktop::MenuItem> {
    use nsh_core::element::desktop::MenuItem;
    let busy = store.busy.get_untracked();
    let op = |op: StashOp| {
        let id = id.to_owned();
        move || {
            if in_history {
                store.stash_op_in_history(id.clone(), op);
            } else {
                store.stash_op(id.clone(), op);
            }
        }
    };
    let drop_id = id.to_owned();
    vec![
        MenuItem::new("Pop").disabled(busy).on_select(op(StashOp::Pop)),
        MenuItem::new("Apply").disabled(busy).on_select(op(StashOp::Apply)),
        MenuItem::separator(),
        MenuItem::new("Drop…").disabled(busy).on_select(move || confirm_drop_in(store, drop_id.clone(), in_history)),
    ]
}

fn stash_file(
    store: Store,
    crowd: Memo<bool>,
    id: String,
    file: Memo<Option<FileChange>>,
    row_ref: ElementRef,
    refs: &crate::shell::KeyRefs<String>,
) -> nsh_base::ButtonElement {
    refs.bound_at(row_ref, move || path_of(file)().to_string());
    let source = computed(move || file.with(|f| f.as_ref().map(|f| DiffSource::Stash { id: id.clone(), path: Some(f.path.clone()) })));
    let (glyph, tone) = glyph_of(file);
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
    file_row_at(
        || None,
        (glyph, tone),
        path_of(file),
        move || source.with(|s| s.is_some() && store.diff.with(|d| d == s)),
        move || {
            if let Some(source) = source.get_untracked() {
                store.open_diff(source);
            }
        },
        Vec::new(),
        Some((twin, super::flight::arming(row_ref))),
    )
    .element_ref(&row_ref)
}

/// The pane's body for stash `id`: made again for each stash, rising in.
fn body(store: Store, id: String) -> impl IntoElement {
    let stash = {
        let id = id.clone();
        computed(move || store.snapshot.with(|s| s.stashes.iter().find(|x| x.id == id).cloned()))
    };
    let label = move || stash.with(|s| s.as_ref().map(git::Stash::label).unwrap_or_default());
    // The age in words follows the clock, a minute at a time.
    let now = signal(unix_now());
    set_interval(std::time::Duration::from_secs(60), move || now.set(unix_now()));
    let meta = move || {
        stash.with(|s| {
            let Some(s) = s else { return String::new() };
            let age = git::age_words(now.get(), s.time);
            match s.branch() {
                Some(branch) => format!("on {branch} · {age}"),
                None => age,
            }
        })
    };
    let files = computed(move || match store.stash().files.get() {
        Load::Ready(f) => f,
        _ => Vec::new(),
    });
    let all_files = signal(false);
    let ready = move || matches!(store.stash().files.get(), Load::Ready(_));
    let failed = move || match store.stash().files.get() {
        Load::Failed(e) => Some(e),
        _ => None,
    };
    let busy = move || store.busy.get();
    let named = move |verb: &str| SharedString::from(format!("{verb} “{}”", label()));
    let (pop_id, apply_id, drop_id, all_id, row_id) = (id.clone(), id.clone(), id.clone(), id.clone(), id);
    // ↩ on the stash's row of the history: the first file row takes the
    // keyboard (or View all changes, with no files), as in a commit's
    // details.
    let refs: crate::shell::KeyRefs<String> = crate::shell::KeyRefs::default();
    let view_all = element_ref();
    let asked = stored(untracked(|| store.focus().details.get()));
    {
        let refs = refs.clone();
        effect(move || {
            let n = store.focus().details.get();
            if !matches!(store.stash().files.get(), Load::Ready(_)) || asked.with(|a| *a) == n {
                return;
            }
            asked.replace(n);
            let first = files.with_untracked(|f| f.first().map(|f| f.path.clone()));
            let refs = refs.clone();
            set_timeout(std::time::Duration::ZERO, move || match first.and_then(|p| refs.get(&p)) {
                Some(row) => row.focus(),
                None => view_all.focus(),
            });
        });
    }
    let arrive = motion().entering(motion::rise());
    // One scroll for the message, the actions and the files, as a commit's.
    scroll().flex_1().bind_motion(&arrive).child(
        view()
            .child(
                view()
                    .p(zpx(16.0))
                    .child(Type::Title.apply(text(move || SharedString::from(label()))).selectable(true))
                    .child(Type::Meta.apply(text(move || SharedString::from(meta()))).mt(zpx(4.0)))
                    .child(
                        view()
                            .mt(zpx(16.0))
                            .flex_row()
                            .items_center()
                            .gap(zpx(8.0))
                            .child(
                                button("Pop", Variant::Primary, Size::Md, move || store.stash_op(pop_id.clone(), StashOp::Pop))
                                    .accessibility_label(move || Some(named("Pop")))
                                    .disabled(busy),
                            )
                            .child(
                                button("Apply", Variant::Default, Size::Md, move || store.stash_op(apply_id.clone(), StashOp::Apply))
                                    .accessibility_label(move || Some(named("Apply")))
                                    .disabled(busy),
                            )
                            .child(view().flex_1())
                            .child(
                                glyph_button(Some(Icon::Trash), "Drop", Variant::Ghost, Size::Md, move || {
                                    confirm_drop(store, drop_id.clone());
                                })
                                .accessibility_label(move || Some(named("Drop")))
                                .disabled(busy),
                            ),
                    ),
            )
            .child(when(move || matches!(store.stash().files.get(), Load::Loading), loading))
            .child(when(
                move || failed().is_some(),
                move || {
                    view()
                        .p(zpx(16.0))
                        .gap(zpx(8.0))
                        .items_start()
                        .child(Type::Meta.apply(text(move || failed().unwrap_or_default())).text_color(move || theme().destructive))
                        .child(button("Try again", Variant::Ghost, Size::Sm, move || store.stash().retry.update(|n| *n += 1)))
                },
            ))
            .child(
                view()
                    .style_when(move || !ready(), Styled::hidden)
                    .child(
                        pane_header(false)
                            .label(move || SharedString::from(format!("Changed files ({})", files.with(Vec::len))))
                            .gap(zpx(6.0))
                            .child(Type::Eyebrow.apply(text("CHANGED FILES")))
                            .child(Type::Meta.apply(text(move || files.with(Vec::len).to_string())).tabular_nums())
                            .child(view().flex_1())
                            .child(
                                button("View all changes", Variant::Ghost, Size::Sm, move || {
                                    store.open_diff(DiffSource::Stash { id: all_id.clone(), path: None });
                                })
                                .element_ref(&view_all),
                            ),
                    )
                    .child({
                        let crowd = computed(move || super::flight::crowded(files.with(Vec::len)));
                        view()
                            .pb(zpx(8.0))
                            .child(file_list(first_files(files, all_files), move |f, at| {
                                stash_file(store, crowd, row_id.clone(), f, at, &refs)
                            }))
                            .child(show_all(files, all_files))
                    }),
            ),
    )
}

/// The right pane while a stash is selected, in place of the changes.
pub fn stash_pane() -> impl IntoElement {
    let store = store();
    let name = move || {
        let id = store.stash().selected.get();
        store
            .snapshot
            .with(|s| s.stashes.iter().find(|x| Some(&x.id) == id.as_ref()).map(|x| SharedString::from(x.name.clone())).unwrap_or_default())
    };
    // Coming in from the changes or a commit's details: a cross-fade.
    let arrive = motion().entering(motion::fade());
    view()
        .flex_1()
        .bind_motion(&arrive)
        .bg(move || theme().background)
        .border_l(crate::ui::theme::seam_w)
        .border_color(crate::ui::theme::seam)
        .child(
            pane_header(false)
                .child(icon_button(Icon::Close, "Back to work in progress", move || store.select_stash(None)))
                .child(Type::Heading.apply(text("Stash")).ml(zpx(4.0)))
                .child(view().flex_1())
                .child(Type::Mono.apply(text(name)).selectable(true)),
        )
        // The body is made again for each stash: its texts are the stash's.
        .child(dynamic(move || match store.stash().selected.get() {
            Some(id) => untracked(|| body(store, id)).into_element(),
            None => view().into_element(),
        }))
}
