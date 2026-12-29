//! The sidebar's GitHub groups: open pull requests and issues, through
//! `gh`. A pull request's row opens the PR pane (B2); an issue's opens its
//! page in the browser.

use nsh_core::prelude::*;

use crate::github::{CheckState, Issue, PullRequest, PullState};
use crate::store::{Load, Store};
use crate::ui::controls::{PullMark, Size, Status, Variant, empty_row, glyph_button, icon_button, item_row, pull_row, sticky_section};
use crate::ui::icons::Icon;
use crate::ui::theme::size;
use crate::ui::theme::zpx;

/// A check state as the `ui` layer marks it, and what a screen reader
/// hears for a commit's mark ("Checks passed").
pub(super) fn status_of(state: CheckState) -> (Status, SharedString) {
    let status = match state {
        CheckState::Success => Status::Passed,
        CheckState::Failure => Status::Failed,
        CheckState::Pending => Status::Running,
        CheckState::Neutral => Status::Neutral,
    };
    let spoken = state.spoken();
    let mut spoken_cap = spoken[..1].to_ascii_uppercase();
    spoken_cap.push_str(&spoken[1..]);
    (status, spoken_cap.into())
}

/// A pull request's state as its glyph wears it.
fn mark_of(state: PullState) -> PullMark {
    match state {
        PullState::Open => PullMark::Open,
        PullState::Draft => PullMark::Draft,
        PullState::Merged => PullMark::Merged,
        PullState::Closed => PullMark::Closed,
    }
}

/// What a screen reader hears for a pull request's row: its number and
/// title, its state, and its checks together when it has any ("#7 Fix
/// the login, Draft, checks failed").
pub(super) fn pull_spoken(pr: &PullRequest, checks: Option<CheckState>) -> String {
    let mut spoken = format!("#{} {}, {}", pr.number, pr.title, pr.pull_state().word());
    if let Some(checks) = checks.filter(|c| *c != CheckState::Neutral) {
        spoken.push_str(", ");
        spoken.push_str(checks.spoken());
    }
    spoken
}

/// Why a group is empty, or `None` once its list is in.
fn notice(store: Store) -> impl Fn() -> Option<SharedString> + Copy {
    move || match store.hub.get() {
        Load::Loading => Some("Asking GitHub…".into()),
        Load::Failed(e) => Some(e),
        Load::Ready(hub) => hub.unavailable.map(SharedString::from),
    }
}

fn notice_row(message: impl Fn() -> Option<SharedString> + Copy + 'static) -> impl IntoElement {
    empty_row(move || message().unwrap_or_default()).style_when(move || message().is_none(), Styled::hidden)
}

/// "No matches" while the filter passes none of a group's rows (and there
/// is no notice in their place).
fn no_matches<T: Clone + PartialEq + 'static>(
    shown: Memo<Vec<T>>,
    all: Memo<Vec<T>>,
    notice: impl Fn() -> Option<SharedString> + Copy + 'static,
) -> impl IntoElement {
    empty_row("No matches").style_when(move || !shown.with(Vec::is_empty) || all.with(Vec::is_empty) || notice().is_some(), Styled::hidden)
}

/// `text` while the list came in empty (no notice in its place).
fn none_row<T: Clone + PartialEq + 'static>(
    all: Memo<Vec<T>>,
    notice: impl Fn() -> Option<SharedString> + Copy + 'static,
    text: &'static str,
) -> impl IntoElement {
    empty_row(text).style_when(move || !all.with(Vec::is_empty) || notice().is_some(), Styled::hidden)
}

pub fn pull_requests(store: Store) -> impl IntoElement {
    let pulls = computed(move || match store.hub.get() {
        Load::Ready(hub) => hub.pulls,
        _ => Vec::new(),
    });
    let shown = computed(move || {
        let query = store.sidebar().hub_filter.get().to_lowercase();
        pulls.with(|p| p.iter().filter(|p| p.matches(&query)).cloned().collect::<Vec<_>>())
    });
    let open = signal(true);
    let unavailable = notice(store);
    sticky_section(
        "PULL REQUESTS",
        move || pulls.with(Vec::len),
        open,
        None,
        move || {
            let n = shown.with(Vec::len);
            // Toolbar row + PR rows (44pt each) or notice row.
            size::LIST_ROW + (n.max(1) as f32) * 44.0
        },
        view()
            .child(notice_row(unavailable))
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap(zpx(4.0))
                    .px(zpx(6.0))
                    .h(zpx(size::LIST_ROW))
                    .style_when(move || unavailable().is_some(), Styled::hidden)
                    .child(glyph_button(Some(Icon::Plus), "Create pull request", Variant::Ghost, Size::Sm, move || {
                        store.create_pull_request();
                    }))
                    .child(view().flex_1())
                    .child(icon_button(Icon::Fetch, "Refresh pull requests", move || store.refresh_hub())),
            )
            .child(none_row(pulls, unavailable, "No open pull requests"))
            .child(no_matches(shown, pulls, unavailable))
            .child(each(
                shown,
                |p: &PullRequest| p.number,
                move |item, _| {
                    let p = item.get_untracked();
                    let meta = format!("{}{} · {}", if p.is_draft { "Draft · " } else { "" }, p.head_ref_name, p.author.login);
                    let number = p.number;
                    // The state and the checks follow the item: a refresh
                    // keeps the row and may bring either.
                    let checks = move || store.hubbing().pull_state_of(number);
                    pull_row(
                        move || item.with(|p| mark_of(p.pull_state())),
                        move || checks().map(|c| status_of(c).0),
                        format!("#{number} {}", p.title),
                        meta,
                        move || item.with(|p| pull_spoken(p, checks())).into(),
                        move || store.hubbing().pull.get() == Some(number),
                        move || store.select_pull(Some(number)),
                    )
                    .child(
                        icon_button(Icon::Branch, "Check out", move || store.checkout_pull_request(number))
                            .opacity(0.0)
                            .group_hover(|s| s.opacity(1.0))
                            .focus_visible(|s| s.opacity(1.0)),
                    )
                },
            )),
    )
}

pub fn issues(store: Store) -> impl IntoElement {
    let issues = computed(move || match store.hub.get() {
        Load::Ready(hub) => hub.issues,
        _ => Vec::new(),
    });
    let shown = computed(move || {
        let query = store.sidebar().hub_filter.get().to_lowercase();
        issues.with(|i| i.iter().filter(|i| i.matches(&query)).cloned().collect::<Vec<_>>())
    });
    let open = signal(true);
    sticky_section(
        "ISSUES",
        move || issues.with(Vec::len),
        open,
        None,
        move || (shown.with(Vec::len).max(1) as f32) * 44.0,
        view()
            .child(notice_row(notice(store)))
            .child(none_row(issues, notice(store), "No issues"))
            .child(no_matches(shown, issues, notice(store)))
            .child(each(
                shown,
                |i: &Issue| i.number,
                |i, _| {
                    let i = i.get_untracked();
                    let url = i.url;
                    item_row(
                        Icon::Issue,
                        format!("#{} {}", i.number, i.title),
                        i.author.login,
                        AccessibilityRole::Link,
                        || false,
                        move || {
                            drop(open_url(url.clone()));
                        },
                    )
                },
            )),
    )
}
