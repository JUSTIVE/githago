//! githago: a git client on Native Shell.

pub mod actions;
mod commands;
pub mod diff_options;
mod entrance;
mod find;
#[cfg(debug_assertions)]
#[doc(hidden)]
pub mod flight_probe;
pub mod git;
pub mod github;
pub mod graph;
pub mod hunks;
pub mod image_diff;
pub mod keymap;
pub mod lines;
pub mod markdown;
pub mod operation;
mod palette;
mod prefs;
#[cfg(debug_assertions)]
#[doc(hidden)]
pub mod rail_probe;
mod settings;
mod shell;
pub mod stats;
mod store;
pub mod ref_tree;
pub mod tree;
#[cfg(debug_assertions)]
#[doc(hidden)]
pub use entrance::probe as entrance_probe;
#[cfg(debug_assertions)]
#[doc(hidden)]
pub use find::fault;
#[cfg(debug_assertions)]
#[doc(hidden)]
pub use git::probe;
#[cfg(debug_assertions)]
#[doc(hidden)]
pub use store::insights_hold;
#[cfg(debug_assertions)]
#[doc(hidden)]
pub use store::load_hold;
#[cfg(debug_assertions)]
#[doc(hidden)]
pub use store::search_hold;
mod ui;
pub mod undo;

mod workspace;

/// Tests: a custom accent's derived base and sidebar wash in light
/// (`dark` false) or dark, as nsh packs a colour (`0xRRGGBBAA`).
#[doc(hidden)]
pub fn custom_accent_colours(pick: [u8; 3], dark: bool) -> (u32, u32) {
    let palette = ui::theme::Accent::Custom(pick).palette(dark).unwrap_or_else(|| unreachable!("a custom accent has a palette"));
    let as_u32 = |c: [u8; 3]| (u32::from(c[0]) << 24) | (u32::from(c[1]) << 16) | (u32::from(c[2]) << 8) | 0xff;
    (as_u32(palette.base), as_u32(palette.wash))
}

use std::path::PathBuf;

use nsh_core::prelude::*;

/// The app's UI set.
#[native_module("githago/native")]
fn native(registry: &mut Registry) {
    registry.register::<App>();
}

/// The repositories the next window opens, set by [`open_repository`].
static REPOSITORIES: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

/// Makes the app open the repository at `dir` as a tab, in place of the
/// remembered tabs, the first argument and the working directory, and
/// without saving the tabs. Each call adds a tab; the first is shown.
/// Call before the app starts (tests do).
/// Draws the 100 % step at `scale` in place of githago's 90 %: for tests
/// that measure sizes as `ui::theme` writes them. Call before the app starts.
pub fn use_scale(scale: f32) {
    ui::theme::set_base(scale);
}

pub fn open_repository(dir: impl Into<PathBuf>) {
    REPOSITORIES.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(dir.into());
}

/// Puts `dir` first on the PATH `gh` is looked up and run with, so a
/// test's fake `gh` answers in place of GitHub's. Call before the app
/// starts.
pub fn use_gh_from(dir: impl Into<PathBuf>) {
    github::put_first_on_path(dir.into());
}

/// Where [`App`] keeps its settings, set by [`use_settings_file`].
static SETTINGS_FILE: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

/// Makes the app read and save its settings at `file` (a test's temporary
/// file) in place of the user's. Call before the app starts. Without it,
/// a run under [`open_repository`] or `GITHAGO_EPHEMERAL` keeps its
/// settings in memory.
pub fn use_settings_file(file: impl Into<PathBuf>) {
    *SETTINGS_FILE.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(file.into());
}

/// Where [`App`] keeps its tabs and recent repositories, set by
/// [`use_workspace_file`].
static WORKSPACE_FILE: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

/// Makes the app read and save its workspace (the tabs and the recent
/// repositories) at `file`, a test's temporary file, in place of the
/// user's; the repositories given to [`open_repository`] are added to its
/// tabs, the first shown. Call before the app starts.
pub fn use_workspace_file(file: impl Into<PathBuf>) {
    *WORKSPACE_FILE.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(file.into());
}

/// The settings file of this run, if any (`settings::file_for`).
fn settings_file(testing: bool) -> Option<PathBuf> {
    let given = SETTINGS_FILE.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
    settings::file_for(given, std::env::var_os("GITHAGO_EPHEMERAL").is_some(), testing, settings::default_file())
}

/// What the window opens with: the settings and the tabs. Read before
/// the app starts when `main.rs` calls [`launch_appearance`], so the
/// engine thread reads no file and runs no git at launch.
struct Launch {
    values: settings::Settings,
    note: Option<settings::Note>,
    settings_file: Option<PathBuf>,
    tabs: workspace::Saved,
    tabs_file: Option<PathBuf>,
}

/// The launch [`launch_appearance`] read, for [`App`] to take.
static PREPARED: std::sync::Mutex<Option<Launch>> = std::sync::Mutex::new(None);

impl Launch {
    /// Reads the settings and the tabs to open (git for the argument's
    /// top level, workspace.json read and written): blocking work.
    fn read() -> Self {
        // Under an nsh host (`nsh test --target macos`, scripts/shot.sh),
        // which runs the root without `main`'s arguments.
        if let Some(dir) = std::env::var_os("GITHAGO_REPO") {
            let mut given = REPOSITORIES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if given.is_empty() {
                given.push(PathBuf::from(dir));
            }
        }
        let testing = !REPOSITORIES.lock().unwrap_or_else(std::sync::PoisonError::into_inner).is_empty()
            || WORKSPACE_FILE.lock().unwrap_or_else(std::sync::PoisonError::into_inner).is_some();
        let settings_file = settings_file(testing);
        let (values, note) = settings_file.as_deref().map(settings::Settings::load).unwrap_or_default();
        let (tabs, tabs_file) = initial_tabs(values.reopen_at_launch);
        Self { values, note, settings_file, tabs, tabs_file }
    }
}

/// Reads what the window opens with (`main.rs`, before the first frame,
/// off the engine thread), and says the appearance to open it in:
/// `GITHAGO_APPEARANCE` for this run, else the saved one.
pub fn launch_appearance() -> nsh_core::platform::Appearance {
    let launch = Launch::read();
    let chosen = match std::env::var("GITHAGO_APPEARANCE").as_deref() {
        Ok("light") => settings::Appearance::Light,
        Ok("dark") => settings::Appearance::Dark,
        _ => launch.values.appearance,
    };
    *PREPARED.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(launch);
    shell::platform_appearance(chosen)
}

/// Where package managers put `git` and `gh` (Homebrew on Apple silicon,
/// then on Intel), which a shell's profile adds to `PATH` but Finder's
/// launch does not.
const TOOL_DIRS: [&str; 2] = ["/opt/homebrew/bin", "/usr/local/bin"];

/// The `PATH` an app launched from Finder or the Dock should run git and
/// `gh` with: `current` (launchd's `/usr/bin:/bin:/usr/sbin:/sbin`) with
/// each of [`TOOL_DIRS`] that `exists` and is missing added at the end, so
/// what the user's `PATH` already orders stays first. `None` when nothing
/// is missing. `main.rs` re-runs the bundled app with it.
pub fn launch_path(current: Option<&std::ffi::OsStr>, exists: impl Fn(&std::path::Path) -> bool) -> Option<std::ffi::OsString> {
    let mut dirs: Vec<PathBuf> = current.map(|p| std::env::split_paths(p).collect()).unwrap_or_default();
    let before = dirs.len();
    for dir in TOOL_DIRS.map(std::path::Path::new) {
        if !dirs.iter().any(|d| d == dir) && exists(dir) {
            dirs.push(dir.to_path_buf());
        }
    }
    if dirs.len() == before {
        return None;
    }
    std::env::join_paths(dirs).ok()
}

/// The top of the work tree `dir` is in, or `None` outside one.
fn toplevel(dir: &std::path::Path) -> Option<PathBuf> {
    let out = std::process::Command::new("git").arg("-C").arg(dir).args(["rev-parse", "--show-toplevel"]).output().ok()?;
    out.status.success().then(|| PathBuf::from(String::from_utf8_lossy(&out.stdout).trim()))
}

/// The tabs to open, and where to save them: [`open_repository`]'s (not
/// saved), else the saved ones with the first argument's repository (or,
/// with no tabs at all, the working directory's) added and shown.
fn initial_tabs(reopen: bool) -> (workspace::Saved, Option<PathBuf>) {
    #[cfg(debug_assertions)]
    if shell::prepare_scene() {
        return (workspace::Saved::default(), None);
    }
    let given = std::mem::take(&mut *REPOSITORIES.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
    // A test's workspace file: its tabs, with the given ones added.
    if let Some(file) = WORKSPACE_FILE.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone() {
        let mut saved = if reopen { workspace::Saved::read(&file) } else { workspace::Saved::default() };
        let first = given.first().cloned();
        for dir in given {
            saved = saved.with(dir);
        }
        saved.repos.retain(|r| r.exists());
        if let Some(first) = first {
            saved.active = saved.repos.iter().position(|r| *r == first);
        }
        let _ = saved.write(&file);
        return (saved, Some(file));
    }
    if !given.is_empty() {
        return (workspace::Saved { repos: given, active: Some(0), ..workspace::Saved::default() }, None);
    }
    // A throwaway run (screenshots, reviews): the argument's repository
    // alone, and the saved tabs neither read nor written.
    if std::env::var_os("GITHAGO_EPHEMERAL").is_some() {
        let dir = std::env::args_os().nth(1).map(PathBuf::from).and_then(|d| toplevel(&d));
        return (workspace::Saved { repos: dir.into_iter().collect(), active: Some(0), ..workspace::Saved::default() }, None);
    }
    let file = workspace::default_file();
    // Reopen at launch off: only the repository githago was started in.
    let mut saved = if reopen { file.as_deref().map(workspace::Saved::read).unwrap_or_default() } else { workspace::Saved::default() };
    let arg = std::env::args_os().nth(1).map(PathBuf::from);
    let start = arg.or_else(|| saved.repos.is_empty().then(|| std::env::current_dir().unwrap_or_default()));
    if let Some(dir) = start.as_deref().and_then(toplevel) {
        saved = saved.with(dir);
    }
    saved.repos.retain(|r| r.exists());
    if let Some(file) = &file {
        let _ = saved.write(file);
    }
    (saved, file)
}

#[component]
pub fn App() -> impl IntoElement {
    // Read before the app by `main.rs`; a run without it (headless
    // tests) reads here.
    let prepared = PREPARED.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take();
    let Launch { mut values, note, settings_file, tabs, tabs_file } = prepared.unwrap_or_else(Launch::read);
    // `GITHAGO_ZOOM` (screenshots) is this run's zoom, until the user steps it.
    if let Some(zoom) = std::env::var("GITHAGO_ZOOM").ok().and_then(|z| z.parse::<f32>().ok()) {
        values.zoom = ui::theme::zoom::snap(zoom);
    }
    let prefs = prefs::Prefs::new(values, note, settings_file);
    provide_context(prefs);
    // The repository shown at launch gives the accent before the first
    // view; with none open, Blue is the theme as written.
    // The tab `Workspace::new` shows: a saved `active` past the end (its
    // folder gone) falls to the first.
    let shown = tabs.active.and_then(|i| tabs.repos.get(i)).or(tabs.repos.first());
    ui::theme::install_repo_accent(shown.map_or_else(ui::theme::Accent::default, |d| prefs.accent_of(d, &workspace::repo_name(d))));
    ui::theme::install_zoom(computed(move || ui::theme::zoom::snap(prefs.get(|s| s.zoom))));
    ui::controls::provide_editing();
    provide_context(workspace::Workspace::new(tabs, tabs_file));
    shell::follow_settings();
    // A Rust root declares its desktop window itself (so since nsh 0.9, and
    // still in 0.10): the core makes no implicit one, and off the desktops
    // the view is the screen.
    if os().is_desktop() && idiom() != nsh_core::platform::Idiom::Terminal {
        let given = launch_size();
        let (w, h) = given.unwrap_or((1440, 900));
        // It opens where the user left it, unless a run asks for a size
        // (`GITHAGO_SIZE`) or is a throwaway one (screenshots, reviews).
        let restore = given.is_none() && std::env::var_os("GITHAGO_EPHEMERAL").is_none();
        nsh_core::element::desktop::window()
            .id("main")
            .title("githago")
            .default_size(Size::new(Points(w as f32), Points(h as f32)))
            .restore_bounds(restore)
            .content(shell::window)
            .into_element()
    } else {
        shell::window().into_element()
    }
}

/// The window's size from `GITHAGO_SIZE` (`1100x800`), if set and valid.
pub fn launch_size() -> Option<(i32, i32)> {
    let size = std::env::var("GITHAGO_SIZE").ok()?;
    let (w, h) = size.split_once('x')?;
    Some((w.trim().parse().ok()?, h.trim().parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::launch_path;
    use std::ffi::OsStr;

    #[test]
    fn launch_path_adds_the_missing_tool_dirs_last() {
        let finder = OsStr::new("/usr/bin:/bin:/usr/sbin:/sbin");
        let path = launch_path(Some(finder), |_| true).unwrap();
        assert_eq!(path, "/usr/bin:/bin:/usr/sbin:/sbin:/opt/homebrew/bin:/usr/local/bin");
    }

    #[test]
    fn launch_path_skips_dirs_that_are_there_or_absent() {
        let shell = OsStr::new("/usr/local/bin:/usr/bin:/bin");
        let path = launch_path(Some(shell), |d| d.ends_with("homebrew/bin")).unwrap();
        assert_eq!(path, "/usr/local/bin:/usr/bin:/bin:/opt/homebrew/bin");
        assert_eq!(launch_path(Some(shell), |d| d.starts_with("/usr/local")), None, "nothing missing");
        assert_eq!(launch_path(Some(OsStr::new("/opt/homebrew/bin:/usr/local/bin")), |_| true), None);
        assert_eq!(launch_path(None, |d| d.starts_with("/usr/local")).unwrap(), "/usr/local/bin");
    }
}
