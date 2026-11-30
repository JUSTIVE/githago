//! The sidebar's GitHub groups: open pull requests and issues, through
//! `gh`. A row opens its page in the browser.

use nsh_base::theme;
use nsh_core::prelude::*;

use crate::github::{Issue, PullRequest};
use crate::store::{Load, Store};
use crate::ui::controls::{Size, Variant, empty_row, focus_ring, glyph_button, icon_button, section};
use crate::ui::icons::{Icon, icon};
use crate::ui::theme::{motion, radius, size, typography::Type};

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

/// A row with a number, a title and a line under it; a press opens `url`.
fn item_row(glyph: Icon, number: u64, title: String, meta: String, url: String) -> nsh_base::ButtonElement {
    nsh_base::button()
        .group()
        .flex_row()
        .items_center()
        .gap_2()
        .h(px(44.0))
        .mx(px(6.0))
        .px(px(6.0))
        .rounded(radius::md())
        .role(AccessibilityRole::Link)
        .accessibility_label(format!("#{number} {title}"))
        .on_press(move || {
            let _ = open_url(url.clone());
        })
        .transition_colors()
        .duration(motion::INSTANT)
        .hover(|s| s.bg(move || theme().secondary))
        .focus_visible(focus_ring)
        .child(icon(glyph, size::GLYPH_SM).text_color(move || theme().muted_foreground))
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap(px(2.0))
                .child(Type::Body.apply(text(format!("#{number} {title}"))).truncate())
                .child(Type::Meta.apply(text(meta)).truncate()),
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
                    .px(px(6.0))
                    .h(px(size::LIST_ROW))
                    .style_when(move || unavailable().is_some(), Styled::hidden)
                    .child(glyph_button(Some(Icon::Plus), "Create pull request", Variant::Ghost, Size::Sm, move || store.create_pull_request()))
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
