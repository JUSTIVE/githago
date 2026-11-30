//! Runs githago on macOS (`cargo run -- <repository>`).
//!
//! The window opens in the appearance chosen in Settings, so the first
//! frame is already right. `GITHAGO_APPEARANCE=light|dark` fixes it for
//! this run (for screenshots in both), without saving it.

use nsh_platform_macos as platform;

fn main() -> impl std::process::Termination {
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
