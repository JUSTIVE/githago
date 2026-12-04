//! The sidebar's GitHub groups: open pull requests and issues, through
//! `gh`. A pull request's row opens the PR pane (B2); an issue's opens its
//! page in the browser.

use nsh_core::prelude::*;

use crate::github::{CheckState, Issue, PullRequest};
use crate::store::{Load, Store};
use crate::ui::controls::{Size, Status, Variant, empty_row, glyph_button, icon_button, item_row, sticky_section};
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

pub fn pull_requests(store: Store) -> impl IntoElement {
    let pulls = computed(move || match store.hub.get() {
        Load::Ready(hub) => hub.pulls,
        _ => Vec::new(),
    });
    let open = signal(true);
    let unavailable = notice(store);
    sticky_section(
        "PULL REQUESTS",
        move || pulls.with(Vec::len),
        open,
        None,
        move || {
            let n = pulls.with(Vec::len);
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
            .child(each(
                pulls,
                |p: &PullRequest| p.number,
                move |p, _| {
                    let p = p.get_untracked();
                    let meta = format!("{}{} · {}", if p.is_draft { "Draft · " } else { "" }, p.head_ref_name, p.author.login);
                    let number = p.number;
                    item_row(
                        Icon::PullRequest,
                        format!("#{number} {}", p.title),
                        meta,
                        AccessibilityRole::Button,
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
    let open = signal(false);
    sticky_section(
        "ISSUES",
        move || issues.with(Vec::len),
        open,
        None,
        move || (issues.with(Vec::len).max(1) as f32) * 44.0,
        view().child(notice_row(notice(store))).child(each(
            issues,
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
