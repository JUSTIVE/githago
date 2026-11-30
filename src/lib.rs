//! githago: a git client on Native Shell.

pub mod actions;
pub mod git;
pub mod github;
pub mod graph;
mod shell;
mod store;
mod ui;

use std::path::PathBuf;

use nsh_core::prelude::*;

/// The app's UI set.
#[native_module("githago/native")]
fn native(registry: &mut Registry) {
    registry.register::<App>();
}

/// The repository the next window opens, set by [`open_repository`].
static REPOSITORY: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

/// Makes the app open the repository at (or containing) `dir`, in place of
/// the first argument or the working directory. Call before it starts.
pub fn open_repository(dir: impl Into<PathBuf>) {
    *REPOSITORY.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(dir.into());
}

/// The repository to open: [`open_repository`]'s, else the first argument,
/// else the working directory.
fn repository_dir() -> PathBuf {
    REPOSITORY
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
        .or_else(|| std::env::args_os().nth(1).map(PathBuf::from))
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_default())
}

#[component]
pub fn App() -> impl IntoElement {
    ui::theme::install();
    let store = store::Store::new(repository_dir());
    provide_context(store);
    store.refresh();
    store.refresh_hub();
    shell::window()
}
