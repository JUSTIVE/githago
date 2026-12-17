//! The file view (docs/design/finding-things.md, A16): in the middle, the
//! selected commit's diff of a file (History) or the file with each line's
//! commit in a gutter (Blame); left of it, between the sidebar and the
//! diff, FILE HISTORY, the commits that touched it, following renames (the
//! right pane shows the chosen commit: `details::commit_pane`;
//! docs/design/file-history-from-diff.md).

use std::fmt::Write as _;

use nsh_base::{diff_view, theme};
use nsh_core::prelude::*;

use crate::find::{self, Blame, FileCommit};
use crate::git::DiffSource;
use crate::shell::details::pane_header;
use crate::shell::diff::DiffMotion;
use crate::shell::flight;
use crate::store::{Lens, Load, Store, store};
use crate::ui::controls::{
    self, BlameLineParts, Size, Variant, after_delay, blame_gutter, blame_line, button, commit_line, icon_button, skeleton, skeleton_bar,
};
use crate::ui::icons::Icon;
use crate::ui::theme::{self as t, motion, size, typography::Type};
use crate::ui::theme::{zpx, zpx_text};

/// The file shown and its lens, now.
fn open_path(store: Store) -> String {
    store.inspect().open.with(|o| o.as_ref().map(|o| o.path.clone()).unwrap_or_default())
}

/// The name of the file whose diff the view was opened from (what Back
/// returns to), else the shown file's.
fn from_name(store: Store) -> String {
    let from = store.inspect().open.with(|o| o.as_ref().and_then(|o| o.from.as_ref().and_then(|d| d.path()).map(str::to_owned)));
    from.map_or_else(|| open_name(store), |p| p.rsplit('/').next().unwrap_or_default().to_owned())
}

/// The shown file's name, untracked.
fn open_name(store: Store) -> String {
    let p = open_path(store);
    p.rsplit('/').next().unwrap_or_default().to_owned()
}

fn lens(store: Store) -> Lens {
    store.inspect().open.with(|o| o.as_ref().map_or(Lens::History, |o| o.lens))
}

/// A Markdown file's Blame shows its blame, not the document (tracked;
/// remembered for every tab, docs/design/markdown-rendering.md §4).
fn markdown_source() -> bool {
    crate::prefs::prefs().get(|s| s.markdown_source)
}

fn set_markdown_source(source: bool) {
    crate::prefs::prefs().update(|s| s.markdown_source = source);
}

/// Whether the Blame of the open file shows the document rendered.
fn rendered(store: Store) -> bool {
    !markdown_source() && crate::markdown::is_markdown_path(&open_path(store))
}

/// Leaves the file view: the diff it came from returns; else the history
/// fades back as after a diff.
pub(super) fn back(store: Store, moves: DiffMotion) {
    let to_diff = store.inspect().open.with_untracked(|o| o.as_ref().is_some_and(|o| o.from.is_some()));
    store.close_file();
    if !to_diff && !reduce_motion() {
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
fn header(
    store: Store,
    moves: DiffMotion,
    back_ref: ElementRef,
    entry: flight::Entry,
    name_flight: Option<flight::NameFlight>,
    root: (f32, f32),
) -> impl IntoElement {
    let inspect = store.inspect();
    let squeeze = crate::shell::diff::Squeeze::new();
    let path = move || open_path(store);
    let shown_path = move || inspect.selected().map_or_else(path, |f| f.path);
    let dir = move || {
        let p = shown_path();
        p.rfind('/').map(|i| p[..=i].to_owned()).unwrap_or_default()
    };
    let name = move || shown_path().rsplit('/').next().unwrap_or_default().to_owned();
    let origin = move || {
        let selected = inspect.selected();
        // Before the list lands (or when the commit is not in it): the
        // commit the view is on, as the diff said.
        let at = inspect.at.get().filter(|a| a != find::WORK_TREE).map(|a| a[..a.len().min(7)].to_owned());
        SharedString::from(match (lens(store), selected) {
            (_, Some(f)) if f.is_work_tree() => "Work in progress".to_owned(),
            (Lens::History, Some(f)) => match &f.was {
                Some(was) => format!("Commit {} · was {was}", f.commit.short_id()),
                None => format!("Commit {}", f.commit.short_id()),
            },
            (Lens::History, None) => at.map(|a| format!("Commit {a}")).unwrap_or_default(),
            (Lens::Blame, Some(f)) => format!("At {}", f.commit.short_id()),
            (Lens::Blame, None) => format!("At {}", at.unwrap_or_else(|| "HEAD".to_owned())),
        })
    };
    let more = element_ref();
    let history = move || lens(store) == Lens::History;
    let from_diff = computed(move || inspect.open.with(|o| o.as_ref().is_some_and(|o| o.from.is_some())));
    let parts = entry.fades_parts();
    // Back, the path and its origin are one view, so they move as one.
    let lead = flight::lead(
        store,
        move || Some(open_path(store)).filter(|p| !p.is_empty()),
        move || squeeze.fold.get(),
        move || flight::intended(entry, "file-pane", root),
    )
    .child(dynamic(move || {
        untracked(|| {
            if from_diff.get() {
                flight::fade_in(
                    icon_button(Icon::Back, "Back to diff", move || back(store, moves))
                        .accessibility_label(move || Some(SharedString::from(format!("Back to diff of {}", from_name(store)))))
                        .element_ref(&back_ref),
                    parts,
                )
                .into_element()
            } else {
                flight::fade_in(icon_button(Icon::Back, "Back to history", move || back(store, moves)).element_ref(&back_ref), parts)
                    .into_element()
            }
        })
    }))
    .child(crate::shell::diff::path_group(squeeze, dir, name, name_flight, parts))
    .child(flight::fade_in(
        Type::Meta
            .apply(text(origin))
            .truncate()
            .min_w(px(0.0))
            .flex_shrink(1.0)
            .on_layout(squeeze.watch_origin())
            // All or nothing: too narrow for it, it is hidden, no gap.
            .style_when(move || squeeze.gone.get(), Styled::hidden),
        parts,
    ));
    pane_header(true)
        .style_with(move |s| s.gap(zpx(if squeeze.fold.get() { 4.0 } else { 8.0 })))
        .on_layout(squeeze.watch())
        .child(lead)
        .child(view().flex_1())
        // Everything right of the spacer keeps its size: the folder, then
        // the origin, give way first.
        .child(flight::fade_in(
            view()
                .flex_row()
                .items_center()
                .style_with(move |s| s.gap(zpx(if squeeze.fold.get() { 4.0 } else { 8.0 })))
                .flex_shrink_0()
                .on_layout(squeeze.watch_tail())
                .child(
                    view()
                        .flex_row()
                        .gap(zpx(4.0))
                        .style_when(move || !history() || squeeze.fold.get(), Styled::hidden)
                        .child(crate::shell::diff::layout_segments(store, move || squeeze.compact.get())),
                )
                .child(
                    view()
                        .style_when(move || !history() || !squeeze.fold.get(), Styled::hidden)
                        .child(crate::shell::diff::layout_toggle(store)),
                )
                .child(view().style_when(move || !history(), Styled::hidden).child(crate::shell::diff::options_menu(store)))
                // A Markdown file's Blame: the document rendered, or its
                // blame (docs/design/markdown-rendering.md §4).
                .child(
                    controls::segments(
                        "Markdown",
                        [
                            controls::word_segment("Rendered", move || !markdown_source(), move || set_markdown_source(false))
                                .into_element(),
                            controls::word_segment("Source", markdown_source, move || set_markdown_source(true)).into_element(),
                        ],
                    )
                    .style_when(move || history() || !crate::markdown::is_markdown_path(&path()), Styled::hidden),
                )
                .child(
                    view()
                        .flex_row()
                        .gap(zpx(4.0))
                        .role(AccessibilityRole::Radiogroup)
                        .label("File view")
                        // Folded into [⋯], which lists File History and Blame.
                        .style_when(move || squeeze.fold.get(), Styled::hidden)
                        .child(controls::segment_compact(
                            Icon::Clock,
                            "History",
                            history,
                            move || store.set_lens(Lens::History),
                            move || squeeze.compact.get(),
                        ))
                        .child(controls::segment_compact(
                            Icon::List,
                            "Blame",
                            move || !history(),
                            move || store.set_lens(Lens::Blame),
                            move || squeeze.compact.get(),
                        )),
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
                ),
            parts,
        ))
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
fn history_body(store: Store, quiet: bool, back: ElementRef) -> impl IntoElement {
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
    let dv = component_ref::<nsh_base::DiffView>();
    let inspect = store.inspect();
    inspect.watch_scroll(move || dv.api::<nsh_base::DiffViewApi>().map(|api| api.scroll_offset().y.0));
    // Opened from a diff, on that same diff: the middle stays where it was
    // read. Another commit's diff starts at the top.
    let from_here = inspect.open.with_untracked(|o| o.as_ref().and_then(|o| o.from.clone())) == store.diff.get_untracked();
    // Set on the view's first layout with its rows, before a frame is
    // drawn: never at the top first, and no timer or hiding.
    let restore = crate::shell::diff::restore_scroll(store, dv, if from_here { inspect.scroll.with(|s| *s) } else { None });
    // After a hunk button acts, the keyboard returns to the same hunk's
    // button, else Back.
    let separator = crate::shell::diff::hunk_separator(store, back);
    view()
        .relative()
        .flex_1()
        .min_h(px(0.0))
        // The diff the user was already reading does not fade in again.
        .when(!quiet, |v| v.bind_motion(&arrive))
        .child(
            diff_view()
                .font_size(zpx_text(13.0))
                .line_height(zpx(size::DIFF_LINE))
                .patch(patch)
                .layout(move || crate::shell::diff::layout(store))
                .render_separator(move |sep: &nsh_base::DiffSeparator| separator(sep))
                .content_inset({
                    let clear = crate::shell::dock::diff_clearance();
                    move || EdgeInsets { bottom: clear(), ..EdgeInsets::default() }
                })
                .on_scroll(restore)
                .component_ref(&dv)
                .flex_1()
                .style_when(move || patch().is_none(), Styled::hidden),
        )
        .child(notice(message, false).pb(crate::shell::dock::diff_clearance()))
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
    let list = list(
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

/// A Markdown file at the blame's revision, rendered: its lines as one
/// document, a column of at most 760 pt centred in the middle, its own
/// images from the work tree.
fn rendered_body(store: Store, blame: &Blame) -> impl IntoElement {
    let path = open_path(store);
    let mut source = String::with_capacity(blame.lines.iter().map(|l| l.text.len() + 1).sum());
    for line in &blame.lines {
        source.push_str(&line.text);
        source.push('\n');
    }
    let root = store.dir.with(|d| d.clone());
    let arrive = motion().entering(motion::fade());
    let at = element_ref();
    #[cfg(debug_assertions)]
    let started = std::time::Instant::now();
    let document = crate::ui::markdown::markdown(source.into(), crate::ui::markdown::Doc::file(root, path.clone()));
    #[cfg(debug_assertions)]
    let (built, first) = (started.elapsed(), stored(true));
    scroll()
        .flex_1()
        .min_h(px(0.0))
        .bind_motion(&arrive)
        .element_ref(&at)
        .test_id("markdown-file")
        .label(format!("{path}, rendered"))
        .child(
            view()
                .w_full()
                .items_center()
                .px(zpx(24.0))
                .pt(zpx(20.0))
                .pb(crate::shell::dock::diff_clearance())
                .on_layout(move |_: &Bounds<Points>| {
                    #[cfg(debug_assertions)]
                    if first.replace(false) {
                        super::scene::perf_markdown(at, built);
                    }
                    let _ = at;
                })
                .child(view().w_full().max_w(zpx(760.0)).child(document)),
        )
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
        (kind, inspect.blame_shown.get(), rendered(store))
    });
    view().relative().flex_1().min_h(px(0.0)).child(dynamic(move || {
        let (shape, _, rendered) = shape.get();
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
                Load::Ready(b) if rendered => rendered_body(store, &b).into_element(),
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
    // Opened from a diff of a commit's file, the middle is the same diff:
    // it neither travels nor fades. A work-tree file's diff may differ, so
    // its body fades in place; a stash's file (and the history's) enters.
    let from = store.inspect().open.with_untracked(|o| o.as_ref().and_then(|o| o.from.clone()));
    let still = matches!(from, Some(DiffSource::Commit { .. }));
    // Where a view of it flies in (docs/design/shared-element-transitions.md,
    // 4), its root plays nothing, or the flying view would carry the pane's
    // opacity and slide with it: the diff's leading group flies (T7), or a
    // file's name from the row of Insights' list (T11).
    let repo = flight::repo_id(store);
    let name_key = flight::open_key(&repo, &untracked(|| open_path(store)), "");
    let entry = if !flight::on() {
        flight::Entry::Today
    } else if from.is_some() {
        flight::Entry::Rest
    } else if flight::shown(&name_key) {
        flight::Entry::Fly
    } else {
        flight::Entry::Slide
    };
    let name_flight = if entry == flight::Entry::Fly {
        flight::NameFlight::of(Some(name_key), move || flight::intended(entry, "file-pane", (1.0, 0.0)))
    } else {
        None
    };
    let travels = match entry {
        flight::Entry::Today | flight::Entry::Slide => matches!(from, None | Some(DiffSource::Stash { .. })),
        _ => false,
    };
    let first = stored(true);
    let back_ref = element_ref();
    let lens = computed(move || lens(store));
    let root = if travels { (0.0, motion::travel()) } else { (1.0, 0.0) };
    view()
        .flex_1()
        .min_w(px(0.0))
        .when(travels, |v| v.bind_motion(&arrive))
        .bg(move || theme().background)
        .child(header(store, moves, back_ref, entry, name_flight, root))
        .child(dynamic(move || match lens.get() {
            Lens::History => {
                let quiet = first.replace(false) && still;
                untracked(|| history_body(store, quiet, back_ref)).into_element()
            }
            Lens::Blame => {
                first.replace(false);
                untracked(|| blame_body(store)).into_element()
            }
        }))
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

/// FILE HISTORY's skeleton: `rows` two-line rows.
fn history_skeleton(rows: usize) -> impl IntoElement {
    skeleton(view().children((0..rows).map(|i| {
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

/// The column left of the diff while a file is shown: FILE HISTORY, its
/// count, and its commits as two-line rows; ↑ ↓ move the selection while it
/// has the keyboard. It is as wide as `FILE_HISTORY_W` and has no ×: Back
/// and Escape leave the file view.
pub fn file_history_column() -> impl IntoElement {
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
    // Fades in from the leading edge as the layout glides.
    let arrive = motion().entering(motion::enter(
        motion::FAST,
        Easing::EaseOut,
        &[(MotionChannel::Opacity, 0.0), (MotionChannel::TranslateX, -motion::slide())],
    ));
    // The commit the view was opened on, scrolled into view once listed
    // (centred, not animated: a glide through hundreds of rows would make
    // the user wait). It waits for the list's first layout, no timer.
    let revealed = stored(false);
    let laid = stored(false);
    let pending = stored(None::<usize>);
    let reveal = move |i: usize| list_ref.scroll_to_index(i as u32, percentage(0.5), px(0.0), false);
    effect(move || {
        let at = inspect.at.get();
        let reading = inspect.log.with(|l| matches!(l, Load::Loading));
        let found = list.with(|l| at.as_ref().and_then(|at| l.iter().position(|f| &f.commit.id == at)));
        // Another file's list: its reveal is its own.
        if reading {
            revealed.replace(false);
            return;
        }
        if revealed.with(|r| *r) {
            return;
        }
        if let Some(i) = found {
            revealed.replace(true);
            if i > 0 {
                // The rows are counted in this turn; the scroll follows it.
                if laid.with(|l| *l) {
                    set_timeout(std::time::Duration::ZERO, move || reveal(i));
                } else {
                    pending.replace(Some(i));
                }
            }
        }
    });
    let on_layout = move |b: &Bounds<Points>| {
        if b.size.height.0 > 0.0 {
            laid.replace(true);
            if let Some(i) = pending.replace(None) {
                reveal(i);
            }
        }
    };
    // The commit being read is not in the file's log (a merge's first-parent
    // diff, a rename `--follow` misses): no row is selected, and why.
    let unlisted = move || {
        let at = inspect.at.get().filter(|a| a != find::WORK_TREE)?;
        // Not while older pages are still read for it.
        let listed = inspect.log.with(|l| matches!(l, Load::Ready(_))) && inspect.selected().is_none() && !inspect.seeking();
        listed.then(|| SharedString::from(format!("Commit {} is not in this file's log", &at[..at.len().min(7)])))
    };
    let loading = move || matches!(inspect.log.get(), Load::Loading);
    let searching = move || inspect.seeking();
    // The list's failure, or a read's that left the list shown.
    let error = move || match inspect.log.get() {
        Load::Failed(e) => Some(e),
        _ => inspect.note.get(),
    };
    view()
        .w(zpx(t::FILE_HISTORY_W))
        .flex_shrink_0()
        .bind_motion(&arrive)
        .bg(move || theme().background)
        // The one new line: a hairline between the column and the diff.
        .border_r_1()
        .border_color(move || theme().border)
        .role(AccessibilityRole::Group)
        .label("File history")
        .child(
            pane_header(false)
                .gap(zpx(6.0))
                .child(Type::Eyebrow.apply(text("FILE HISTORY")))
                .child(Type::Meta.apply(text(count_text)).tabular_nums()),
        )
        .child(when(
            move || unlisted().is_some(),
            move || {
                let arrive = motion().entering(motion::fade());
                Type::Meta
                    .apply(text(move || unlisted().unwrap_or_default()))
                    .role(AccessibilityRole::Text)
                    .px(zpx(12.0))
                    .py(zpx(8.0))
                    .bind_motion(&arrive)
            },
        ))
        .child(when(loading, || after_delay(history_skeleton(6))))
        .child(when(move || error().is_some(), move || failed(store, move || error().unwrap_or_default())))
        .child(
            view()
                .flex_1()
                .min_h(px(0.0))
                .pb(super::dock::sidebar_clearance())
                .on_layout(on_layout)
                .focusable(true)
                .element_ref(&me)
                .role(AccessibilityRole::List)
                .label(move || SharedString::from(format!("History of {}, {} commits", open_path(store), count_text())))
                .on_focus(move || focused.set(true))
                .on_blur(move || focused.set(false))
                .child(
                    nsh_core::element::list(move || list.with(Vec::len), move |at| history_row(store, list, at, focused))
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
        // Older pages are read for the commit the view was opened on: the
        // skeleton shows under the rows already listed.
        .child(when(move || searching() && !loading(), || after_delay(history_skeleton(3))))
}
