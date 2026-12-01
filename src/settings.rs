//! What the user set in Settings, and the file it is kept in
//! (`~/Library/Application Support/githago/settings.json`, beside the
//! workspace file and separate from it). Plain Rust: the reactive side is
//! `prefs.rs`.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::git::PullStrategy;
use crate::ui::theme::Accent;

/// Light, dark, or whatever macOS shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

impl Appearance {
    /// In the order Settings shows them.
    pub const ALL: [Appearance; 3] = [Appearance::Light, Appearance::Dark, Appearance::System];

    pub fn name(self) -> &'static str {
        match self {
            Appearance::System => "System",
            Appearance::Light => "Light",
            Appearance::Dark => "Dark",
        }
    }
}

/// A page of Settings, in the list on its leading side. More pages go
/// into `ALL`; the list and the keys follow it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Page {
    #[default]
    Appearance,
    Repositories,
    Git,
    GitHub,
}

impl Page {
    /// In the order the list shows them.
    pub const ALL: [Page; 4] = [Page::Appearance, Page::Repositories, Page::Git, Page::GitHub];

    /// The page's name in the list, and its title.
    pub fn title(self) -> &'static str {
        match self {
            Page::Appearance => "Appearance",
            Page::Repositories => "Repositories",
            Page::Git => "Git",
            Page::GitHub => "GitHub",
        }
    }

    /// Where in `ALL` it is.
    pub fn index(self) -> usize {
        Page::ALL.iter().position(|p| *p == self).unwrap_or(0)
    }
}

/// How often the shown repository is fetched in the background, in
/// minutes: Off, or one of these.
pub const AUTO_FETCH_MINUTES: [Option<u32>; 4] = [None, Some(5), Some(15), Some(30)];

/// Every value Settings keeps. Each field has a default, and unknown
/// fields are ignored, so newer and older builds share one file.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Settings {
    pub appearance: Appearance,
    pub accent: Accent,
    /// Whether the tabs open at the last quit come back at launch.
    pub reopen_at_launch: bool,
    pub pull: PullStrategy,
    /// `None` is Off; else 5, 15 or 30.
    pub auto_fetch_minutes: Option<u32>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            appearance: Appearance::System,
            accent: Accent::Blue,
            reopen_at_launch: true,
            pull: PullStrategy::FastForward,
            auto_fetch_minutes: None,
        }
    }
}

/// Why the file is not what is in memory, for the line under Settings'
/// title.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Note {
    /// It could not be read; it was kept as `settings.json.bak`.
    Broken,
    /// The last change could not be written.
    SaveFailed(String),
}

impl Note {
    pub fn message(&self) -> String {
        match self {
            Note::Broken => {
                "Your settings file couldn't be read, so defaults are in use. The old file is saved as settings.json.bak.".to_owned()
            }
            Note::SaveFailed(reason) => format!("Couldn't save settings: {reason}."),
        }
    }
}

impl Settings {
    /// The settings in `file`: the defaults when there is none; when it
    /// cannot be read, the defaults and [`Note::Broken`], with the file
    /// moved to `settings.json.bak` (replacing an older one) so nothing is
    /// lost.
    pub fn load(file: &Path) -> (Self, Option<Note>) {
        let Ok(text) = std::fs::read_to_string(file) else { return (Self::default(), None) };
        if let Ok(settings) = serde_json::from_str::<Self>(&text) {
            (settings.checked(), None)
        } else {
            let _ = std::fs::rename(file, backup(file));
            (Self::default(), Some(Note::Broken))
        }
    }

    /// Writes the whole file: a temporary file first, renamed over the old
    /// one, so a crash never leaves half a file.
    pub fn save(&self, file: &Path) -> Result<(), String> {
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        let temp = file.with_extension("json.tmp");
        crate::workspace::write_synced(&temp, json.as_bytes()).map_err(|e| e.to_string())?;
        std::fs::rename(&temp, file).map_err(|e| e.to_string())
    }

    /// An interval Settings does not offer is Off.
    fn checked(mut self) -> Self {
        if !AUTO_FETCH_MINUTES.contains(&self.auto_fetch_minutes) {
            self.auto_fetch_minutes = None;
        }
        self
    }

    pub fn auto_fetch_interval(&self) -> Option<Duration> {
        self.auto_fetch_minutes.map(|m| Duration::from_secs(u64::from(m) * 60))
    }
}

/// `settings.json.bak` beside `file`.
pub fn backup(file: &Path) -> PathBuf {
    file.with_extension("json.bak")
}

/// The settings file in the user's Application Support folder.
pub fn default_file() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|home| PathBuf::from(home).join("Library/Application Support/githago/settings.json"))
}

/// Where this run keeps its settings: `given` (a test's temporary file)
/// if any; else nowhere (in memory) for a throwaway run
/// (`GITHAGO_EPHEMERAL`) or a test's (`open_repository`); else
/// `default`.
pub fn file_for(given: Option<PathBuf>, ephemeral: bool, testing: bool, default: Option<PathBuf>) -> Option<PathBuf> {
    if given.is_some() {
        return given;
    }
    if ephemeral || testing { None } else { default }
}

/// Whether the background fetch of a repository last fetched (or opened)
/// at `since` is due at `now`, fetching every `every` (`None`: Off).
pub fn fetch_due(every: Option<Duration>, since: Instant, now: Instant) -> bool {
    every.is_some_and(|every| now.saturating_duration_since(since) >= every)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("githago-settings-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("settings.json")
    }

    #[test]
    fn pages_start_at_appearance_and_know_their_place() {
        assert_eq!(Page::default(), Page::Appearance);
        for (i, p) in Page::ALL.into_iter().enumerate() {
            assert_eq!(p.index(), i);
        }
    }

    #[test]
    fn settings_round_trip_and_a_missing_file_is_the_defaults() {
        let file = temp("round");
        assert_eq!(Settings::load(&file), (Settings::default(), None));
        let settings = Settings {
            appearance: Appearance::Dark,
            accent: Accent::Teal,
            reopen_at_launch: false,
            pull: PullStrategy::Rebase,
            auto_fetch_minutes: Some(15),
        };
        settings.save(&file).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains(r#""pull": "rebase""#), "{text}");
        assert!(text.contains(r#""accent": "teal""#), "{text}");
        assert!(text.contains(r#""appearance": "dark""#), "{text}");
        assert_eq!(Settings::load(&file), (settings, None));
        assert!(!file.with_extension("json.tmp").exists());
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
    }

    #[test]
    fn unknown_and_missing_fields_are_tolerated() {
        let file = temp("unknown");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, r#"{"pull":"merge","future_setting":[1,2],"auto_fetch_minutes":7}"#).unwrap();
        let (settings, note) = Settings::load(&file);
        assert_eq!(note, None);
        assert_eq!(settings.pull, PullStrategy::Merge);
        assert!(settings.reopen_at_launch, "a missing field is its default");
        assert_eq!(settings.auto_fetch_minutes, None, "an interval Settings does not offer is Off");
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
    }

    #[test]
    fn a_broken_file_falls_back_to_the_defaults_and_is_kept() {
        let file = temp("broken");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, "{ not json").unwrap();
        let (settings, note) = Settings::load(&file);
        assert_eq!(settings, Settings::default());
        assert_eq!(note, Some(Note::Broken));
        assert_eq!(std::fs::read_to_string(backup(&file)).unwrap(), "{ not json");
        assert!(!file.exists());
        // A second broken file replaces the older copy.
        std::fs::write(&file, "[]]").unwrap();
        assert_eq!(Settings::load(&file).1, Some(Note::Broken));
        assert_eq!(std::fs::read_to_string(backup(&file)).unwrap(), "[]]");
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
    }

    #[test]
    fn throwaway_and_test_runs_keep_settings_in_memory() {
        let default = Some(PathBuf::from("/home/settings.json"));
        assert_eq!(file_for(None, true, false, default.clone()), None, "GITHAGO_EPHEMERAL writes nothing");
        assert_eq!(file_for(None, false, true, default.clone()), None, "open_repository's tests write nothing");
        assert_eq!(file_for(None, false, false, default.clone()), default);
        let given = Some(PathBuf::from("/tmp/x/settings.json"));
        assert_eq!(file_for(given.clone(), true, true, default), given, "a test's own file wins");
    }

    #[test]
    fn a_fetch_is_due_once_the_interval_has_passed() {
        let start = Instant::now();
        let five = Some(Duration::from_secs(300));
        assert!(!fetch_due(None, start, start + Duration::from_secs(10_000)), "Off never fetches");
        assert!(!fetch_due(five, start, start + Duration::from_secs(299)));
        assert!(fetch_due(five, start, start + Duration::from_secs(300)));
        assert!(!fetch_due(five, start + Duration::from_secs(10), start), "a clock behind is not due");
    }
}
