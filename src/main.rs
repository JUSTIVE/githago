//! Runs githago on macOS (`cargo run -- <repository>`).
//!
//! The window opens in the appearance chosen in Settings, so the first
//! frame is already right. `GITHAGO_APPEARANCE=light|dark` fixes it for
//! this run (for screenshots in both), without saving it.

use nsh_platform_macos as platform;

fn main() -> impl std::process::Termination {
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
            title: "githago".to_owned(),
            size: (1440, 900),
            appearance: githago::launch_appearance(),
            ..Default::default()
        },
    )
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
