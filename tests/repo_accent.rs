//! Each repository's accent, headless (docs/design/repo-accent-and-sidebar-width.md):
//! Settings ▸ Repositories picks one of ten hues or Auto (the name's), saved
//! as `repo_accents`; a rail mark wears its own repository's colour; the
//! app's accent and the sidebar's wash are the shown repository's, and a
//! tab switch changes them.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use nsh_engine::{EngineConfig, Environment, Idiom, Os, Points, Root, Size};
use nsh_testing::Headless;

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

/// One test at a time: the settings file and the repositories are the
/// process's.
static ONE: Mutex<()> = Mutex::new(());

const WAIT: Duration = Duration::from_secs(8);

// Light appearance: the sidebar's wash and the base of each hue.
const VIOLET: (u32, u32) = (0xf8f7_ffff, 0x7650_e0ff);
const SKY: (u32, u32) = (0xf1f9_ffff, 0x027c_afff);
const TEAL: (u32, u32) = (0xecfc_f9ff, 0x0b7f_76ff);
const PLUM: (u32, u32) = (0xfdf5_ffff, 0x9e49_b1ff);

struct Run {
    app: Headless,
    file: PathBuf,
    base: PathBuf,
}

impl Drop for Run {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.base);
    }
}

/// alpha (Auto: violet) and beta (Auto: sky), alpha shown. `settings`: the
/// file's start.
fn start(name: &str, settings: &str) -> Result<Run, String> {
    let base = std::env::temp_dir().join(format!("githago-repo-accent-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let file = base.join("support/settings.json");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, settings).unwrap();
    githago::use_scale(1.0);
    githago::use_settings_file(&file);
    for repo in ["alpha", "beta"] {
        let dir = base.join(repo);
        std::fs::create_dir_all(&dir).unwrap();
        git(&dir, &["init", "--quiet", "-b", "main"]);
        git(&dir, &["config", "user.name", "Test"]);
        git(&dir, &["config", "user.email", "test@example.com"]);
        std::fs::write(dir.join("f.txt"), "f").unwrap();
        git(&dir, &["add", "."]);
        git(&dir, &["commit", "--quiet", "-m", &format!("First of {repo}")]);
        githago::open_repository(&dir);
    }
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, reduce_motion: true, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        clock: nsh_core::time::Clock::manual(SystemTime::now()),
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("First of alpha", WAIT)?;
    app.run_for(Duration::from_millis(500))?;
    Ok(Run { app, file, base })
}

impl Run {
    fn background(&self, id: &str) -> Option<u32> {
        self.app.screen().view_style(&format!("id:{id} >> nth=0")).ok().flatten().and_then(|s| s.background_color)
    }

    /// The sidebar's wash now (its underlay shows the same token).
    fn wash(&self) -> Option<u32> {
        self.background("sidebar-underlay")
    }

    fn mark(&self, name: &str) -> Option<u32> {
        self.background(&format!("monogram-{name}"))
    }

    /// The accent as the edge's pill shows it, hovered.
    fn accent(&mut self) -> Result<Option<u32>, String> {
        self.app.hover("id:sidebar-edge")?;
        self.app.run_for(Duration::from_millis(300))?;
        let primary = self.background("sidebar-edge-pill");
        self.app.hover("id:sidebar-underlay")?;
        Ok(primary)
    }

    fn settle(&mut self) -> Result<(), String> {
        self.app.run_for(Duration::from_millis(400))
    }

    fn saved(&self) -> serde_json::Value {
        let text = std::fs::read_to_string(&self.file).unwrap_or_default();
        serde_json::from_str::<serde_json::Value>(&text).unwrap_or(serde_json::Value::Null)
    }

    /// The saved pick of the repository called `name`.
    fn pick(&self, name: &str) -> Option<String> {
        let saved = self.saved();
        let picks = saved["repo_accents"].as_object()?;
        picks.iter().find(|(k, _)| k.ends_with(&format!("/{name}"))).and_then(|(_, v)| v.as_str().map(str::to_owned))
    }

    fn wait_pick(&mut self, name: &str, want: Option<&str>) -> Result<(), String> {
        for _ in 0..80 {
            self.app.run_for(Duration::from_millis(50))?;
            std::thread::sleep(Duration::from_millis(25));
            if self.pick(name).as_deref() == want {
                return Ok(());
            }
        }
        Err(format!("{name}'s pick is {:?}, wanted {want:?} ({})", self.pick(name), self.saved()))
    }

    fn open_repositories(&mut self) -> Result<(), String> {
        self.app.press_key("mod+,")?;
        self.app.wait_for_within("label:Close settings", WAIT)?;
        self.app.press("role:tab[Repositories]")?;
        self.app.wait_for_within("role:radiogroup[Accent of beta]", WAIT)?;
        self.settle()
    }

    fn close_settings(&mut self) -> Result<(), String> {
        self.app.press_key("escape")?;
        self.app.wait_for_gone("label:Close settings", WAIT)?;
        self.settle()
    }
}

/// A4, A5: each mark is its own repository's colour whichever tab is shown;
/// the sidebar and the accent are the shown one's, and switching changes
/// them.
#[test]
fn marks_wear_their_own_colour_and_the_app_follows_the_shown_tab() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut run = start("switch", r#"{"appearance":"light"}"#)?;
    assert_eq!(run.mark("alpha"), Some(VIOLET.1), "alpha's name gives violet");
    assert_eq!(run.mark("beta"), Some(SKY.1), "beta's name gives sky");
    assert_eq!(run.wash(), Some(VIOLET.0));
    // The title bar is the window's frame with the rail: the rail's fill,
    // under the pane (before it fades in) and on the toolbar itself.
    let rail = run.background("rail");
    let alpha_rail = rail;
    assert!(rail.is_some() && rail != run.wash(), "the rail is deeper than the wash: {rail:?}");
    assert_eq!(run.background("title-underlay"), rail, "the title bar's band is the rail's fill before the pane fades in");
    assert_eq!(run.background("toolbar"), rail, "and so is the toolbar");
    assert_eq!(run.accent()?, Some(VIOLET.1));

    run.app.press("role:tab[beta]")?;
    run.app.wait_for_within("First of beta", WAIT)?;
    run.settle()?;
    assert_eq!(run.wash(), Some(SKY.0), "the sidebar is beta's");
    let rail = run.background("rail");
    assert!(rail.is_some() && rail != run.wash() && rail != alpha_rail, "the rail is beta's, deeper than the wash: {rail:?}");
    assert_eq!(run.background("title-underlay"), rail, "so is the title bar's band, in the rail's fill");
    assert_eq!(run.background("toolbar"), rail, "and the toolbar");
    assert_eq!(run.accent()?, Some(SKY.1), "so is the accent");
    assert_eq!(run.mark("alpha"), Some(VIOLET.1), "the marks do not change with the tab shown");
    assert_eq!(run.mark("beta"), Some(SKY.1));
    Ok(())
}

/// A7: Teal for the shown repository recolours its marks, the accent and the
/// sidebar and is saved; Auto removes the pick; a colour for another
/// repository changes only its marks.
#[test]
fn a_pick_recolours_and_is_saved_and_auto_removes_it() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut run = start("pick", r#"{"appearance":"light"}"#)?;
    run.app.press("role:tab[beta]")?;
    run.app.wait_for_within("First of beta", WAIT)?;
    run.settle()?;
    run.open_repositories()?;
    // Auto is chosen for each, and says what it gives.
    assert!(matches!(run.app.screen().accessibility_state("role:radio[Auto, Violet]")?.checked, Some(nsh_core::Checked::True)));
    assert!(matches!(run.app.screen().accessibility_state("role:radio[Auto, Sky]")?.checked, Some(nsh_core::Checked::True)));

    run.app.press("role:radiogroup[Accent of beta] >> role:radio[Teal]")?;
    run.wait_pick("beta", Some("teal"))?;
    run.settle()?;
    assert_eq!(run.mark("beta"), Some(TEAL.1), "beta's marks");
    run.close_settings()?;
    assert_eq!(run.wash(), Some(TEAL.0), "the sidebar");
    assert_eq!(run.accent()?, Some(TEAL.1), "the accent");
    assert_eq!(run.mark("alpha"), Some(VIOLET.1));

    // Another repository: only its marks change.
    run.open_repositories()?;
    run.app.press("role:radiogroup[Accent of alpha] >> role:radio[Plum]")?;
    run.wait_pick("alpha", Some("plum"))?;
    run.settle()?;
    assert_eq!(run.mark("alpha"), Some(PLUM.1));
    assert_eq!(run.mark("beta"), Some(TEAL.1));
    run.close_settings()?;
    assert_eq!(run.wash(), Some(TEAL.0), "the sidebar is still beta's");

    // Auto: the key goes, and beta is sky again.
    run.open_repositories()?;
    run.app.press("role:radio[Auto, Sky]")?;
    run.wait_pick("beta", None)?;
    run.settle()?;
    assert_eq!(run.mark("beta"), Some(SKY.1));
    run.close_settings()?;
    assert_eq!(run.wash(), Some(SKY.0));
    assert_eq!(run.pick("alpha").as_deref(), Some("plum"), "alpha keeps its pick");
    Ok(())
}

/// A custom colour: the swatch after the hues opens a popover with the
/// picker; a hex typed there recolours the repository's marks at once and,
/// it being the one shown, the accent and the sidebar, and is saved as
/// `#rrggbb`; the keyboard reaches the swatch from the popover, Return
/// opens it, Escape closes only it (not Settings) and leaves the keyboard
/// on the swatch; a hue
/// picked after it replaces it.
#[test]
fn a_custom_colour_from_the_popover_recolours_and_is_saved() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut run = start("custom", r#"{"appearance":"light"}"#)?;
    run.open_repositories()?;
    assert!(!run.app.screen().matches("id:custom-colour-hex")?, "closed at first");
    run.app.press("id:swatch-custom-alpha")?;
    run.app.wait_for_within("id:custom-colour-hex", WAIT)?;
    assert!(run.app.screen().matches("label:Saturation and brightness")? && run.app.screen().matches("label:Hue")?);
    run.app.clear("id:custom-colour-hex")?;
    run.app.type_text("id:custom-colour-hex", "#1F9E4A\n")?;
    run.wait_pick("alpha", Some("#1f9e4a"))?;
    run.settle()?;
    let (base, wash) = githago::custom_accent_colours([0x1f, 0x9e, 0x4a], false);
    assert_ne!(base, VIOLET.1);
    assert_eq!(run.mark("alpha"), Some(base), "alpha's marks take the derived base");
    assert_eq!(run.background("swatch-custom-alpha"), Some(base), "so does the swatch");
    assert_eq!(run.mark("beta"), Some(SKY.1), "beta's do not change");

    // Escape closes only the popover.
    run.app.press_key("escape")?;
    run.app.wait_for_gone("id:custom-colour-hex", WAIT)?;
    assert!(run.app.screen().matches("label:Close settings")?, "Escape closed only the popover");
    // The keyboard: opened, it is in the hex field; back past the hue
    // slider and the area is the swatch (the popover follows it in the
    // tab order).
    run.app.press("id:swatch-custom-alpha")?;
    run.app.wait_for_within("id:custom-colour-hex", WAIT)?;
    for _ in 0..3 {
        run.app.press_key("shift+tab")?;
        run.settle()?;
    }
    run.app.press_key("escape")?;
    run.app.wait_for_gone("id:custom-colour-hex", WAIT)?;
    // Return on the swatch opens it, Escape closes it and leaves the
    // keyboard there, so Return opens it again.
    run.app.press_key("enter")?;
    run.app.wait_for_within("id:custom-colour-hex", WAIT)?;
    run.app.press_key("escape")?;
    run.app.wait_for_gone("id:custom-colour-hex", WAIT)?;
    run.app.press_key("enter")?;
    run.app.wait_for_within("id:custom-colour-hex", WAIT)?;
    run.app.press_key("escape")?;
    run.app.wait_for_gone("id:custom-colour-hex", WAIT)?;
    assert!(run.app.screen().matches("label:Close settings")?);
    run.close_settings()?;
    assert_eq!(run.wash(), Some(wash), "the sidebar is the custom colour's wash");
    assert_eq!(run.accent()?, Some(base), "and the accent its base");

    // A hue after it replaces it.
    run.open_repositories()?;
    let hue = press_first_hue(&mut run)?;
    run.wait_pick("alpha", Some(&hue))?;
    run.settle()?;
    assert_ne!(run.mark("alpha"), Some(base));
    Ok(())
}

/// Presses the first hue swatch of alpha's row (after Auto) and says its
/// saved key.
fn press_first_hue(run: &mut Run) -> Result<String, String> {
    let names = ["Blue", "Sky", "Teal", "Moss", "Sand", "Pink", "Plum", "Violet", "Slate", "Graphite"];
    for name in names {
        let selector = format!("role:radiogroup[Accent of alpha] >> role:radio[{name}]");
        if run.app.screen().matches(&selector)? {
            run.app.press(&selector)?;
            return Ok(name.to_lowercase());
        }
    }
    Err("alpha is offered no hue".into())
}

/// A8: Settings ▸ Appearance has no Accent; a file's old `accent` loads, is
/// ignored, and is gone after the next save.
#[test]
fn the_old_global_accent_is_ignored_and_dropped_on_the_next_save() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut run = start("old", r#"{"appearance":"light","accent":"pink"}"#)?;
    assert_eq!(run.mark("alpha"), Some(VIOLET.1), "Auto, not pink");
    assert_eq!(run.wash(), Some(VIOLET.0));
    run.app.press_key("mod+,")?;
    run.app.wait_for_within("label:Close settings", WAIT)?;
    assert!(!run.app.screen().matches("role:radiogroup[Accent]")?, "no Accent setting on Appearance");
    run.app.press("role:radio[Dark]")?;
    for _ in 0..80 {
        run.app.run_for(Duration::from_millis(50))?;
        std::thread::sleep(Duration::from_millis(25));
        if run.saved()["appearance"] == "dark" {
            break;
        }
    }
    assert_eq!(run.saved()["appearance"], "dark");
    assert!(run.saved().get("accent").is_none(), "{}", run.saved());
    Ok(())
}

/// The saved shown tab's folder is gone at launch: the pane shown is the
/// first tab's, and the accent and wash are its colour (not the Blue of
/// "no tab shown").
#[test]
fn a_saved_tab_that_is_gone_leaves_the_first_tab_with_its_own_colour() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let base = std::env::temp_dir().join(format!("githago-repo-accent-gone-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let file = base.join("support/settings.json");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, r#"{"appearance":"light"}"#).unwrap();
    let mut dirs = Vec::new();
    for repo in ["alpha", "beta"] {
        let dir = base.join(repo);
        std::fs::create_dir_all(&dir).unwrap();
        git(&dir, &["init", "--quiet", "-b", "main"]);
        git(&dir, &["config", "user.name", "Test"]);
        git(&dir, &["config", "user.email", "test@example.com"]);
        std::fs::write(dir.join("f.txt"), "f").unwrap();
        git(&dir, &["add", "."]);
        git(&dir, &["commit", "--quiet", "-m", &format!("First of {repo}")]);
        dirs.push(dir);
    }
    let tabs = base.join("support/workspace.json");
    let list: Vec<String> = [&dirs[0], &dirs[1], &base.join("gone")].iter().map(|d| format!("{:?}", d.display().to_string())).collect();
    std::fs::write(&tabs, format!(r#"{{"repos":[{}],"active":2}}"#, list.join(","))).unwrap();
    githago::use_scale(1.0);
    githago::use_settings_file(&file);
    githago::use_workspace_file(&tabs);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, reduce_motion: true, ..Environment::default() };
    let app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        clock: nsh_core::time::Clock::manual(SystemTime::now()),
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string());
    let mut run = Run { app: app?, file, base };
    run.app.wait_for_within("First of alpha", WAIT)?;
    run.settle()?;
    assert_eq!(run.mark("alpha"), Some(VIOLET.1));
    assert_eq!(run.wash(), Some(VIOLET.0), "the sidebar is alpha's");
    assert_eq!(run.accent()?, Some(VIOLET.1), "so is the accent");
    Ok(())
}
