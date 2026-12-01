//! The right pane while a commit is selected: its message, author,
//! parents and the files it changed. A file opens its diff in the middle
//! pane.

use nsh_base::theme;
use nsh_core::prelude::*;

use crate::git::{Change, Commit, DiffSource, FileChange};
use crate::shell::history::format_date;
use crate::store::{Load, Store, store};
use crate::ui::controls::{
    Size, Tone, Variant, avatar, button, check_row, fact_line, file_row_bound, icon_button, skeleton, skeleton_bar, status_glyph,
    status_tone,
};
use crate::ui::icons::Icon;
use crate::ui::theme::{self as t, motion, size, typography::Type};

/// The conflict glyph's tone (A11).
fn destructive() -> AdaptiveColor {
    theme().destructive
}

pub(super) fn change_glyph(change: Change) -> (Icon, fn() -> AdaptiveColor) {
    match change {
        Change::Added | Change::Untracked => (Icon::Plus, t::added),
        Change::Deleted => (Icon::Minus, t::deleted),
        Change::Conflicted => (Icon::Conflict, destructive),
        Change::Modified | Change::Renamed => (Icon::Pencil, t::modified),
    }
}

/// A pane's header: 40 tall, its content on the 12 pt spine, a hairline
/// under it when `rule`.
pub(super) fn pane_header(rule: bool) -> View {
    view()
        .h(px(size::PANE_HEADER))
        .flex_shrink_0()
        .flex_row()
        .items_center()
        .gap_1()
        .px_3()
        .when(rule, |v| v.border_b_1().border_color(move || theme().border))
}

/// The rows a file list builds before the user asks for the rest: a
/// changeset of thousands of files must not hold the window up.
pub(super) const FILES_SHOWN: usize = 200;

/// The first [`FILES_SHOWN`] of `files`, or all of them once `all`.
pub(super) fn first_files(files: Memo<Vec<FileChange>>, all: Signal<bool>) -> Memo<Vec<FileChange>> {
    computed(move || if all.get() { files.get() } else { files.with(|f| f.iter().take(FILES_SHOWN).cloned().collect()) })
}

/// Under a list cut at [`FILES_SHOWN`]: how many it holds back, and the
/// button that builds the rest.
pub(super) fn show_all(files: Memo<Vec<FileChange>>, all: Signal<bool>) -> impl IntoElement {
    let hidden = move || files.with(Vec::len).saturating_sub(FILES_SHOWN);
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .pl_3()
        .pr_3()
        .h(px(size::LIST_ROW))
        .style_when(move || all.get() || hidden() == 0, Styled::hidden)
        .child(Type::Meta.apply(text(move || SharedString::from(format!("{} more", hidden())))).tabular_nums())
        .child(button(
            move || SharedString::from(format!("Show all {} files", files.with(Vec::len))),
            Variant::Ghost,
            Size::Sm,
            move || all.set(true),
        ))
}

/// The files of a list, virtualized in the pane's scroll: only the rows
/// near its viewport are made, however many there are. `row` makes a
/// cell's row from the file it shows now (a memo of the row's file).
pub(super) fn file_list<R: IntoElement>(
    files: Memo<Vec<FileChange>>,
    row: impl Fn(Memo<Option<FileChange>>) -> R + 'static,
) -> impl IntoElement {
    virtual_list(move || files.with(Vec::len), move |at| row(computed(move || files.with(|f| f.get(at.index()).cloned()))))
        .keys(move || files.with(|f| f.iter().map(|f| f.path.clone()).collect::<Vec<_>>()))
        .estimated_item_size(px(size::LIST_ROW))
        .viewport(ListViewport::Parent)
}

/// A file's change glyph and tone, of the file a cell shows now.
pub(super) fn glyph_of(file: Memo<Option<FileChange>>) -> (impl Fn() -> Icon, impl Fn() -> AdaptiveColor) {
    let change = move || file.with(|f| f.as_ref().map_or(Change::Modified, |f| f.change));
    (move || change_glyph(change()).0, move || (change_glyph(change()).1)())
}

/// The path of the file a cell shows now.
pub(super) fn path_of(file: Memo<Option<FileChange>>) -> impl Fn() -> SharedString + Copy {
    move || file.with(|f| f.as_ref().map(|f| SharedString::from(f.path.clone())).unwrap_or_default())
}

fn commit_file(store: Store, commit: &Commit, file: Memo<Option<FileChange>>, refs: &crate::shell::KeyRefs<String>) -> View {
    let (id, parent) = (commit.id.clone(), commit.parents.first().cloned());
    let source = computed(move || {
        file.with(|f| f.as_ref().map(|f| DiffSource::Commit { id: id.clone(), parent: parent.clone(), path: Some(f.path.clone()) }))
    });
    let (glyph, tone) = glyph_of(file);
    let row = file_row_bound(
        glyph,
        tone,
        path_of(file),
        move || source.with(|s| s.is_some() && store.diff.with(|d| d == s)),
        move || {
            if let Some(source) = source.get_untracked() {
                store.open_diff(source);
            }
        },
        Vec::new(),
    )
    .element_ref(&refs.bound(move || path_of(file)().to_string()))
    // The file's menu: File History, Blame, Open in Editor, Copy Path.
    .on_context_menu(move |e: &ContextMenuEvent| super::file_menu::open(store, &path_of(file)(), e.page_position));
    let me = element_ref();
    view()
        .element_ref(&me)
        .on_key_down(move |e: &KeyEvent| {
            let m = e.modifiers;
            if e.key == "Enter" && m.ctrl && !m.cmd && !m.alt && !m.shift {
                super::file_menu::open_under(store, path_of(file)().to_string(), me);
            }
        })
        .child(row)
}

/// What shows while the commit's details load: bars for the message and
/// three files, after a moment.
pub(super) fn loading() -> impl IntoElement {
    skeleton(
        view()
            .p_4()
            .gap_3()
            .child(view().h(px(18.0)).justify_center().child(skeleton_bar(percentage(0.8))))
            .child(skeleton_bar(percentage(1.0)))
            .child(skeleton_bar(percentage(0.6)))
            .child(view().h(px(16.0)))
            .children((0..3).map(|_| view().h(px(size::LIST_ROW)).justify_center().child(skeleton_bar(percentage(0.5))))),
    )
}

fn body(store: Store, commit: Commit) -> impl IntoElement {
    let all = DiffSource::Commit { id: commit.id.clone(), parent: commit.parents.first().cloned(), path: None };
    let message = move || match store.detail.get() {
        Load::Ready(d) => d.message,
        _ => String::new(),
    };
    let files = computed(move || match store.detail.get() {
        Load::Ready(d) => d.files,
        _ => Vec::new(),
    });
    let all_files = signal(false);
    let ready = move || matches!(store.detail.get(), Load::Ready(_));
    let failed = move || match store.detail.get() {
        Load::Failed(e) => Some(e),
        _ => None,
    };
    let summary = commit.summary.clone();
    let row_commit = commit.clone();
    // ↩ in the history: the first file row takes the keyboard (or View all
    // changes, with no files).
    let refs: crate::shell::KeyRefs<String> = crate::shell::KeyRefs::default();
    let view_all = element_ref();
    let asked = stored(untracked(|| store.focus().details.get()));
    {
        let refs = refs.clone();
        effect(move || {
            let n = store.focus().details.get();
            let ready = matches!(store.detail.get(), Load::Ready(_));
            if !ready || asked.with(|a| *a) == n {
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
    // The details of each commit come in rising.
    let arrive = motion().entering(motion::rise());
    // One scroll for the message and the files: a long message must not
    // push the files out of reach.
    scroll().flex_1().bind_motion(&arrive).child(
        view()
            // Room for the dock when it covers the pane.
            .pb(super::dock::pane_clearance(0.0))
            .child(when(move || matches!(store.detail.get(), Load::Loading), loading))
            .child(when(
                move || failed().is_some(),
                move || {
                    view()
                        .p_4()
                        .gap_2()
                        .items_start()
                        .child(Type::Meta.apply(text(move || failed().unwrap_or_default())).text_color(move || theme().destructive))
                        .child(button("Try again", Variant::Ghost, Size::Sm, move || store.refresh()))
                },
            ))
            .child(
                view()
                    .style_when(move || !ready(), Styled::hidden)
                    .child(
                        view()
                            .p_4()
                            .child(
                                Type::Title
                                    .apply(text(move || {
                                        let m = message();
                                        m.lines().next().map_or_else(|| summary.clone(), str::to_owned)
                                    }))
                                    .selectable(true),
                            )
                            .child(
                                Type::Body
                                    .apply(text(move || {
                                        let m = message();
                                        m.split_once('\n').map(|(_, rest)| rest.trim().to_owned()).unwrap_or_default()
                                    }))
                                    .mt_2()
                                    .selectable(true)
                                    .style_when(
                                        move || message().split_once('\n').is_none_or(|(_, r)| r.trim().is_empty()),
                                        Styled::hidden,
                                    ),
                            )
                            .child(
                                view()
                                    .mt_4()
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .child(avatar(&commit.author, &commit.email, 28.0, Tone::Solid))
                                    .child(
                                        view()
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .child(Type::Heading.apply(text(commit.author.clone())).truncate())
                                            .child(Type::Meta.apply(text(format!("authored {}", format_date(commit.time))))),
                                    ),
                            )
                            .child(parents(store, &commit)),
                    )
                    .child(commit_checks(store, commit.id.clone()))
                    .child(
                        pane_header(false)
                            .label(move || SharedString::from(format!("Changed files ({})", files.with(Vec::len))))
                            .gap(px(6.0))
                            .child(Type::Eyebrow.apply(text("CHANGED FILES")))
                            .child(Type::Meta.apply(text(move || files.with(Vec::len).to_string())).tabular_nums())
                            .child(view().flex_1())
                            .child(
                                button("View all changes", Variant::Ghost, Size::Sm, move || store.open_diff(all.clone()))
                                    .element_ref(&view_all),
                            ),
                    )
                    .child(
                        view()
                            .pb_2()
                            .child(file_list(first_files(files, all_files), move |f| commit_file(store, &row_commit, f, &refs)))
                            .child(show_all(files, all_files)),
                    ),
            ),
    )
}

/// The commit's checks on GitHub (B3), once asked: a CHECKS header with
/// their state together, then a row per check, which opens its page.
/// Nothing while there are none, or GitHub cannot be asked.
fn commit_checks(store: Store, id: String) -> impl IntoElement {
    store.want_checks_of(id.clone());
    let checks = computed(move || store.hubbing().checks_of(&id));
    dynamic(move || match checks.get() {
        Some(c) => untracked(|| checks_list(&c)).into_element(),
        None => view().into_element(),
    })
}

/// A header and a row per check, for the details and the PR pane.
pub(super) fn checks_list(c: &crate::github::CommitChecks) -> View {
    let (status, spoken) = super::github::status_of(c.state);
    view()
        .child(
            pane_header(false)
                .label(format!("Checks ({}), {spoken}", c.checks.len()))
                .gap(px(6.0))
                .child(Type::Eyebrow.apply(text("CHECKS")))
                .child(Type::Meta.apply(text(c.checks.len().to_string())).tabular_nums())
                .child(view().flex_1())
                .child(fact_line(status_glyph(status), status_tone(status), spoken.clone())),
        )
        .child(view().pb_2().children(c.checks.iter().map(|ch| {
            let (s, _) = super::github::status_of(ch.state);
            check_row(s, &ch.name, ch.state.word(), ch.url.clone())
        })))
}

/// `Parents`, then each parent's short id as a button that selects it.
fn parents(store: Store, commit: &Commit) -> impl IntoElement {
    let row = view().mt_3().flex_row().items_center().gap_1().child(Type::Meta.apply(text(if commit.parents.is_empty() {
        "Root commit"
    } else {
        "Parents"
    })));
    row.children(commit.parents.iter().map(|p| {
        let short = p[..p.len().min(7)].to_owned();
        let id = p.clone();
        button(short.clone(), Variant::Ghost, Size::Sm, move || store.select_and_reveal(&id))
            .accessibility_label(format!("Select parent {short}"))
            .font_family(move || theme().font_mono.clone().unwrap_or_else(|| "Menlo".into()))
    }))
}

pub fn details() -> impl IntoElement {
    let store = store();
    let commit = store.selected_commit;
    let short = move || commit.with(|c| c.as_ref().map(|c| SharedString::from(c.short_id().to_owned())).unwrap_or_default());
    // Coming in from the changes: a cross-fade.
    let arrive = motion().entering(motion::fade());
    // The keyboard in the details: Escape brings it back to the history.
    let me = element_ref();
    me.on_focus_in(move || {
        store.focus().in_details.replace(true);
    });
    me.on_focus_out(move || {
        store.focus().in_details.replace(false);
    });
    view()
        .element_ref(&me)
        .flex_1()
        .bind_motion(&arrive)
        .bg(move || theme().background)
        .border_l_1()
        .border_color(move || theme().border)
        .child(
            pane_header(false)
                .child(icon_button(Icon::Close, "Back to work in progress", move || store.select(None)))
                .child(Type::Heading.apply(text("Commit")).ml_1())
                .child(view().flex_1())
                .child(Type::Mono.apply(text(short)).selectable(true))
                .child(icon_button(Icon::Copy, "Copy commit sha", move || {
                    if let Some(c) = commit.get_untracked() {
                        set_clipboard(c.id);
                    }
                })),
        )
        // The body is made again for each commit: its texts are the commit's.
        .child(dynamic(move || match commit.get() {
            Some(c) => untracked(|| body(store, c)).into_element(),
            None => view().into_element(),
        }))
}
