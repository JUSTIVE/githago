//! The file view (docs/design/finding-things.md, A16): in the middle, the
//! selected commit's diff of a file (History) or the file with each line's
//! commit in a gutter (Blame); on the right, FILE HISTORY, the commits
//! that touched it, following renames.

use std::fmt::Write as _;

use nsh_base::{diff_view, theme};
use nsh_core::prelude::*;

use crate::find::{self, Blame, FileCommit};
use crate::shell::details::pane_header;
use crate::shell::diff::DiffMotion;
use crate::store::{Lens, Load, Store, store};
use crate::ui::controls::{
    self, BlameLineParts, Size, Variant, after_delay, blame_gutter, blame_line, button, commit_line, icon_button, segment, skeleton,
    skeleton_bar,
};
use crate::ui::icons::Icon;
use crate::ui::theme::{self as t, motion, size, typography::Type};
use crate::ui::theme::{zpx, zpx_text};

/// The file shown and its lens, now.
fn open_path(store: Store) -> String {
    store.inspect().open.with(|o| o.as_ref().map(|o| o.path.clone()).unwrap_or_default())
}

fn lens(store: Store) -> Lens {
    store.inspect().open.with(|o| o.as_ref().map_or(Lens::History, |o| o.lens))
}

/// Leaves the file view: the history fades back as after a diff.
fn back(store: Store, moves: DiffMotion) {
    store.close_file();
    if !reduce_motion() {
        moves.history.play(motion::enter(
            motion::FAST,
            Easing::EaseOut,
            &[(MotionChannel::Opacity, 0.0), (MotionChannel::TranslateX, -motion::slide())],
        ));
    }
}

/// The middle header: Back, the path (its folder muted, its name in
/// Heading), where it comes from, Unified/Split (History), the
/// History/Blame segments and the file's [⋯].
fn header(store: Store, moves: DiffMotion) -> impl IntoElement {
    let inspect = store.inspect();
    let path = move || open_path(store);
    let shown_path = move || inspect.selected().map_or_else(path, |f| f.path);
    let dir = move || {
        let p = shown_path();
        p.rfind('/').map(|i| p[..=i].to_owned()).unwrap_or_default()
    };
    let name = move || shown_path().rsplit('/').next().unwrap_or_default().to_owned();
    let origin = move || {
        let selected = inspect.selected();
        SharedString::from(match (lens(store), selected) {
            (_, Some(f)) if f.is_work_tree() => "Work in progress".to_owned(),
            (Lens::History, Some(f)) => match &f.was {
                Some(was) => format!("Commit {} · was {was}", f.commit.short_id()),
                None => format!("Commit {}", f.commit.short_id()),
            },
            (Lens::History, None) => String::new(),
            (Lens::Blame, Some(f)) => format!("At {}", f.commit.short_id()),
            (Lens::Blame, None) => "At HEAD".to_owned(),
        })
    };
    let more = element_ref();
    let history = move || lens(store) == Lens::History;
    pane_header(true)
        .gap(zpx(8.0))
        .child(icon_button(Icon::Back, "Back to history", move || back(store, moves)))
        .child(
            view()
                .flex_row()
                .items_baseline()
                .min_w(px(0.0))
                .flex_shrink(1.0)
                .child(Type::Body.apply(text(dir)).truncate().min_w(px(0.0)).flex_shrink(1.0).text_color(move || theme().muted_foreground))
                .child(Type::Heading.apply(text(name)).truncate().flex_shrink_0()),
        )
        .child(Type::Meta.apply(text(origin)).truncate().min_w(px(0.0)).flex_shrink(1.0))
        .child(view().flex_1())
        .child(
            view()
                .flex_row()
                .gap(zpx(4.0))
                .style_when(move || !history(), Styled::hidden)
                .child(crate::shell::diff::layout_segments(store)),
        )
        .child(
            view()
                .flex_row()
                .gap(zpx(4.0))
                .role(AccessibilityRole::Radiogroup)
                .label("File view")
                .child(segment(Icon::Clock, "History", history, move || store.set_lens(Lens::History)))
                .child(segment(Icon::List, "Blame", move || !history(), move || store.set_lens(Lens::Blame))),
        )
        .child(
            controls::icon_button_bound(
                Icon::More,
                move || SharedString::from(format!("More actions for {}", name())),
                move || {
                    super::file_menu::open_under(store, shown_path(), more);
                },
            )
            .element_ref(&more),
        )
}

/// A line in the middle of a pane, for one that has nothing to draw.
fn notice(message: impl Fn() -> Option<SharedString> + Copy + 'static, destructive: bool) -> View {
    view()
        .absolute()
        .top(px(0.0))
        .bottom(px(0.0))
        .left(px(0.0))
        .right(px(0.0))
        .items_center()
        .justify_center()
        .style_when(move || message().is_none(), Styled::hidden)
        .child(
            Type::Body
                .apply(text(move || message().unwrap_or_default()))
                .text_color(move || if destructive { theme().destructive } else { theme().muted_foreground }),
        )
}

/// History: the selected commit's diff of the file, under its path there.
fn history_body(store: Store) -> impl IntoElement {
    let patch = move || match store.patch.get() {
        Load::Ready(p) if !p.trim().is_empty() => Some(p),
        _ => None,
    };
    let message = move || match store.patch.get() {
        Load::Failed(e) => Some(e),
        Load::Ready(p) if p.trim().is_empty() => Some("No changes to this file in this commit".into()),
        _ => None,
    };
    let arrive = motion().entering(motion::fade());
    view()
        .relative()
        .flex_1()
        .min_h(px(0.0))
        // The diff ends above the floating dock.
        .pb(zpx(crate::ui::theme::dock::CLEARANCE))
        .bind_motion(&arrive)
        .child(
            diff_view()
                .font_size(zpx_text(13.0))
                .line_height(zpx(size::DIFF_LINE))
                .patch(patch)
                .layout(move || crate::shell::diff::layout(store))
                .flex_1()
                .style_when(move || patch().is_none(), Styled::hidden),
        )
        .child(notice(message, false))
}

/// Twelve skeleton lines of a blame: gutter bars of 48 and 72 and code
/// bars of varying length.
fn blame_skeleton() -> impl IntoElement {
    skeleton(view().pt(zpx(8.0)).children((0..12).map(|i| {
        let code = [0.5, 0.35, 0.62, 0.28, 0.44, 0.55][i % 6];
        view()
            .h(zpx(size::DIFF_LINE))
            .flex_row()
            .items_center()
            .pl(zpx(12.0))
            .child(skeleton_bar(zpx(48.0)))
            .child(view().w(zpx(8.0)))
            .child(skeleton_bar(zpx(72.0)))
            .child(view().w(zpx(blame_gutter::WIDTH - 12.0 - 48.0 - 8.0 - 72.0 + 52.0)))
            .child(skeleton_bar(percentage(code)))
    })))
}

/// The blame's list: 20 pt lines, virtualized, in a sideways scroll whose
/// offset pins the gutter.
fn blame_list(store: Store, blame: Blame) -> impl IntoElement {
    let path = open_path(store);
    let lines = std::rc::Rc::new(blame);
    let count = lines.lines.len();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let widest = lines.lines.iter().map(|l| l.text.chars().count()).max().unwrap_or(0);
    // Mono at 12 pt: about 7.3 pt a character, with room at the end.
    let width = blame_gutter::WIDTH + blame_gutter::LINE_W + 12.0 + widest as f32 * 7.3 + 24.0;
    let hovered = signal(None::<usize>);
    let pressed = signal(None::<usize>);
    let inspect = store.inspect();
    let x = animated_value(0.0);
    let at_label = untracked(|| inspect.selected())
        .map_or_else(|| "HEAD".to_owned(), |f| if f.is_work_tree() { "the work tree".to_owned() } else { f.commit.short_id().to_owned() });
    // The runs' first lines: ↑ ↓ move the keyboard's run among them.
    let starts: std::rc::Rc<Vec<usize>> = std::rc::Rc::new((0..count).filter(|&i| lines.lines[i].first).collect());
    let cursor = signal(None::<usize>);
    let focused = signal(false);
    let me = element_ref();
    super::palette::remember_focus(me);
    let list_ref = element_ref();
    let visible = stored(None::<(usize, usize)>);
    // The keyboard's run, by its last line (as each line knows its run).
    let cursor_run = {
        let lines = lines.clone();
        computed(move || cursor.get().and_then(|i| lines.lines.get(i).map(|l| l.run_end)))
    };
    let step = {
        let starts = starts.clone();
        move |by: isize| {
            if starts.is_empty() {
                return;
            }
            let at = cursor.get_untracked().and_then(|c| starts.iter().position(|&s| s == c));
            let next = match at {
                Some(at) => (at as isize + by).clamp(0, starts.len() as isize - 1) as usize,
                None if by < 0 => starts.len() - 1,
                None => 0,
            };
            let line = starts[next];
            cursor.set(Some(line));
            // Revealed at once at the nearest edge, as the history's keys.
            if !visible.with(|v| v.is_some_and(|(a, b)| (a..=b).contains(&line))) {
                let above = visible.with(|v| v.is_some_and(|(a, _)| line < a));
                list_ref.scroll_to_index(line as u32, percentage(if above { 0.0 } else { 1.0 }), px(0.0), false);
            }
        }
    };
    let choose = {
        let lines = lines.clone();
        move || {
            let Some(c) = cursor.get_untracked() else { return };
            let commit = lines.lines.get(c).and_then(|l| lines.commits.get(l.commit)).filter(|c| !c.uncommitted()).map(|c| c.id.clone());
            if let Some(id) = commit {
                store.select_in_history(id);
            }
        }
    };
    effect(move || {
        if !focused.get() {
            return;
        }
        let keys = KeyOptions { for_focus: true, ..KeyOptions::default() };
        let (down, up, enter) = (step.clone(), step.clone(), choose.clone());
        on_key_with("down", keys, move |_| down(1));
        on_key_with("up", keys, move |_| up(-1));
        on_key_with("enter", keys, move |_| enter());
    });
    let list_lines = lines.clone();
    let list = virtual_list(
        move || count,
        move |at| {
            let lines = list_lines.clone();
            let line = {
                let lines = lines.clone();
                computed(move || lines.lines.get(at.index()).cloned())
            };
            let commit = {
                let lines = lines.clone();
                computed(move || line.with(|l| l.as_ref().and_then(|l| lines.commits.get(l.commit).cloned())))
            };
            let uncommitted = move || commit.with(|c| c.as_ref().is_some_and(find::BlameCommit::uncommitted));
            let run = move || line.with(|l| l.as_ref().map_or(0, |l| l.run_end));
            let first = move || line.with(|l| l.as_ref().is_some_and(|l| l.first));
            let last = move || line.with(|l| l.as_ref().is_some_and(|l| l.number == l.run_end));
            let id = move || commit.with(|c| c.as_ref().map(|c| c.id.clone()).unwrap_or_default());
            let parts = BlameLineParts {
                sha: move || {
                    SharedString::from(if uncommitted() {
                        "·······".to_owned()
                    } else {
                        commit.with(|c| c.as_ref().map(|c| c.short_id().to_owned()).unwrap_or_default())
                    })
                },
                author: move || {
                    SharedString::from(if uncommitted() {
                        "You".to_owned()
                    } else {
                        commit.with(|c| c.as_ref().map(|c| c.author.clone()).unwrap_or_default())
                    })
                },
                age: move || {
                    SharedString::from(if uncommitted() {
                        "now".to_owned()
                    } else {
                        commit.with(|c| c.as_ref().map(|c| find::age(now, c.time)).unwrap_or_default())
                    })
                },
                number: move || SharedString::from(line.with(|l| l.as_ref().map(|l| l.number.to_string()).unwrap_or_default())),
                code: move || SharedString::from(line.with(|l| l.as_ref().map(|l| l.text.replace('\t', "    ")).unwrap_or_default())),
                first,
                last,
                focused: move || focused.get() && cursor_run.get() == Some(run()),
                selected: move || !uncommitted() && inspect.at.with(|a| a.as_deref() == Some(id().as_str())),
                hovered: move || !uncommitted() && hovered.get() == Some(run()),
                pressed: move || !uncommitted() && pressed.get() == Some(run()),
                run_label: move || {
                    let start = line.with(|l| l.as_ref().map_or(0, |l| l.number));
                    let lines = if start == run() { format!("Line {start}") } else { format!("Lines {start} to {}", run()) };
                    SharedString::from(commit.with(|c| match c {
                        Some(c) if !c.uncommitted() => {
                            format!("{lines}, commit {}, {}, {}: select in history", c.short_id(), c.author, find::age_spoken(now, c.time))
                        }
                        _ => format!("{lines}, not committed yet"),
                    }))
                },
            };
            blame_line(
                parts,
                &x,
                move |on| hovered.set(if on { Some(run()) } else { None }),
                move |down| pressed.set(if down { Some(run()) } else { None }),
                move || {
                    if !uncommitted() {
                        store.select_in_history(id());
                    }
                },
            )
        },
    )
    .estimated_item_size(zpx(size::DIFF_LINE))
    .viewability(Viewability { item_visible_threshold: Some(Percentage(1.0)), ..Viewability::default() })
    .on_viewable_items_change(move |v: &ViewableItems| {
        visible.replace(v.viewable);
    })
    .element_ref(&list_ref)
    .flex_1();
    // The first lines of a file and revision fade in once.
    let arrive = motion().entering(motion::fade());
    // One Tab stop: the keyboard lands on the selected commit's first
    // run, else the first.
    let land = {
        let lines = lines.clone();
        let starts = starts.clone();
        move || {
            if cursor.get_untracked().is_some() {
                return;
            }
            let at = inspect.at.get_untracked();
            let selected = starts.iter().copied().find(|&i| {
                at.as_deref().is_some_and(|a| lines.lines.get(i).and_then(|l| lines.commits.get(l.commit)).is_some_and(|c| c.id == a))
            });
            cursor.set(selected.or_else(|| starts.first().copied()));
        }
    };
    scroll()
        .horizontal()
        .scroll_value(&x)
        .flex_1()
        .min_h(px(0.0))
        .bind_motion(&arrive)
        .focusable(true)
        .element_ref(&me)
        .on_focus(move || {
            land();
            focused.set(true);
        })
        .on_blur(move || focused.set(false))
        .role(AccessibilityRole::List)
        .label(format!("Blame of {path} at {at_label}"))
        .child(view().w(zpx(width)).h(percentage(1.0)).child(list))
}

/// Blame: its lines, or why there are none. Built again as its shape
/// changes, and as a blame read before is shown for another file or
/// revision (`blame_shown`: Ready to Ready).
fn blame_body(store: Store) -> impl IntoElement {
    let inspect = store.inspect();
    let shape = computed(move || {
        let kind = inspect.blame.with(|b| match b {
            Load::Loading => 0u8,
            Load::Failed(_) => 1,
            Load::Ready(b) if b.binary => 2,
            Load::Ready(b) if b.lines.is_empty() => 3,
            Load::Ready(_) => 4,
        });
        (kind, inspect.blame_shown.get())
    });
    view().relative().flex_1().min_h(px(0.0)).child(dynamic(move || {
        let (shape, _) = shape.get();
        untracked(|| match shape {
            0 => view().flex_1().label("Loading blame").child(blame_skeleton()).into_element(),
            1 => failed(store, move || match inspect.blame.get() {
                Load::Failed(e) => e,
                _ => SharedString::default(),
            })
            .into_element(),
            2 => notice(|| Some("Binary file: no blame".into()), false).into_element(),
            3 => notice(|| Some("Empty file".into()), false).into_element(),
            _ => match inspect.blame.get() {
                Load::Ready(b) => blame_list(store, b).into_element(),
                _ => view().into_element(),
            },
        })
    }))
}

/// A pane's failure: git's line in `destructive` Meta and Try again.
fn failed(store: Store, message: impl Fn() -> SharedString + 'static) -> View {
    view()
        .p(zpx(16.0))
        .gap(zpx(8.0))
        .items_start()
        .child(Type::Meta.apply(text(message)).text_color(move || theme().destructive))
        .child(button("Try again", Variant::Ghost, Size::Sm, move || store.retry_file()))
}

/// The middle pane while a file is shown: its header, then the History
/// diff or the blame, cross-fading as the lens changes. It comes in from
/// the trailing edge, as the diff does.
pub fn file_pane(moves: DiffMotion) -> impl IntoElement {
    let store = store();
    let arrive = motion().entering(motion::enter(
        motion::BASE,
        Easing::EaseOut,
        &[(MotionChannel::Opacity, 0.0), (MotionChannel::TranslateX, motion::travel())],
    ));
    let lens = computed(move || lens(store));
    view().flex_1().min_w(px(0.0)).bind_motion(&arrive).bg(move || theme().background).child(header(store, moves)).child(dynamic(
        move || match lens.get() {
            Lens::History => untracked(|| history_body(store)).into_element(),
            Lens::Blame => untracked(|| blame_body(store)).into_element(),
        },
    ))
}

/// One FILE HISTORY row.
fn history_row(store: Store, list: Memo<Vec<FileCommit>>, at: Position, focused: Signal<bool>) -> impl IntoElement {
    let entry = computed(move || list.with(|l| l.get(at.index()).cloned()));
    let field = move |f: fn(&FileCommit) -> String| move || SharedString::from(entry.with(|e| e.as_ref().map(f).unwrap_or_default()));
    let selected = move || {
        let id = entry.with(|e| e.as_ref().map(|e| e.commit.id.clone()));
        id.is_some() && store.inspect().at.with(|a| *a == id)
    };
    let meta = move |f: &FileCommit| {
        if f.is_work_tree() {
            return "Not committed yet".to_owned();
        }
        let mut m = format!("· {} · {}", f.commit.author, crate::git::date(f.commit.time));
        if let Some(was) = &f.was {
            let _ = write!(m, " · renamed from {was}");
        }
        m
    };
    let label = move |f: &FileCommit| {
        if f.is_work_tree() {
            return "Work in progress, not committed yet".to_owned();
        }
        let mut l =
            format!("{}, {}, {}, commit {}", f.commit.summary, f.commit.author, crate::git::date(f.commit.time), f.commit.short_id());
        if let Some(was) = &f.was {
            let _ = write!(l, ", renamed from {was}");
        }
        l
    };
    let wip = move || entry.with(|e| e.as_ref().is_some_and(FileCommit::is_work_tree));
    commit_line(
        wip,
        field(|f| f.commit.summary.clone()),
        field(|f| f.commit.short_id().to_owned()),
        field(meta),
        field(|f| controls::initials(&f.commit.author)),
        move || entry.with(|e| e.as_ref().map_or(0, |e| controls::hue_of(&e.commit.email))),
        field(label),
        selected,
        move || focused.get(),
        move || {
            if let Some(id) = entry.with_untracked(|e| e.as_ref().map(|e| e.commit.id.clone())) {
                store.select_file_commit(id);
            }
        },
    )
}

/// FILE HISTORY's skeleton: three two-line rows.
fn history_skeleton() -> impl IntoElement {
    skeleton(view().children((0..6).map(|i| {
        let w = [0.7, 0.5, 0.6][i % 3];
        view()
            .h(zpx(44.0))
            .flex_row()
            .items_center()
            .gap(zpx(8.0))
            .px(zpx(12.0))
            .child(view().size(zpx(20.0)).rounded_full().bg(t::skeleton))
            .child(view().flex_1().gap(zpx(8.0)).child(skeleton_bar(percentage(w))).child(skeleton_bar(zpx(120.0))))
    })))
}

/// The right pane while a file is shown: FILE HISTORY, its count, and its
/// commits as two-line rows; ↑ ↓ move the selection while it has the
/// keyboard.
pub fn file_history_pane() -> impl IntoElement {
    let store = store();
    let inspect = store.inspect();
    let list = computed(move || store.file_entries());
    let focused = signal(false);
    let me = element_ref();
    let list_ref = element_ref();
    // The rows in full view, to scroll only when the selection leaves them.
    let visible = stored(None::<(usize, usize)>);
    super::palette::remember_focus(me);
    // Opening puts the keyboard on the list.
    effect(move || {
        inspect.focus.get();
        set_timeout(std::time::Duration::ZERO, move || me.focus());
    });
    let step = move |by: isize| {
        let ids: Vec<String> = list.with_untracked(|l| l.iter().map(|f| f.commit.id.clone()).collect());
        if ids.is_empty() {
            return;
        }
        let at = inspect.at.get_untracked().and_then(|a| ids.iter().position(|i| *i == a)).map_or(-1, |i| i as isize);
        let next = (at + by).clamp(0, ids.len() as isize - 1) as usize;
        store.select_file_commit(ids[next].clone());
        // Revealed at once at the nearest edge: a held key never trails.
        if !visible.with(|v| v.is_some_and(|(a, b)| (a..=b).contains(&next))) {
            let above = visible.with(|v| v.is_some_and(|(a, _)| next < a));
            list_ref.scroll_to_index(next as u32, percentage(if above { 0.0 } else { 1.0 }), px(0.0), false);
        }
    };
    effect(move || {
        if !focused.get() {
            return;
        }
        let keys = KeyOptions { for_focus: true, ..KeyOptions::default() };
        on_key_with("down", keys, move |_| step(1));
        on_key_with("up", keys, move |_| step(-1));
        on_key_with("pagedown", keys, move |_| step(10));
        on_key_with("pageup", keys, move |_| step(-10));
        on_key_with("home", keys, move |_| step(-isize::MAX / 2));
        on_key_with("end", keys, move |_| step(isize::MAX / 2));
    });
    // Commits only: the work in progress is not one. `2000+` while older
    // ones may follow.
    let count = move || list.with(|l| l.iter().filter(|f| !f.is_work_tree()).count());
    let count_text = move || if inspect.more.get() { format!("{}+", count()) } else { count().to_string() };
    let arrive = motion().entering(motion::fade());
    let loading = move || matches!(inspect.log.get(), Load::Loading);
    // The list's failure, or a read's that left the list shown.
    let error = move || match inspect.log.get() {
        Load::Failed(e) => Some(e),
        _ => inspect.note.get(),
    };
    view()
        .flex_1()
        .bind_motion(&arrive)
        .bg(move || theme().background)
        .border_l_1()
        .border_color(move || theme().border)
        .child(
            pane_header(false)
                .gap(zpx(6.0))
                .child(icon_button(Icon::Close, "Close file history", move || store.close_file()))
                .child(Type::Eyebrow.apply(text("FILE HISTORY")).ml(zpx(4.0)))
                .child(Type::Meta.apply(text(count_text)).tabular_nums()),
        )
        .child(when(loading, || after_delay(history_skeleton())))
        .child(when(move || error().is_some(), move || failed(store, move || error().unwrap_or_default())))
        .child(
            view()
                .flex_1()
                .min_h(px(0.0))
                .focusable(true)
                .element_ref(&me)
                .role(AccessibilityRole::List)
                .label(move || SharedString::from(format!("History of {}, {} commits", open_path(store), count_text())))
                .on_focus(move || focused.set(true))
                .on_blur(move || focused.set(false))
                .child(
                    virtual_list(move || list.with(Vec::len), move |at| history_row(store, list, at, focused))
                        .keys(move || list.with(|l| l.iter().map(|f| f.commit.id.clone()).collect::<Vec<_>>()))
                        .estimated_item_size(zpx(44.0))
                        .viewability(Viewability { item_visible_threshold: Some(Percentage(1.0)), ..Viewability::default() })
                        .on_viewable_items_change(move |v: &ViewableItems| {
                            visible.replace(v.viewable);
                        })
                        // Near the end of a page: the next.
                        .on_load_more(move || store.file_log_more())
                        .element_ref(&list_ref)
                        .flex_1(),
                ),
        )
}
