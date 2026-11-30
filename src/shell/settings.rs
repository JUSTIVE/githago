//! The Settings page (docs/design/settings.md): one centred column of four
//! sections over the content area, right of the rail. Every change applies
//! at once and is saved; Escape, ⌘W, Close settings or a tab press leave.

use std::collections::HashMap;
use std::time::Duration;

use nsh_base::theme;
use nsh_core::prelude::*;

use crate::github::SignIn;
use crate::git::PullStrategy;
use crate::prefs::{Prefs, prefs};
use crate::settings::{AUTO_FETCH_MINUTES, Appearance};
use crate::store::Load;
use crate::ui::controls::{
    Size, Tone, Variant, after_delay, avatar, button, choice, command_line, glide, radio, repository_row, setting, settings_section,
    swatch, switch, tool_button, with_hint,
};
use crate::ui::icons::{Icon, icon};
use crate::ui::theme::{self as t, motion, typography::Type};
use crate::workspace::{Repo, Workspace, workspace};

/// The page. It takes the keyboard each time it is opened (⌘, again
/// included) at the Appearance choice.
pub fn settings_page() -> impl IntoElement {
    let prefs = prefs();
    let ws = workspace();
    // Settings owns Escape while shown: the newest binding wins, and the
    // repository's handlers also stand down (`Prefs::shown`).
    on_key("escape", move |_| prefs.close());
    let arrive = motion().entering(motion::fade());
    let band = view()
        .h(px(t::TOOLBAR_H))
        .flex_shrink_0()
        .flex_row()
        .items_center()
        .justify_end()
        .px_3()
        .window_drag(true)
        .child(with_hint(tool_button(Icon::Close, "Close settings", move || prefs.close()), "Close settings (Esc)"));
    let wave = |i: usize, section: View| {
        let m = motion();
        if !reduce_motion() {
            m.play(motion::rise_after(motion::STAGGER * i as f32));
        }
        section.bind_motion(&m)
    };
    let column = view()
        .w_full()
        .max_w(px(560.0 + 64.0))
        .px_8()
        .pt_2()
        .pb_12()
        .child(Type::Hero.apply(text("Settings")).role(AccessibilityRole::Header))
        .child(note(prefs))
        .child(
            view()
                .mt_8()
                .gap_10()
                .child(wave(0, appearance(prefs)))
                .child(wave(1, repositories(prefs, ws)))
                .child(wave(2, git(prefs, ws)))
                .child(wave(3, github(prefs))),
        );
    view()
        .absolute()
        .top(px(0.0))
        .bottom(px(0.0))
        .left(px(0.0))
        .right(px(0.0))
        .bg(move || theme().background)
        .role(AccessibilityRole::Group)
        .label("Settings")
        .bind_motion(&arrive)
        .child(band)
        .child(scroll().flex_1().child(view().w_full().items_center().child(column)))
}

/// A broken file or a failed save, under the title.
fn note(prefs: Prefs) -> impl IntoElement {
    let message = move || prefs.note.with(|n| n.as_ref().map(crate::settings::Note::message));
    when(
        move || message().is_some(),
        move || {
            let arrive = motion().entering(motion::rise());
            Type::Meta.apply(text(move || SharedString::from(message().unwrap_or_default()))).mt_2().bind_motion(&arrive)
        },
    )
}

fn appearance(prefs: Prefs) -> View {
    let selected = move || {
        let chosen = prefs.get(|s| s.appearance);
        Appearance::ALL.iter().position(|a| *a == chosen).unwrap_or(0)
    };
    let looks = choice(
        "Appearance",
        Appearance::ALL
            .into_iter()
            .map(|a| {
                let glyph = match a {
                    Appearance::Light => Icon::Sun,
                    Appearance::Dark => Icon::Moon,
                    Appearance::System => Icon::Laptop,
                };
                (Some(glyph), a.name(), a.name())
            })
            .collect(),
        selected,
        move |i| prefs.update(|s| s.appearance = Appearance::ALL[i]),
        Some(prefs.opens),
    );
    let accent = move || prefs.get(|s| s.accent);
    let swatches = nsh_base::radio_group()
        .accessibility_label("Accent")
        .flex_row()
        .items_center()
        .gap_3()
        .self_start()
        .children(
            t::Accent::ALL
                .into_iter()
                .map(|a| swatch(a, move || accent() == a, move || prefs.update(|s| s.accent = a)).into_element())
                .collect::<Vec<_>>(),
        );
    let name = Type::Meta.apply(text(move || accent().name()));
    settings_section("Appearance", [view().child(looks), setting("Accent", None, view().gap_2().child(swatches).child(name))])
}

fn repositories(prefs: Prefs, ws: Workspace) -> View {
    let empty = move || ws.repos.with(Vec::is_empty);
    // Each row's Remove, by repository id, and Open repository…: removing
    // a repository moves the keyboard to the next row's Remove, else the
    // previous row's, else Open repository….
    let removes: Stored<HashMap<u64, ElementRef>> = stored(HashMap::new());
    let open_ref = element_ref();
    let owner = Owner::current();
    let list = view()
        .child(each(ws.repos, |r: &Repo| r.id, move |r, _| {
            let repo = r.get_untracked();
            repo_row(ws, repo.id, repo.store, removes, open_ref, owner)
        }))
        .child(when(empty, || Type::Meta.apply(text("No repositories open."))));
    let open = button("Open repository…", Variant::Default, Size::Md, move || ws.pick()).element_ref(&open_ref).self_start();
    let reopen = switch(
        "Reopen repositories at launch",
        Some("Opens the tabs you had when githago last quit."),
        move || prefs.get(|s| s.reopen_at_launch),
        move |on| prefs.update(|s| s.reopen_at_launch = on),
    );
    settings_section(
        "Repositories",
        [
            setting(
                "Open repositories",
                Some("Removing one closes its tab. The folder stays where it is."),
                view().gap_2().child(list).child(open),
            ),
            view().child(reopen),
        ],
    )
}

fn repo_row(
    ws: Workspace,
    id: u64,
    store: crate::store::Store,
    removes: Stored<HashMap<u64, ElementRef>>,
    open: ElementRef,
    owner: Owner,
) -> impl IntoElement {
    let dir = store.dir.with(|d| d.clone());
    let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let arrive = motion().entering(motion::rise());
    let reveal = {
        let dir = dir.clone();
        button("Reveal in Finder", Variant::Ghost, Size::Sm, move || drop(reveal_path(dir.clone())))
            .accessibility_label(format!("Reveal {name} in Finder"))
    };
    let me = element_ref();
    removes.with(|r| r.insert(id, me));
    let remove = button("Remove", Variant::Ghost, Size::Sm, move || {
        let ids = ws.repos.with_untracked(|r| r.iter().map(|r| r.id).collect::<Vec<_>>());
        let at = ids.iter().position(|i| *i == id);
        let next = at.and_then(|at| ids.get(at + 1).or_else(|| at.checked_sub(1).and_then(|i| ids.get(i))).copied());
        let target = next.and_then(|n| removes.with(|r| r.get(&n).copied())).unwrap_or(open);
        removes.with(|r| r.remove(&id));
        // The row goes and the rows below glide up; its tab leaves with it.
        glide(motion::BASE);
        ws.close(id);
        // Once the list has dropped the row, the keyboard keeps its place.
        // The timer is the list's: this row's owner goes with the row.
        owner.run(|| set_timeout(Duration::ZERO, move || target.focus()));
    })
    .element_ref(&me)
    .accessibility_label(format!("Remove {name}"));
    repository_row(&name, &dir, vec![reveal, remove]).bind_motion(&arrive)
}

fn git(prefs: Prefs, ws: Workspace) -> View {
    let pull = move || prefs.get(|s| s.pull);
    let radios = nsh_base::radio_group().accessibility_label("Pull").gap_3().self_start().children(
        PullStrategy::ALL
            .into_iter()
            .map(|p| radio(p.name(), p.description(), move || pull() == p, move || prefs.update(|s| s.pull = p)).into_element())
            .collect::<Vec<_>>(),
    );
    let every = move || prefs.get(|s| s.auto_fetch_minutes);
    let fetch = choice(
        "Fetch automatically",
        vec![(None, "Off", "Off"), (None, "5 min", "5 minutes"), (None, "15 min", "15 minutes"), (None, "30 min", "30 minutes")],
        move || AUTO_FETCH_MINUTES.iter().position(|m| *m == every()).unwrap_or(0),
        move |i| prefs.update(|s| s.auto_fetch_minutes = AUTO_FETCH_MINUTES[i]),
        None,
    );
    let status = when(move || every().is_some(), move || fetch_status(ws));
    settings_section(
        "Git",
        [
            setting("Pull", None, radios),
            setting(
                "Fetch automatically",
                Some("Fetches the shown repository in the background. Skipped while another git command runs."),
                view().gap_2().child(fetch).child(status),
            ),
            setting("Git", None, git_value(prefs)),
        ],
    )
}

/// The shown repository's background fetch: when it last fetched, or why
/// it could not. Updated once a minute, with no motion.
fn fetch_status(ws: Workspace) -> impl IntoElement {
    let tick = signal(0_u64);
    set_interval(Duration::from_secs(60), move || tick.update(|n| *n += 1));
    let arrive = motion().entering(motion::rise());
    let line = move || -> (SharedString, bool) {
        tick.get();
        let Some(repo) = ws.current() else { return ("No repository shown".into(), false) };
        let store = repo.store;
        let name = store.snapshot.with(|s| s.name.clone());
        if let Some(why) = store.remote().fetch_note.get() {
            return (format!("{name} · Couldn't fetch: {why}").into(), true);
        }
        match store.remote().last_fetch.get() {
            None => (format!("{name} · Not fetched yet").into(), false),
            Some(at) => {
                let minutes = nsh_core::time::now().saturating_duration_since(at).as_secs() / 60;
                let ago = match minutes {
                    0 => "just now".to_owned(),
                    1 => "1 minute ago".to_owned(),
                    n => format!("{n} minutes ago"),
                };
                (format!("{name} · Last fetched {ago}").into(), false)
            }
        }
    };
    view()
        .flex_row()
        .items_center()
        .gap_1()
        .bind_motion(&arrive)
        .child(icon(Icon::Alert, 12.0).text_color(move || theme().destructive).style_when(move || !line().1, Styled::hidden))
        .child(Type::Meta.apply(text(move || line().0)).flex_1().min_w(px(0.0)).number_of_lines(1))
}

fn git_value(prefs: Prefs) -> impl IntoElement {
    dynamic(move || match prefs.git.get() {
        Load::Loading => after_delay(Type::Meta.apply(text("Checking…"))).into_element(),
        Load::Ready(Some(git)) => {
            let path = git.path.clone().unwrap_or_default();
            let arrive = motion().entering(motion::fade());
            view()
                .gap(px(2.0))
                .label(format!("{}, {path}", sentence(&git.version)))
                .bind_motion(&arrive)
                .child(Type::Body.apply(text(git.version.clone())))
                .child(Type::Mono.apply(text(path)).selectable(true))
                .into_element()
        }
        Load::Ready(None) | Load::Failed(_) => view()
            .gap_2()
            .child(
                view()
                    .gap_1()
                    .child(Type::Body.apply(text("Git wasn't found")))
                    .child(Type::Meta.apply(text("githago runs the git on your PATH. Install Xcode's command line tools:"))),
            )
            .child(command_line("xcode-select --install"))
            .into_element(),
    })
}

/// "git version 2.47.1" as a screen reader starts a sentence.
fn sentence(line: &str) -> String {
    let mut chars = line.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

fn github(prefs: Prefs) -> View {
    let again = move || {
        button("Check again", Variant::Ghost, Size::Sm, move || prefs.check_sign_in()).disabled(move || prefs.checking.get())
    };
    let ask = move |command: &'static str| view().flex_row().items_center().gap_2().child(command_line(command)).child(again());
    let body = dynamic(move || {
        let arrive = motion().entering(motion::fade());
        let content = match prefs.sign_in.get() {
            Load::Loading => return after_delay(Type::Meta.apply(text("Checking…"))).into_element(),
            Load::Ready(SignIn::Accounts(accounts)) if accounts.iter().any(|a| a.valid) => view()
                .gap_2()
                .children(accounts.into_iter().filter(|a| a.valid).map(|a| {
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .min_h(px(28.0))
                        .label(format!("Signed in to {} as {}", a.host, a.login))
                        .child(avatar(&a.login, &a.login, 20.0, Tone::Tint))
                        .child(Type::Body.apply(text(a.login.clone())).font_weight(FontWeight::MEDIUM).truncate().min_w(px(0.0)))
                        .child(Type::Meta.apply(text(a.host.clone())))
                }))
                .child(Type::Meta.apply(text("githago uses the GitHub CLI's sign-in. It never sees a token."))),
            Load::Ready(SignIn::Accounts(accounts)) => {
                let login = accounts.first().map(|a| a.login.clone()).unwrap_or_default();
                view().gap_2().child(Type::Body.apply(text(format!("Sign-in for {login} has expired")))).child(ask("gh auth login"))
            }
            Load::Ready(SignIn::Missing) => view()
                .gap_2()
                .child(
                    view()
                        .gap_1()
                        .child(Type::Body.apply(text("GitHub CLI not installed")))
                        .child(Type::Meta.apply(text("Install it, then sign in."))),
                )
                .child(ask("brew install gh")),
            Load::Ready(SignIn::SignedOut) | Load::Failed(_) => view()
                .gap_2()
                .label("Not signed in to GitHub")
                .child(
                    view().gap_1().child(Type::Body.apply(text("Not signed in"))).child(Type::Meta.apply(text(
                        "Pull requests and issues come from the GitHub CLI. Run this in Terminal, then check again.",
                    ))),
                )
                .child(ask("gh auth login")),
        };
        content.bind_motion(&arrive).into_element()
    });
    // Asking again: the last answer stays, dimmed, until the new one.
    settings_section(
        "GitHub",
        [setting(
            "Account",
            None,
            view().transition_opacity().duration(motion::FAST).opacity(move || if prefs.checking.get() { 0.55_f32 } else { 1.0 }).child(body),
        )],
    )
}
