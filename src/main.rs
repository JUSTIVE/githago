//! Runs githago on macOS (`cargo run -- <repository>`).
//!
//! The window opens in the appearance chosen in Settings, so the first
//! frame is already right. `GITHAGO_APPEARANCE=light|dark` fixes it for
//! this run (for screenshots in both), without saving it.
//! `GITHAGO_SIZE=<w>x<h>` opens the window at that size (a narrow
//! screenshot), in place of 1440 x 900.

use nsh_platform_macos as platform;

fn main() -> impl std::process::Termination {
    in_tool_path();
    // `NSH_FPS=hidden` (or any value): nsh's performance monitor, and its
    // one `nsh::fps` line a second on stderr.
    if std::env::var_os("NSH_FPS").is_some() {
        static STDERR: Stderr = Stderr;
        if log::set_logger(&STDERR).is_ok() {
            log::set_max_level(log::LevelFilter::Info);
        }
    }
    platform::run_app(
        platform::AppSource::Rust(platform::Root::of::<githago::App>()),
        platform::AppOptions {
            // nsh's storage (the window's place) beside the settings, not in
            // the `default` folder every app without an id shares.
            data_dir: std::env::var_os("HOME").map(|home| std::path::PathBuf::from(home).join("Library/Application Support/githago")),
            title: "githago".to_owned(),
            size: githago::launch_size().unwrap_or((1440, 900)),
            appearance: githago::launch_appearance(),
            ..Default::default()
        },
    )
}

/// Run as the bundled app (`githago.app`, opened from Finder or the Dock),
/// re-runs itself with Homebrew's bin directories on `PATH`, so git and
/// `gh` resolve as they do in a terminal. launchd gives an app only
/// `/usr/bin:/bin:/usr/sbin:/sbin`. Changing the environment in-process
/// would need `unsafe`, so the process replaces itself (same pid) before
/// any thread or window exists. Returns when there is nothing to add, when
/// not in a bundle, or if the re-run fails.
fn in_tool_path() {
    use std::os::unix::process::CommandExt;
    let Ok(exe) = std::env::current_exe() else { return };
    if !exe.to_string_lossy().contains(".app/Contents/MacOS/") {
        return;
    }
    let Some(path) = githago::launch_path(std::env::var_os("PATH").as_deref(), std::path::Path::is_dir) else { return };
    let error = std::process::Command::new(exe).args(std::env::args_os().skip(1)).env("PATH", path).exec();
    eprintln!("githago: could not re-run with the tool PATH: {error}");
}

/// Log lines (`nsh::fps` among them) on stderr.
struct Stderr;

impl log::Log for Stderr {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        metadata.level() <= log::Level::Info
    }

    fn log(&self, record: &log::Record<'_>) {
        if self.enabled(record.metadata()) {
            eprintln!("{} {}", record.target(), record.args());
        }
    }

    fn flush(&self) {}
}
