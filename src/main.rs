//! Runs githago on macOS (`cargo run -- <repository>`).

use nsh_platform_macos as platform;

fn main() -> impl std::process::Termination {
    platform::run_app(
        platform::AppSource::Rust(platform::Root::of::<githago::App>()),
        platform::AppOptions { title: "githago".to_owned(), size: (1440, 900), ..Default::default() },
    )
}
