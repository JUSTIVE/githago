//! Runs githago on macOS (`cargo run -- <repository>`).
//!
//! `GITHAGO_APPEARANCE=light|dark` fixes the appearance for this run (for
//! screenshots in both); unset, the window follows the system.

use nsh_core::platform::Appearance;
use nsh_platform_macos as platform;

fn main() -> impl std::process::Termination {
    let appearance = match std::env::var("GITHAGO_APPEARANCE").as_deref() {
        Ok("light") => Appearance::Light,
        Ok("dark") => Appearance::Dark,
        _ => Appearance::System,
    };
    platform::run_app(
        platform::AppSource::Rust(platform::Root::of::<githago::App>()),
        platform::AppOptions { title: "githago".to_owned(), size: (1440, 900), appearance, ..Default::default() },
    )
}
