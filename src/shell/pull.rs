//! The right pane while a pull request is selected in the sidebar (B2):
//! its title, number, author and state, base ← head, whether it merges
//! cleanly and its review decision, its checks, its description and its
//! commits, with Open on GitHub and Check out.

use nsh_base::theme;
use nsh_core::prelude::*;

use crate::github::{CommitChecks, PullDetail};
use crate::store::{Load, Store, store};
use crate::ui::controls::{self, Size, Status, Variant, button, commit_line, fact_line, icon_button, status_glyph, status_tone};
use crate::ui::icons::Icon;
use crate::ui::theme::zpx;
use crate::ui::theme::{self as t, motion, typography::Type};

use super::details::{checks_list, loading, pane_header};
use super::github::status_of;

fn muted() -> AdaptiveColor {
    theme().muted_foreground
}

/// The facts under the title: base ← head, mergeable, review, checks.
fn facts(pr: &PullDetail) -> View {
    let mut lines = vec![fact_line(Icon::PullRequest, muted, format!("{} ← {}", pr.base, pr.head))];
    if let Some(words) = pr.mergeable_words() {
        let clean = pr.mergeable == "MERGEABLE";
        let (glyph, tone): (Icon, fn() -> AdaptiveColor) =
            if clean { (Icon::Check, t::check_passed) } else { (Icon::Conflict, t::check_failed) };
        lines.push(fact_line(glyph, tone, words));
    }
    if let Some(words) = pr.review_words() {
        let status = match pr.review_decision.as_str() {
            "APPROVED" => Status::Passed,
            "CHANGES_REQUESTED" => Status::Failed,
            _ => Status::Running,
        };
        lines.push(fact_line(status_glyph(status), status_tone(status), words));
    }
    if let Some((state, words)) = pr.checks_summary() {
        let (status, _) = status_of(state);
        lines.push(fact_line(status_glyph(status), status_tone(status), words));
    }
    view().mt(zpx(12.0)).gap(zpx(4.0)).children(lines)
}

fn section_header(title: &'static str, count: Option<usize>) -> View {
    let label = match count {
        Some(n) => format!("{} ({n})", title[..1].to_owned() + &title[1..].to_lowercase()),
        None => title[..1].to_owned() + &title[1..].to_lowercase(),
    };
    pane_header(false)
        .label(label)
        .gap(zpx(6.0))
        .child(Type::Eyebrow.apply(text(title)))
        .child(Type::Meta.apply(text(count.map(|n| n.to_string()).unwrap_or_default())).tabular_nums())
}

fn body(store: Store, pr: PullDetail) -> impl IntoElement {
    let number = pr.number;
    let url = pr.url.clone();
    let checks = PullDetail::checks_summary(&pr).map(|(state, _)| CommitChecks { state, checks: pr.checks.clone() });
    let description = if pr.body.trim().is_empty() { "No description.".to_owned() } else { pr.body.trim().to_owned() };
    let empty_body = pr.body.trim().is_empty();
    let arrive = motion().entering(motion::rise());
    scroll().flex_1().bind_motion(&arrive).child(
        view()
            .child(
                view()
                    .p(zpx(16.0))
                    .child(Type::Title.apply(text(pr.title.clone())).selectable(true))
                    .child(Type::Meta.apply(text(format!("#{number} · {} · {}", pr.state_word(), pr.author))).mt(zpx(4.0)))
                    .child(facts(&pr))
                    .child(
                        view()
                            .mt(zpx(16.0))
                            .flex_row()
                            .items_center()
                            .gap(zpx(8.0))
                            .child(
                                button("Check out", Variant::Primary, Size::Sm, move || store.checkout_pull_request(number))
                                    .accessibility_label(format!("Check out pull request #{number}"))
                                    .disabled(move || store.busy.get()),
                            )
                            .child(button("Open on GitHub", Variant::Default, Size::Sm, move || {
                                drop(open_url(url.clone()));
                            })),
                    ),
            )
            .child(section_header("DESCRIPTION", None))
            .child(if empty_body {
                Type::Body.apply(text(description)).px(zpx(16.0)).pb(zpx(16.0)).text_color(muted).into_element()
            } else {
                // GitHub's Markdown, as GitHub shows a description: its
                // line breaks kept (docs/design/markdown-rendering.md).
                view()
                    .px(zpx(16.0))
                    .pb(zpx(16.0))
                    .test_id("pull-description")
                    .child(crate::ui::markdown::markdown(description.into(), crate::ui::markdown::Doc::pull()))
                    .into_element()
            })
            .children(checks.map(|c| checks_list(&c)))
            .child(section_header("COMMITS", Some(pr.commits.len())))
            .child(view().pb(zpx(8.0)).children(pr.commits.into_iter().map({
                let pr_url = pr.url.clone();
                move |c| {
                    let author = c.author();
                    let summary: SharedString = c.message_headline.clone().into();
                    let sha: SharedString = c.short_id().to_owned().into();
                    let label = format!("{}, {author}, commit {}", c.message_headline, c.short_id());
                    let initials: SharedString = controls::initials(&author).into();
                    let hue = controls::hue_of(&author);
                    let meta: SharedString = author.into();
                    // The commit in the history, when it is there; else (not
                    // fetched, or past the pages read) its page on GitHub.
                    let away = away_from(store, c.oid.clone());
                    let page = format!("{pr_url}/commits/{}", c.oid);
                    let oid = c.oid.clone();
                    controls::away_line(
                        commit_line(
                            || false,
                            move || summary.clone(),
                            move || sha.clone(),
                            move || meta.clone(),
                            move || initials.clone(),
                            move || hue,
                            move || SharedString::from(if away() { format!("{label}, opens on GitHub") } else { label.clone() }),
                            || false,
                            || false,
                            move || {
                                if away() {
                                    drop(open_url(page.clone()));
                                } else {
                                    store.select_and_reveal(&oid);
                                }
                            },
                        ),
                        away,
                        "Not in the history read: opens on GitHub",
                    )
                }
            }))),
    )
}

/// Whether commit `oid` is missing from the history listed (tracked).
fn away_from(store: Store, oid: String) -> impl Fn() -> bool + Copy + 'static {
    let away = computed(move || !store.with_listed(|c| c.iter().any(|c| c.id == oid)));
    move || away.get()
}

pub fn pull_pane() -> impl IntoElement {
    let store = store();
    let h = store.hubbing();
    let number = move || h.pull.get().unwrap_or_default();
    let arrive = motion().entering(motion::fade());
    let failed = move || match h.pull_detail.get() {
        Load::Failed(e) => Some(e),
        _ => None,
    };
    view()
        .flex_1()
        .bind_motion(&arrive)
        .bg(move || theme().background)
        .border_l_1()
        .border_color(move || theme().border)
        .test_id("pull-pane")
        .child(
            pane_header(false)
                .child(icon_button(Icon::Close, "Close pull request", move || store.select_pull(None)))
                .child(Type::Heading.apply(text("Pull request")).ml(zpx(4.0)))
                .child(view().flex_1())
                .child(Type::Mono.apply(text(move || SharedString::from(format!("#{}", number())))).selectable(true)),
        )
        .child(when(move || matches!(h.pull_detail.get(), Load::Loading), loading))
        .child(when(
            move || failed().is_some(),
            move || {
                view()
                    .p(zpx(16.0))
                    .gap(zpx(8.0))
                    .items_start()
                    .child(Type::Meta.apply(text(move || failed().unwrap_or_default())).text_color(move || theme().destructive))
                    .child(button("Try again", Variant::Ghost, Size::Sm, move || store.load_pull(number())))
            },
        ))
        // The body is made again for each pull request read.
        .child(dynamic(move || match h.pull_detail.get() {
            Load::Ready(pr) => untracked(|| body(store, pr)).into_element(),
            _ => view().into_element(),
        }))
}
