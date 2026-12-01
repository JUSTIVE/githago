//! githago: a git client on Native Shell.

pub mod actions;
mod commands;
mod find;
pub mod git;
pub mod github;
pub mod graph;
pub mod hunks;
pub mod operation;
mod palette;
mod prefs;
mod settings;
mod shell;
mod store;
#[cfg(debug_assertions)]
#[doc(hidden)]
pub use store::load_hold;
#[cfg(debug_assertions)]
#[doc(hidden)]
pub use store::search_hold;
#[cfg(debug_assertions)]
#[doc(hidden)]
pub use git::probe;
#[cfg(debug_assertions)]
#[doc(hidden)]
pub use find::fault;
pub mod undo;
mod workspace;
mod ui;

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
        let testing = !REPOSITORIES.lock().unwrap_or_else(std::sync::PoisonError::into_inner).is_empty();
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
    if !given.is_empty() {
        return (workspace::Saved { repos: given, active: Some(0) }, None);
    }
    // A throwaway run (screenshots, reviews): the argument's repository
    // alone, and the saved tabs neither read nor written.
    if std::env::var_os("GITHAGO_EPHEMERAL").is_some() {
        let dir = std::env::args_os().nth(1).map(PathBuf::from).and_then(|d| toplevel(&d));
        return (workspace::Saved { repos: dir.into_iter().collect(), active: Some(0) }, None);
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
    let Launch { values, note, settings_file, tabs, tabs_file } = prepared.unwrap_or_else(Launch::read);
    ui::theme::install_accent(values.accent);
    provide_context(prefs::Prefs::new(values, note, settings_file));
    ui::controls::provide_editing();
    provide_context(workspace::Workspace::new(tabs, tabs_file));
    shell::follow_settings();
    shell::window()
}
