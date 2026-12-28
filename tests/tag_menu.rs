//! A tag's menu (docs/design/tag-menu.md), headless: right-click on its
//! chip in the history opens the tag menu, not the commit's (the
//! description still opens the commit's); Copy, Checkout, Solo, New branch
//! from, Push to a bare local remote (its item ticked next time), and
//! Delete with its alert (here; here and on the remote, which a refusing
//! remote leaves in place) and Undo. A second test works the TAGS row: its
//! right-click menu, and by keyboard ⌘⌫ (the alert, as Linux gives views
//! their keys). ⌃↩ cannot be pressed here: on Linux it is the Commit
//! shortcut, which takes it first, and macOS hands keys to the keymap only.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use nsh_engine::{EngineConfig, Environment, Idiom, Os, Points, Root, Size};
use nsh_testing::{DialogAnswer, Headless};

/// One app at a time in this binary: `githago::open_repository` fills a
/// process-wide list the next app takes.
static ONE: Mutex<()> = Mutex::new(());

fn one() -> std::sync::MutexGuard<'static, ()> {
    ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

const WAIT: Duration = Duration::from_secs(8);

/// `Base` (tagged `light`), `Release` (annotated `v1.0`), `Top` on main,
/// pushed to a bare `origin` that has no tags yet. Returns (repository,
/// bare remote).
fn repo(name: &str) -> (PathBuf, PathBuf) {
    let top = std::env::temp_dir().join(format!("githago-tag-menu-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&top);
    std::fs::create_dir_all(&top).unwrap();
    let dir = top.join("work");
    let bare = top.join("origin.git");
    std::fs::create_dir_all(&dir).unwrap();
    git(&top, &["init", "--quiet", "--bare", "-b", "main", "origin.git"]);
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    for (file, subject) in [("a.txt", "Base"), ("b.txt", "Release"), ("c.txt", "Top")] {
        std::fs::write(dir.join(file), file).unwrap();
        git(&dir, &["add", "."]);
        git(&dir, &["commit", "--quiet", "-m", subject]);
        match subject {
            "Base" => drop(git(&dir, &["tag", "light"])),
            "Release" => drop(git(&dir, &["tag", "-a", "-m", "Release 1.0\n\nNotes body", "v1.0"])),
            _ => {}
        }
    }
    git(&dir, &["remote", "add", "origin", &bare.to_string_lossy()]);
    git(&dir, &["push", "--quiet", "origin", "main"]);
    (dir, bare)
}

fn start(dir: &Path, os: Os) -> Result<Headless, String> {
    githago::use_scale(1.0);
    githago::open_repository(dir);
    Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment: Environment { os, idiom: Idiom::Desktop, ..Environment::default() },
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())
}

/// A menu's entries: label, disabled, ticked.
type Entries = Vec<(String, bool, Option<bool>)>;

/// The open menu's entries, once it is open.
fn menu(app: &mut Headless) -> Result<Entries, String> {
    for _ in 0..100 {
        if let Some(menu) = app.menu() {
            return Ok(menu.into_iter().map(|e| (e.label, e.disabled, e.checked)).collect());
        }
        app.wait(Duration::from_millis(50))?;
    }
    Err("no menu opened".into())
}

fn open_menu(app: &mut Headless, at: &str) -> Result<Entries, String> {
    app.right_click(at)?;
    menu(app)
}

fn labels(menu: &[(String, bool, Option<bool>)]) -> Vec<&str> {
    menu.iter().map(|(l, _, _)| l.as_str()).collect()
}

/// An alert shown: title, message, buttons.
type Alert = (String, String, Vec<String>);

/// What the alerts showed, and what they answer next (a button's label).
#[derive(Clone, Default)]
struct Alerts {
    seen: Arc<Mutex<Vec<Alert>>>,
    answer: Arc<Mutex<String>>,
}

impl Alerts {
    fn install(&self, app: &mut Headless) {
        let (seen, answer) = (self.seen.clone(), self.answer.clone());
        app.on_dialog(move |d| {
            seen.lock().unwrap().push((
                d.title.clone().unwrap_or_default(),
                d.message.clone().unwrap_or_default(),
                d.buttons.iter().map(|b| b.text.clone()).collect(),
            ));
            DialogAnswer::Press(answer.lock().unwrap().clone())
        });
    }

    fn answer(&self, button: &str) {
        self.seen.lock().unwrap().clear();
        button.clone_into(&mut self.answer.lock().unwrap());
    }

    fn last(&self) -> Alert {
        self.seen.lock().unwrap().last().cloned().unwrap_or_default()
    }
}

fn has_tag(dir: &Path, name: &str) -> bool {
    !git(dir, &["tag", "--list", name]).trim().is_empty()
}

#[test]
fn a_tag_chip_opens_the_tag_menu_and_its_items_work() -> Result<(), String> {
    let _one = one();
    let (dir, bare) = repo("chip");
    let mut app = start(&dir, Os::MacOs)?;
    app.wait_for_within("text:Release", WAIT)?;
    let alerts = Alerts::default();
    alerts.install(&mut app);

    // The annotated tag's chip: its own menu, not the commit's.
    let chip = r"label:/^Release, / >> text:v1.0";
    let m = open_menu(&mut app, chip)?;
    assert_eq!(
        labels(&m),
        [
            "“Release 1.0”",
            "Checkout v1.0",
            "Solo v1.0",
            "New branch from v1.0…",
            "Compare v1.0 against working directory",
            "Push v1.0 to origin",
            "Delete v1.0…",
            "Copy tag name",
            "Copy tag message",
        ],
        "{m:?}"
    );
    assert!(m[0].1, "the subject is information only");
    assert!(m[1..].iter().all(|(_, disabled, _)| !disabled), "{m:?}");
    app.choose_menu_item("Copy tag name")?;
    assert_eq!(app.screen().clipboard(), Some("v1.0"));
    open_menu(&mut app, chip)?;
    app.choose_menu_item("Copy tag message")?;
    assert_eq!(app.screen().clipboard(), Some("Release 1.0\n\nNotes body"));

    // A lightweight tag: no subject line, no message to copy.
    let light = r"label:/^Base, / >> text:light";
    let m = open_menu(&mut app, light)?;
    assert_eq!(labels(&m).first(), Some(&"Checkout light"), "{m:?}");
    assert!(!labels(&m).contains(&"Copy tag message"), "{m:?}");
    assert!(labels(&m).contains(&"Copy tag name"));
    app.close_menu()?;

    // The description of the same row still opens the commit's menu.
    let m = open_menu(&mut app, "text:Release >> nth=0")?;
    assert!(labels(&m).contains(&"Checkout this commit"), "{m:?}");
    assert!(!labels(&m).contains(&"Copy tag name"), "{m:?}");
    app.close_menu()?;

    // Solo: the tag's history alone, the band naming it; the item again leaves.
    open_menu(&mut app, chip)?;
    app.choose_menu_item("Solo v1.0")?;
    app.wait_for_within("text:Solo: v1.0", WAIT)?;
    app.wait_for_gone("text:Top", WAIT)?;
    app.wait_for_within("text:Base", WAIT)?;
    let m = open_menu(&mut app, chip)?;
    assert_eq!(m.iter().find(|(l, _, _)| l == "Solo v1.0").map(|e| e.2), Some(Some(true)), "ticked while soloed");
    app.choose_menu_item("Solo v1.0")?;
    app.wait_for_gone("text:Solo: v1.0", WAIT)?;
    app.wait_for_within("text:Top", WAIT)?;

    // Push: to the bare remote; the next menu has it ticked and disabled.
    // The first menu started reading what the remote has, in the background.
    open_menu(&mut app, chip)?;
    app.choose_menu_item("Push v1.0 to origin")?;
    app.wait_until("the push", WAIT, |_| git(&bare, &["tag", "--list", "v1.0"]).contains("v1.0"))?;
    assert_eq!(git(&bare, &["rev-parse", "refs/tags/v1.0"]), git(&dir, &["rev-parse", "refs/tags/v1.0"]), "the tag object");
    app.wait(Duration::from_millis(300))?;
    let m = open_menu(&mut app, chip)?;
    let pushed = m.iter().find(|(l, _, _)| l == "Push v1.0 to origin").cloned();
    assert_eq!(pushed.map(|e| (e.1, e.2)), Some((true, Some(true))), "{m:?}");
    app.close_menu()?;

    // Delete here and on origin, a remote that refuses: the tag is deleted
    // here (one undo step) and the error bar says the remote kept it.
    let hook = bare.join("hooks/pre-receive");
    std::fs::write(&hook, "#!/bin/sh\necho 'no deletes today' >&2\nexit 1\n").unwrap();
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    alerts.answer("Delete here and on origin");
    open_menu(&mut app, chip)?;
    app.choose_menu_item("Delete v1.0…")?;
    app.wait_until("the alert", WAIT, |_| alerts.last().0 == "Delete tag v1.0?")?;
    let (_, message, buttons) = alerts.last();
    assert_eq!(buttons, ["Cancel", "Delete here", "Delete here and on origin"], "{buttons:?}");
    assert!(message.contains("origin has it too"), "{message}");
    app.wait_for_within("text:/^Deleted here; couldn't delete on origin/", WAIT)?;
    assert!(!has_tag(&dir, "v1.0"), "the local tag went first");
    assert!(has_tag(&bare, "v1.0"));
    app.wait_for_within("label:Undo delete of tag v1.0", WAIT)?;
    app.press("label:Undo delete of tag v1.0")?;
    app.wait_until("the tag is back", WAIT, |_| has_tag(&dir, "v1.0"))?;

    // Allowed now: remote first, then here.
    std::fs::remove_file(&hook).unwrap();
    open_menu(&mut app, chip)?;
    app.choose_menu_item("Delete v1.0…")?;
    app.wait_until("both deleted", WAIT, |_| !has_tag(&dir, "v1.0") && !has_tag(&bare, "v1.0"))?;
    app.wait_for_gone("label:v1.0, tag", WAIT)?;

    // Checkout: a detached HEAD at the tag's commit; Undo reads as it did.
    let light_commit = git(&dir, &["rev-parse", "light^{commit}"]);
    open_menu(&mut app, light)?;
    app.choose_menu_item("Checkout light")?;
    app.wait_until("the checkout", WAIT, |_| git(&dir, &["rev-parse", "--abbrev-ref", "HEAD"]).trim() == "HEAD")?;
    assert_eq!(git(&dir, &["rev-parse", "HEAD"]), light_commit);
    app.wait_for_within("label:Undo checkout of light", WAIT)?;
    app.press("label:Undo checkout of light")?;
    app.wait_until("the undo", WAIT, |_| git(&dir, &["rev-parse", "--abbrev-ref", "HEAD"]).trim() == "main")?;

    // New branch from the tag: created at its commit, not checked out.
    open_menu(&mut app, light)?;
    app.choose_menu_item("New branch from light…")?;
    app.wait_for_within("Create branch", WAIT)?;
    app.type_text("id:prompt-field-0", "from-tag")?;
    app.press("Create branch")?;
    app.wait_until("the branch", WAIT, |_| git(&dir, &["branch", "--list", "from-tag"]).contains("from-tag"))?;
    assert_eq!(git(&dir, &["rev-parse", "from-tag"]), git(&dir, &["rev-parse", "light^{commit}"]));
    assert_eq!(git(&dir, &["rev-parse", "--abbrev-ref", "HEAD"]).trim(), "main");

    // The row has two refs now, stacked: the top card opens its own ref's
    // menu (the branch's), and so does a chip of the fanned popover (the
    // tag's), never the commit's.
    app.wait_for_within(r"label:/^Base, .*(from-tag, light|light, from-tag)$/", WAIT)?;
    let row = r"label:/^Base, /";
    let m = open_menu(&mut app, &format!("{row} >> text:from-tag"))?;
    assert!(labels(&m).contains(&"Checkout from-tag") && !labels(&m).contains(&"Checkout this commit"), "{m:?}");
    app.close_menu()?;
    app.hover(&format!("{row} >> text:from-tag"))?;
    app.wait_for_within("text:light", WAIT)?;
    let m = open_menu(&mut app, "text:light")?;
    assert!(labels(&m).contains(&"Copy tag name") && labels(&m).contains(&"Delete light…"), "{m:?}");
    app.close_menu()?;
    // The popover's first chip repeats the top card's ref: its own menu
    // opens (the branch's), and the popover is still there beside it.
    app.hover(&format!("{row} >> text:from-tag"))?;
    app.wait_for_within("text:light", WAIT)?;
    let m = open_menu(&mut app, "text:from-tag >> nth=2")?;
    assert!(labels(&m).contains(&"Checkout from-tag") && !labels(&m).contains(&"Checkout this commit"), "{m:?}");
    app.wait_for_within("text:light", WAIT)?;
    app.close_menu()?;

    drop(app);
    let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    Ok(())
}

#[test]
fn the_tags_row_has_the_menu_by_keyboard_and_a_delete_undoes() -> Result<(), String> {
    let _one = one();
    let (dir, base) = repo("row");
    // The simulator gives a view its own keys (⌃↩, ⌘⌫) as Linux does.
    let mut app = start(&dir, Os::Linux)?;
    app.wait_for_within("text:TAGS", WAIT)?;
    app.press("text:TAGS")?;
    app.wait_for_within("label:light, tag", WAIT)?;
    let alerts = Alerts::default();
    alerts.install(&mut app);
    alerts.answer("Cancel");

    // A right-click on the row opens the same menu.
    let m = open_menu(&mut app, "label:v1.0, tag")?;
    assert!(labels(&m).contains(&"Delete v1.0…") && labels(&m).contains(&"Push v1.0 to origin"), "{m:?}");
    app.close_menu()?;

    // Which row has the keyboard: ⌘⌫ asks to delete it, and is cancelled.
    app.press_key("mod+alt+f")?;
    app.type_text("text:Filter branches", "v1")?;
    app.wait(Duration::from_millis(500))?;
    let mut reached = false;
    for _ in 0..12 {
        app.press_key("tab")?;
        alerts.answer("Cancel");
        app.press_key("cmd+backspace")?;
        app.wait(Duration::from_millis(1200))?;
        if alerts.last().0 == "Delete tag v1.0?" {
            reached = true;
            break;
        }
    }
    assert!(reached, "Tab never reached the tag's row");

    // The alert ⌘⌫ opened (cancelled) names what happens, then it deletes.
    assert_eq!(alerts.last().2, ["Cancel", "Delete"], "no remote has it: Cancel, Delete");
    assert!(alerts.last().1.starts_with("It points at "), "{}", alerts.last().1);
    assert!(alerts.last().1.ends_with("Undo brings it back."), "{}", alerts.last().1);
    assert!(has_tag(&dir, "v1.0"));
    let object = git(&dir, &["rev-parse", "refs/tags/v1.0"]);
    alerts.answer("Delete");
    app.press_key("cmd+backspace")?;
    app.wait_until("the delete", WAIT, |_| !has_tag(&dir, "v1.0"))?;
    app.wait_for_gone("label:v1.0, tag", WAIT)?;

    // Undo restores the tag at the same object, its message with it.
    app.wait_for_within("label:Undo delete of tag v1.0", WAIT)?;
    app.press("label:Undo delete of tag v1.0")?;
    app.wait_until("the undo", WAIT, |_| has_tag(&dir, "v1.0"))?;
    assert_eq!(git(&dir, &["rev-parse", "refs/tags/v1.0"]), object);
    assert!(git(&dir, &["tag", "-n9", "--list", "v1.0"]).contains("Release 1.0"));
    app.wait_for_within("label:v1.0, tag", WAIT)?;

    drop(app);
    let _ = std::fs::remove_dir_all(base.parent().unwrap());
    Ok(())
}
