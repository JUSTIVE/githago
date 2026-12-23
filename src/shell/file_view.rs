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
use crate::keymap::CommandId;
use crate::settings::FileDisplay;
use crate::shell::details::pane_header;
use crate::shell::diff::DiffMotion;
use crate::shell::flight;
use crate::store::{Lens, Load, Store, TextRead, store};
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

/// The origin text's first word: File is the file at that point, not a
/// change.
fn origin_word(display: FileDisplay) -> &'static str {
    if display == FileDisplay::File { "At" } else { "Commit" }
}

/// What the History lens shows of the file (tracked): the saved choice.
fn display(store: Store) -> FileDisplay {
    store.file_display()
}

/// The History lens in File: the file's text, no diff (tracked).
fn plain(store: Store) -> bool {
    lens(store) == Lens::History && display(store) == FileDisplay::File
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

/// The room the History lens's tail needs with glyphs for Unified, Split,
/// History and Blame and words for Diff, Full and File, in points at
/// 100 %: the header folds when the name and this would not fit
/// (docs/design/file-display.md §2.2).
const TAIL_MIN: f32 = 290.0;

/// The room the folded tail needs: the layout toggle, [⚙], the words of
/// Diff, Full and File and [⋯]. The display words stay while this fits;
/// only a name that leaves less puts them in [⋯] too.
const TAIL_TIGHT: f32 = 232.0;

/// The command that chooses `d`.
fn display_command(d: FileDisplay) -> CommandId {
    match d {
        FileDisplay::Diff => CommandId::DiffDisplayDiff,
        FileDisplay::Full => CommandId::DiffDisplayFull,
        FileDisplay::File => CommandId::DiffDisplayFile,
    }
}

/// A display segment's hint: what it shows, then its key.
fn display_hint(d: FileDisplay, key: Option<String>) -> String {
    let words = match d {
        FileDisplay::Diff => "Diff · changed lines and their context",
        FileDisplay::Full => "Full · the whole file, changes marked",
        FileDisplay::File => "File · the file at this commit",
    };
    match key {
        Some(key) => format!("{words}  {key}"),
        None => words.to_owned(),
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
    let squeeze = crate::shell::diff::Squeeze::with_tail_mins(TAIL_MIN, TAIL_TIGHT);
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
            // File is the file at that point, not a change: `At`, as Blame.
            (Lens::History, Some(f)) => {
                let word = origin_word(display(store));
                match &f.was {
                    Some(was) => format!("{word} {} · was {was}", f.commit.short_id()),
                    None => format!("{word} {}", f.commit.short_id()),
                }
            }
            (Lens::History, None) => {
                let word = origin_word(display(store));
                at.map(|a| format!("{word} {a}")).unwrap_or_default()
            }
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
                        .style_when(move || !history() || squeeze.fold.get() || plain(store), Styled::hidden)
                        .child(crate::shell::diff::layout_segments(store, move || squeeze.compact.get())),
                )
                .child(
                    view()
                        .style_when(move || !history() || !squeeze.fold.get() || plain(store), Styled::hidden)
                        .child(crate::shell::diff::layout_toggle(store)),
                )
                .child(view().style_when(move || !history() || plain(store), Styled::hidden).child(crate::shell::diff::options_menu(store)))
                // A Markdown file's Blame, or its File: the document
                // rendered, or its source (docs/design/markdown-rendering.md
                // §4, docs/design/file-display.md §2.1).
                .child(
                    controls::segments(
                        "Markdown",
                        [
                            controls::word_segment("Rendered", move || !markdown_source(), move || set_markdown_source(false))
                                .into_element(),
                            controls::word_segment("Source", markdown_source, move || set_markdown_source(true)).into_element(),
                        ],
                    )
                    .style_when(move || (history() && !plain(store)) || !crate::markdown::is_markdown_path(&path()), Styled::hidden),
                )
                // Diff, Full or File, remembered for every tab. They stay
                // while History and Blame fold into [⋯]; a name too long
                // for even these puts them there too.
                .child(
                    controls::segments(
                        "Display",
                        FileDisplay::ALL.map(|d| {
                            let id = display_command(d);
                            controls::with_hint_bound(
                                controls::word_segment(d.name(), move || display(store) == d, move || store.set_file_display(d)),
                                move || SharedString::from(display_hint(d, crate::prefs::shortcut_label(id))),
                            )
                            .into_element()
                        }),
                    )
                    .style_when(move || !history() || squeeze.shut.get(), Styled::hidden),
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
                            super::file_menu::open_under_file(store, shown_path(), more);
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

/// A line in the middle of a pane with a smaller line under it.
fn notice_with(message: &'static str, under: impl Fn() -> Option<SharedString> + Copy + 'static) -> View {
    view()
        .absolute()
        .top(px(0.0))
        .bottom(px(0.0))
        .left(px(0.0))
        .right(px(0.0))
        .items_center()
        .justify_center()
        .gap(zpx(4.0))
        .pb(crate::shell::dock::diff_clearance())
        .child(Type::Body.apply(text(message)).text_color(move || theme().muted_foreground))
        .child(Type::Meta.apply(text(move || under().unwrap_or_default())).text_color(move || theme().muted_foreground))
}

/// A large diff or file waits behind one line and two buttons: Show
/// anyway, and the way back to a smaller read (docs/design/file-display.md
/// §5.5).
fn large_notice(
    visible: impl Fn() -> bool + Copy + 'static,
    message: impl Fn() -> SharedString + Copy + 'static,
    show: impl Fn() + Copy + 'static,
    other: (&'static str, &'static str, impl Fn() + Copy + 'static),
) -> View {
    let arrive = motion().entering(motion::fade());
    view()
        .absolute()
        .top(px(0.0))
        .bottom(px(0.0))
        .left(px(0.0))
        .right(px(0.0))
        .items_center()
        .justify_center()
        .gap(zpx(12.0))
        .pb(crate::shell::dock::diff_clearance())
        .style_when(move || !visible(), Styled::hidden)
        .bind_motion(&arrive)
        .child(Type::Body.apply(text(message)).text_color(move || theme().muted_foreground))
        .child(
            view()
                .flex_row()
                .gap(zpx(8.0))
                .child(button("Show anyway", Variant::Default, Size::Sm, show).accessibility_label("Show the large file anyway"))
                .child(button(other.0, Variant::Ghost, Size::Sm, other.2).accessibility_label(other.1)),
        )
}

/// One change of a Full or Diff body: its lines in the new text and where
/// its rows are, in points from the top of all rows.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Change {
    new_start: u32,
    new_lines: u32,
    top: f32,
    bottom: f32,
}

impl Change {
    fn end(self) -> u32 {
        self.new_start + self.new_lines
    }
}

/// The changes of the diff view, with their rows' boxes.
fn changes_of(api: &nsh_base::DiffViewApi) -> Vec<Change> {
    let bounds = api.hunk_bounds();
    api.hunks()
        .into_iter()
        .filter_map(|h| {
            let b = bounds.iter().find(|b| b.index == h.index)?.bounds;
            Some(Change { new_start: h.new_start, new_lines: h.new_lines, top: b.origin.y.0, bottom: b.origin.y.0 + b.size.height.0 })
        })
        .collect()
}

/// The line of the new text at the top of rows scrolled `y` points: whole
/// file rows are one per line between the changes.
fn top_line(changes: &[Change], y: f32, line_h: f32) -> u32 {
    let rows = |points: f32| (points / line_h).floor().max(0.0) as u32;
    let Some(i) = changes.iter().rposition(|c| c.top <= y) else {
        return match changes.first() {
            Some(c) => c.new_start.saturating_sub((((c.top - y) / line_h).ceil().max(0.0)) as u32).max(1),
            None => rows(y) + 1,
        };
    };
    let c = changes[i];
    if y < c.bottom {
        // Inside a change: its rows are its deleted lines, then its added.
        (c.new_start + rows(y - c.top)).min(c.new_start + c.new_lines.saturating_sub(1)).max(1)
    } else if let Some(n) = changes.get(i + 1).filter(|n| n.top - y < y - c.bottom) {
        // Nearer the next change: counted back from it. A Diff body's rows
        // between two git hunks (the trailing context, a 'Lines …'
        // separator, the leading context) are not one per line, so a count
        // forward from the earlier change would run past the lines git
        // skipped.
        n.new_start.saturating_sub(((n.top - y) / line_h).ceil() as u32).max(1)
    } else {
        c.end() + rows(y - c.bottom)
    }
}

/// The scroll offset that puts `line` of the new text at the top of the
/// rows of a whole-file diff (the inverse of [`top_line`]).
fn line_y(changes: &[Change], line: u32, line_h: f32) -> f32 {
    let y = match changes.iter().rposition(|c| c.end() <= line) {
        Some(i) => changes[i].bottom + (line - changes[i].end()) as f32 * line_h,
        None => match changes.first() {
            Some(c) => c.top + (line as f32 - c.new_start as f32) * line_h,
            None => line.saturating_sub(1) as f32 * line_h,
        },
    };
    y.max(0.0)
}

/// The change nearest the lines `line` of the new text (a Diff body shows
/// only the lines around its changes).
fn nearest_change(changes: &[Change], line: u32) -> Option<usize> {
    changes
        .iter()
        .enumerate()
        .min_by_key(|(_, c)| {
            let last = c.new_start + c.new_lines.saturating_sub(1);
            if line < c.new_start { c.new_start - line } else { line.saturating_sub(last) }
        })
        .map(|(i, _)| i)
}

/// Whether a patch is git's line for a file with no text.
fn binary_patch(patch: &str) -> bool {
    patch.lines().any(|l| l.starts_with("Binary files ") || l == "GIT binary patch")
}

/// History in Diff or Full: the selected commit's diff of the file, under
/// its path there. Full reads the whole file as one hunk, without the
/// hunk's separator row, and starts at its first change.
fn history_body(store: Store, quiet: bool, back: ElementRef, full: bool) -> impl IntoElement {
    let held = move || full && store.patch_extra.with(crate::store::PatchExtra::held);
    // A patch read with another context (Diff's, as Full is chosen, or the
    // other way) is not this body's: it waits for its own.
    let fresh = move || store.patch_extra.with(|e| e.whole) == full;
    let patch = move || match store.patch.get() {
        Load::Ready(p) if fresh() && !(p.trim().is_empty() || held() || full && binary_patch(&p)) => Some(p),
        _ => None,
    };
    let message = move || match store.patch.get() {
        Load::Failed(e) => Some(e),
        Load::Ready(_) if !fresh() => None,
        Load::Ready(p) if p.trim().is_empty() => Some("No changes to this file in this commit".into()),
        Load::Ready(p) if full && binary_patch(&p) => Some("Binary file: no text to show".into()),
        _ => None,
    };
    let arrive = motion().entering(motion::fade());
    let dv = component_ref::<nsh_base::DiffView>();
    let inspect = store.inspect();
    inspect.watch_scroll(move || dv.api::<nsh_base::DiffViewApi>().map(|api| api.scroll_offset().y.0));
    // Opened from a diff, on that same diff: the middle stays where it was
    // read. Another commit's diff starts at the top.
    let from_here = !full && inspect.open.with_untracked(|o| o.as_ref().and_then(|o| o.from.clone())) == store.diff.get_untracked();
    // Set on the view's first layout with its rows, before a frame is
    // drawn: never at the top first, and no timer or hiding.
    let restore = crate::shell::diff::restore_scroll(store, dv, if from_here { inspect.scroll.with(|s| *s) } else { None });
    // The line a display switch kept at the top, else Full's first change,
    // three lines down from the top: at once as the patch lands (and each
    // time another does), then as the view lays its rows out.
    let keep = stored(inspect.keep_line.replace(None));
    let want = stored(full || keep.with(|k| k.is_some()));
    let line_h = || crate::ui::theme::zf(size::DIFF_LINE);
    let jump = move || {
        if !want.with(|w| *w) || !matches!(untracked(|| store.patch.get()), Load::Ready(_)) || !untracked(fresh) {
            return;
        }
        let Some(api) = dv.api::<nsh_base::DiffViewApi>() else { return };
        let changes = changes_of(&api);
        if changes.is_empty() {
            return;
        }
        want.replace(false);
        match keep.replace(None) {
            Some(line) if full => api.set_scroll_offset(Point::new(px(0.0), px(line_y(&changes, line, line_h())))),
            Some(line) => {
                if let Some(i) = nearest_change(&changes, line) {
                    api.go_to_hunk(i as u32);
                }
            }
            None => {
                let y = (changes[0].new_start as f32 - 3.0).max(0.0) * line_h();
                api.set_scroll_offset(Point::new(px(0.0), px(y)));
            }
        }
    };
    effect(move || {
        store.patch.with(|_| ());
        untracked(|| want.replace(full || keep.with(|k| k.is_some())));
        set_timeout(std::time::Duration::ZERO, jump);
    });
    // The line at the top, for the next display to keep.
    inspect.watch_top_line(move || {
        let api = dv.api::<nsh_base::DiffViewApi>()?;
        Some(top_line(&changes_of(&api), api.scroll_offset().y.0, line_h()))
    });
    let on_scroll = move |e: &nsh_base::DiffViewEvent| {
        restore(e);
        jump();
    };
    // After a hunk button acts, the keyboard returns to the same hunk's
    // button, else Back.
    let separator = crate::shell::diff::hunk_separator(store, back);
    // ⌥↓ / ⌥↑: the next and previous change.
    let step = move |by: isize| {
        let Some(api) = dv.api::<nsh_base::DiffViewApi>() else { return };
        let n = api.hunks().len();
        if n == 0 {
            return;
        }
        let next = match api.current_hunk() {
            Some(at) => (at as isize + by).clamp(0, n as isize - 1),
            None => 0,
        };
        api.go_to_hunk(next as u32);
    };
    let keys = || KeyOptions { when: nsh_core::keymap::When::NotEditing, ..KeyOptions::default() };
    super::keys::bind(CommandId::DiffNextHunk, keys(), move || step(1));
    super::keys::bind(CommandId::DiffPreviousHunk, keys(), move || step(-1));
    let file = open_path(store);
    let label = move || {
        let at = store.inspect().selected().map_or_else(String::new, |f| {
            if f.is_work_tree() { "work in progress".to_owned() } else { format!("commit {}", f.commit.short_id()) }
        });
        SharedString::from(if full { format!("{file}, {at}, whole file") } else { format!("{file}, {at}") })
    };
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
                .render_separator(move |sep: &nsh_base::DiffSeparator| if full { view().h(px(0.0)).into_element() } else { separator(sep) })
                .content_inset({
                    let clear = crate::shell::dock::diff_clearance();
                    move || EdgeInsets { bottom: clear(), ..EdgeInsets::default() }
                })
                .on_scroll(on_scroll)
                .component_ref(&dv)
                .test_id("file-diff")
                .accessibility_label(label)
                .flex_1()
                .style_when(move || patch().is_none(), Styled::hidden),
        )
        .child(notice(message, false).pb(crate::shell::dock::diff_clearance()))
        .child(large_notice(
            move || full && matches!(store.patch.get(), Load::Ready(_)) && held(),
            move || SharedString::from(store.patch_extra.with(|e| e.facts.notice())),
            move || store.show_large_diff(),
            ("Changes only", "Show changes only", move || store.set_file_display(FileDisplay::Diff)),
        ))
}

/// Twelve skeleton lines of a file's text: a number bar, a gap and a code
/// bar of varying length.
fn text_skeleton() -> impl IntoElement {
    skeleton(view().pt(zpx(8.0)).children((0..12).map(|i| {
        let code = [0.5, 0.35, 0.62, 0.28, 0.44, 0.55][i % 6];
        view()
            .h(zpx(size::DIFF_LINE))
            .flex_row()
            .items_center()
            .pl(zpx(12.0))
            .child(skeleton_bar(zpx(24.0)))
            .child(view().w(zpx(12.0)))
            .child(skeleton_bar(percentage(code)))
    })))
    .label("Loading file")
}

/// The file's text in a read-only code view: one number column, syntax
/// colours from the path, no marks.
fn code_view(store: Store, text: SharedString, at: f32, ed: ComponentRef<nsh_base::Editor>) -> impl IntoElement {
    let path = open_path(store);
    let line_h = crate::ui::theme::zf(size::DIFF_LINE);
    store.inspect().watch_top_line(move || {
        let api = ed.api::<nsh_base::EditorApi>()?;
        Some((api.scroll_offset().y.0 / line_h).floor().max(0.0) as u32 + 1)
    });
    // Where the text was scrolled to (another version of the same file, or
    // the same text again): put back once the rows are laid out.
    let pending = stored(at > 0.0);
    let on_layout = move |_: &Bounds<Points>| {
        if pending.replace(false) {
            set_timeout(std::time::Duration::ZERO, move || restore_offset(ed, at, 0));
        }
    };
    let selected = untracked(|| store.inspect().selected());
    let label = match &selected {
        Some(f) if f.is_work_tree() => format!("{path}, work in progress"),
        Some(f) => format!("{path} at {}", f.commit.short_id()),
        None => path.clone(),
    };
    let arrive = motion().entering(motion::fade());
    // The last newline ends the last line; it does not start another.
    let shown = SharedString::from(text.strip_suffix('\n').unwrap_or(&text).to_owned());
    // The caret's line is not marked in a view with no caret to see.
    let mut classes = nsh_base::EditorClasses::default();
    classes.active_line_number = Some("text-muted-foreground".into());
    view()
        .relative()
        .flex_1()
        .min_h(px(0.0))
        .pt(zpx(8.0))
        .pb(crate::shell::dock::diff_clearance())
        .bind_motion(&arrive)
        .test_id("file-text")
        .on_layout(on_layout)
        .child(
            nsh_base::editor()
                .value(shown)
                .classes(classes)
                .read_only(true)
                .language(path)
                .line_numbers(true)
                .folding(false)
                .active_line(false)
                .indent_guides(false)
                .show_whitespaces(false)
                .scroll_beyond_last_line(false)
                .soft_wrap(false)
                .font_size(zpx_text(13.0))
                .line_height(zpx(size::DIFF_LINE))
                .accessibility_label(label)
                .component_ref(&ed)
                .flex_1(),
        )
}

/// Scrolls the code view to `y`, again a few frames later while the rows
/// are not all laid out to reach it.
fn restore_offset(ed: ComponentRef<nsh_base::Editor>, y: f32, tries: u32) {
    let Some(api) = ed.api::<nsh_base::EditorApi>() else { return };
    api.set_scroll_offset(Point::new(px(0.0), px(y)));
    if (api.scroll_offset().y.0 - y).abs() > 1.0 && tries < 10 {
        set_timeout(std::time::Duration::from_millis(16), move || restore_offset(ed, y, tries + 1));
    }
}

/// History in File: the file as it was at the selected commit (the work
/// tree's for the work in progress), or why there is none to show.
fn file_body(store: Store) -> impl IntoElement {
    let inspect = store.inspect();
    // Narrow reads: a settings save that moves neither does not build the
    // text again.
    let markdown_on = computed(markdown_source);
    let path = computed(move || open_path(store));
    // The code view shown: its top line is what the next one keeps.
    let shown = component_ref::<nsh_base::Editor>();
    view().relative().flex_1().min_h(px(0.0)).child(dynamic(move || {
        let read = inspect.text.get();
        let forced = inspect.text_forced.get();
        let rendered = path.with(|p| crate::markdown::is_markdown_path(p)) && !markdown_on.get();
        let line_h = crate::ui::theme::zf(size::DIFF_LINE);
        // The line kept at the top: noted by a display switch, or as the
        // text of another version was asked for.
        // Only the code view takes it: until the text it was meant for is
        // on screen, it stays noted.
        let at = move || untracked(|| inspect.keep_line.replace(None)).map_or(0.0, |line| line.saturating_sub(1) as f32 * line_h);
        // A text of another version (the one last read in File, before
        // Diff steps) is not drawn for the selected one.
        let stale = inspect.text_stale();
        // The skeleton drawn for a stale text is built again once the key
        // asked comes back to the text held (a read of it cached, or landed
        // before): without this nothing moves it (specs/FileText.tla,
        // `Shows`). Only this arm listens, so a code view stays put while a
        // read of another version runs.
        if stale && !matches!(read, Load::Loading) {
            inspect.track_text_asked();
        }
        untracked(|| match read {
            Load::Loading => after_delay(text_skeleton()).into_element(),
            Load::Ready(_) if stale => after_delay(text_skeleton()).into_element(),
            Load::Failed(e) => failed(store, move || e.clone()).into_element(),
            Load::Ready(TextRead::Binary) => notice(|| Some("Binary file: no text to show".into()), false).into_element(),
            Load::Ready(TextRead::Missing) => {
                if inspect.selected().is_some_and(|f| f.is_work_tree()) {
                    notice(|| Some("Deleted in the work tree".into()), false).into_element()
                } else {
                    notice_with("Deleted in this commit", || Some("Diff and Full show what it held".into())).into_element()
                }
            }
            Load::Ready(TextRead::Text(t, _)) if t.is_empty() => notice(|| Some("Empty file".into()), false).into_element(),
            Load::Ready(TextRead::Text(_, facts)) if facts.large() && !forced => large_notice(
                || true,
                move || SharedString::from(facts.file_notice()),
                move || store.show_large_text(),
                ("Show the diff", "Show the diff", move || store.set_file_display(FileDisplay::Diff)),
            )
            .into_element(),
            Load::Ready(TextRead::Text(t, _)) if rendered && crate::markdown::is_markdown_path(&open_path(store)) => {
                rendered_document(store, t.to_string()).into_element()
            }
            Load::Ready(TextRead::Text(t, _)) => code_view(store, t, at(), shown).into_element(),
        })
    }))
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
    let mut source = String::with_capacity(blame.lines.iter().map(|l| l.text.len() + 1).sum());
    for line in &blame.lines {
        source.push_str(&line.text);
        source.push('\n');
    }
    rendered_document(store, source)
}

/// A Markdown file's `source` rendered as the page of [`rendered_body`].
fn rendered_document(store: Store, source: String) -> impl IntoElement {
    let path = open_path(store);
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
    let asked = computed(move || (lens.get(), display(store)));
    // The body shown. Between Diff and Full it changes once the patch read
    // for the new one has landed: until then the one on screen stays, its
    // separators and all, not the other's patch drawn as its own.
    let shown = signal(untracked(|| asked.get()));
    effect(move || {
        let want = asked.get();
        let whole = store.patch_extra.with(|e| e.whole);
        let ready = store.patch.with(|p| matches!(p, Load::Ready(_)));
        untracked(|| {
            let now = shown.get();
            let diffish = |b: (Lens, FileDisplay)| b.0 == Lens::History && b.1 != FileDisplay::File;
            let waits = diffish(want) && diffish(now) && ready && whole != (want.1 == FileDisplay::Full);
            if now != want && !waits {
                shown.set(want);
            }
        });
    });
    // ⌃⌘1 – ⌃⌘3 choose Diff, Full and File while the History lens shows.
    for d in FileDisplay::ALL {
        super::keys::bind_while(
            display_command(d),
            KeyOptions::default(),
            move || lens.get() == Lens::History,
            move || store.set_file_display(d),
        );
    }
    let root = if travels { (0.0, motion::travel()) } else { (1.0, 0.0) };
    view()
        .flex_1()
        .min_w(px(0.0))
        .when(travels, |v| v.bind_motion(&arrive))
        .bg(move || theme().background)
        .child(header(store, moves, back_ref, entry, name_flight, root))
        .child(dynamic(move || match shown.get() {
            (Lens::History, FileDisplay::File) => {
                first.replace(false);
                untracked(|| file_body(store)).into_element()
            }
            (Lens::History, d) => {
                let quiet = first.replace(false) && still;
                untracked(|| history_body(store, quiet, back_ref, d == FileDisplay::Full)).into_element()
            }
            (Lens::Blame, _) => {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_origin_says_at_only_in_file() {
        assert_eq!(origin_word(FileDisplay::Diff), "Commit");
        assert_eq!(origin_word(FileDisplay::Full), "Commit");
        assert_eq!(origin_word(FileDisplay::File), "At");
    }

    /// Two changes in a whole-file diff at 20 points a row: lines 5 (one
    /// deleted, one added) and 10 (one added), the rows' boxes as laid out.
    fn changes() -> Vec<Change> {
        vec![
            Change { new_start: 5, new_lines: 1, top: 80.0, bottom: 120.0 },
            Change { new_start: 10, new_lines: 1, top: 200.0, bottom: 220.0 },
        ]
    }

    #[test]
    fn a_line_and_its_offset_are_each_others_inverse() {
        let changes = changes();
        for line in [1, 3, 6, 7, 10, 11, 25] {
            let y = line_y(&changes, line, 20.0);
            assert_eq!(top_line(&changes, y, 20.0), line, "line {line} at {y}");
        }
        assert!((line_y(&[], 11, 20.0) - 200.0).abs() < 0.01, "no changes: a row a line");
        assert_eq!(top_line(&[], 200.0, 20.0), 11);
    }

    /// A Diff body: change at line 10 (rows 100..120), then 3 context rows,
    /// a separator row, 3 context rows and the change at line 64 (rows
    /// 260..280). The lines 14..=60 are not in the rows.
    #[test]
    fn a_top_in_another_hunk_counts_back_from_its_change() {
        let changes = vec![
            Change { new_start: 10, new_lines: 1, top: 100.0, bottom: 120.0 },
            Change { new_start: 64, new_lines: 1, top: 260.0, bottom: 280.0 },
        ];
        // The first trailing context row is line 11.
        assert_eq!(top_line(&changes, 120.0, 20.0), 11);
        assert_eq!(top_line(&changes, 150.0, 20.0), 12);
        // The leading context of the second hunk: three lines above 64.
        assert_eq!(top_line(&changes, 200.0, 20.0), 61);
        assert_eq!(top_line(&changes, 240.0, 20.0), 63);
        // The separator row (180..200) is nearer the leading context.
        assert_eq!(top_line(&changes, 195.0, 20.0), 60);
        assert_eq!(top_line(&changes, 260.0, 20.0), 64);
    }

    #[test]
    fn the_nearest_change_is_the_one_to_go_to() {
        let changes = changes();
        assert_eq!(nearest_change(&changes, 1), Some(0));
        assert_eq!(nearest_change(&changes, 8), Some(1));
        assert_eq!(nearest_change(&changes, 40), Some(1));
        assert_eq!(nearest_change(&[], 3), None);
    }
}
