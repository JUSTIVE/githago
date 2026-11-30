//! The sidebar's GitHub groups: open pull requests and issues, through
//! `gh`. A row opens its page in the browser.

use nsh_base::theme;
use nsh_core::prelude::*;

use crate::github::{Issue, PullRequest};
use crate::store::{Load, Store};
use crate::ui::controls::{icon_button, section};
use crate::ui::icons::{Icon, icon};

/// Why a group is empty, or `None` once its list is in.
fn notice(store: Store) -> impl Fn() -> Option<SharedString> + Copy {
    move || match store.hub.get() {
        Load::Loading => Some("Asking GitHub…".into()),
        Load::Failed(e) => Some(e),
        Load::Ready(hub) => hub.unavailable.map(SharedString::from),
    }
}

fn notice_row(message: impl Fn() -> Option<SharedString> + Copy + 'static) -> impl IntoElement {
    text(move || message().unwrap_or_default())
        .pl(px(30.0))
        .pr_2()
        .py_1()
        .text_xs()
        .text_color(move || theme().muted_foreground)
        .style_when(move || message().is_none(), |s| s.hidden())
}

/// A row with a number, a title and a line under it; a press opens `url`.
fn item_row(glyph: Icon, number: u64, title: String, meta: String, url: String) -> View {
    view()
        .group()
        .flex_row()
        .items_center()
        .gap_1p5()
        .py_1()
        .pl(px(30.0))
        .pr_2()
        .role(AccessibilityRole::Link)
        .label(format!("#{number} {title}"))
        .on_press(move || {
            let _ = open_url(url.clone());
        })
        .hover(|s| s.bg(move || theme().secondary))
        .child(icon(glyph, 13.0).text_color(move || theme().muted_foreground))
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .child(text(format!("#{number} {title}")).text_sm().truncate())
                .child(text(meta).text_xs().truncate().text_color(move || theme().muted_foreground)),
        )
}

pub fn pull_requests(store: Store) -> impl IntoElement {
    let pulls = computed(move || match store.hub.get() {
        Load::Ready(hub) => hub.pulls,
        _ => Vec::new(),
    });
    let open = signal(true);
    let unavailable = notice(store);
    section(
        Icon::PullRequest,
        "PULL REQUESTS",
        move || pulls.with(Vec::len),
        open,
        view()
            .child(notice_row(unavailable))
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .pl(px(28.0))
                    .pr_2()
                    .h(px(26.0))
                    .style_when(move || unavailable().is_some(), |s| s.hidden())
                    .child(
                        text("Create pull request")
                            .flex_1()
                            .text_sm()
                            .text_color(move || theme().primary)
                            .role(AccessibilityRole::Button)
                            .on_press(move || store.create_pull_request()),
                    )
                    .child(icon_button(Icon::Fetch, "Refresh pull requests", move || store.refresh_hub())),
            )
            .child(each(
                pulls,
                |p: &PullRequest| p.number,
                move |p, _| {
                    let p = p.get_untracked();
                    let meta = format!("{}{} · {}", if p.is_draft { "Draft · " } else { "" }, p.head_ref_name, p.author.login);
                    let number = p.number;
                    item_row(Icon::PullRequest, p.number, p.title, meta, p.url).child(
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
    section(
        Icon::Issue,
        "ISSUES",
        move || issues.with(Vec::len),
        open,
        view().child(notice_row(notice(store))).child(each(
            issues,
            |i: &Issue| i.number,
            |i, _| {
                let i = i.get_untracked();
                item_row(Icon::Issue, i.number, i.title, i.author.login, i.url)
            },
        )),
    )
}
