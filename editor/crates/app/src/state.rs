//! Window bounds and theme preference persisted on the local device.

use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Window title shown by the editor.
pub const APP_TITLE: &str = "Slop Editor";
/// File name of the UI state persisted on the local device.
pub const UI_STATE_FILE: &str = "ui.yaml";
/// Default window width in logical pixels.
pub const WINDOW_DEFAULT_WIDTH: f32 = 1280.;
/// Default window height in logical pixels.
pub const WINDOW_DEFAULT_HEIGHT: f32 = 800.;
/// Smallest accepted window width in logical pixels.
pub const WINDOW_MIN_WIDTH: f32 = 900.;
/// Smallest accepted window height in logical pixels.
pub const WINDOW_MIN_HEIGHT: f32 = 600.;

/// Theme preference persisted in the UI state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemePreference {
    /// Follow the operating system light or dark appearance.
    #[default]
    System,
    /// Always use the light appearance.
    Light,
    /// Always use the dark appearance.
    Dark,
}

impl ThemePreference {
    /// Returns the next preference in the toggle cycle.
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::System => Self::Light,
            Self::Light => Self::Dark,
            Self::Dark => Self::System,
        }
    }

    /// Resolves this preference to dark or light for the given system appearance.
    #[must_use]
    pub const fn resolve(self, system_dark: bool) -> bool {
        match self {
            Self::System => system_dark,
            Self::Light => false,
            Self::Dark => true,
        }
    }

    /// Returns the user-visible name of the preference.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }
}

/// Last window bounds and theme preference persisted on the local device.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiState {
    /// Window width in logical pixels.
    pub width: f32,
    /// Window height in logical pixels.
    pub height: f32,
    /// Last window horizontal position in logical pixels.
    pub window_x: Option<f32>,
    /// Last window vertical position in logical pixels.
    pub window_y: Option<f32>,
    /// Stable UUID of the display holding the window.
    pub window_display: Option<String>,
    /// Whether the window was maximized.
    pub window_maximized: bool,
    /// Theme preference, following the system by default.
    pub theme: ThemePreference,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            width: WINDOW_DEFAULT_WIDTH,
            height: WINDOW_DEFAULT_HEIGHT,
            window_x: None,
            window_y: None,
            window_display: None,
            window_maximized: false,
            theme: ThemePreference::System,
        }
    }
}

impl UiState {
    /// Clamps invalid or out-of-range values to usable bounds.
    #[must_use]
    pub fn normalized(&self) -> Self {
        Self {
            width: finite_positive(self.width, WINDOW_DEFAULT_WIDTH).max(WINDOW_MIN_WIDTH),
            height: finite_positive(self.height, WINDOW_DEFAULT_HEIGHT).max(WINDOW_MIN_HEIGHT),
            window_x: self.window_x.filter(|value| value.is_finite()),
            window_y: self.window_y.filter(|value| value.is_finite()),
            window_display: self
                .window_display
                .clone()
                .filter(|value| !value.is_empty()),
            window_maximized: self.window_maximized,
            theme: self.theme,
        }
    }
}

/// Loads UI state saved on this device, or the defaults when absent.
#[must_use]
pub fn load() -> UiState {
    let Some(path) = state_path() else {
        eprintln!("slop-editor: cannot determine the config directory for UI state");
        return UiState::default();
    };
    load_at(&path).unwrap_or_else(|error| {
        eprintln!("slop-editor: cannot load UI state: {error}");
        UiState::default()
    })
}

/// Saves UI state for this device, replacing the previous file atomically.
pub fn save(state: &UiState) {
    let Some(path) = state_path() else {
        eprintln!("slop-editor: cannot determine the config directory for UI state");
        return;
    };
    if let Err(error) = save_at(&path, state) {
        eprintln!("slop-editor: cannot save UI state: {error}");
    }
}

fn state_path() -> Option<PathBuf> {
    home_dir().map(|home| home.join(".config").join("slop-editor").join(UI_STATE_FILE))
}

/// Returns the configured home directory for editor preferences.
pub fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

fn load_at(path: &Path) -> Result<UiState, String> {
    match fs::read_to_string(path) {
        Ok(text) if text.trim().is_empty() => Ok(UiState::default()),
        Ok(text) => {
            let state: UiState = serde_yaml::from_str(&text)
                .map_err(|error| format!("invalid UI state at `{}`: {error}", path.display()))?;
            Ok(state.normalized())
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(UiState::default()),
        Err(error) => Err(format!(
            "cannot read UI state at `{}`: {error}",
            path.display()
        )),
    }
}

fn save_at(path: &Path, state: &UiState) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| {
            format!(
                "cannot create config directory `{}`: {error}",
                parent.display()
            )
        })?;
    }
    let text = serde_yaml::to_string(&state.normalized())
        .map_err(|error| format!("cannot encode UI state: {error}"))?;
    let name: &OsStr = path
        .file_name()
        .ok_or_else(|| format!("`{}` has no file name", path.display()))?;
    let mut temporary_name = name.to_os_string();
    temporary_name.push(".writing");
    let temporary = path.with_file_name(temporary_name);
    fs::write(&temporary, text.as_bytes()).map_err(|error| {
        format!(
            "cannot write UI state at `{}`: {error}",
            temporary.display()
        )
    })?;
    if let Err(error) = fs::rename(&temporary, path) {
        let _ = fs::remove_file(&temporary);
        return Err(format!(
            "cannot replace UI state at `{}`: {error}",
            path.display()
        ));
    }
    Ok(())
}

fn finite_positive(value: f32, fallback: f32) -> f32 {
    if value.is_finite() && value > 0. {
        value
    } else {
        fallback
    }
}

#[cfg(test)]
mod tests {
    use super::{ThemePreference, UiState, load_at, save_at};
    use tempfile::tempdir;

    #[test]
    fn cycles_and_resolves_theme_preferences() {
        assert_eq!(ThemePreference::default(), ThemePreference::System);
        assert_eq!(ThemePreference::System.next(), ThemePreference::Light);
        assert_eq!(ThemePreference::Light.next(), ThemePreference::Dark);
        assert_eq!(ThemePreference::Dark.next(), ThemePreference::System);
        assert!(ThemePreference::System.resolve(true));
        assert!(!ThemePreference::System.resolve(false));
        assert!(!ThemePreference::Light.resolve(true));
        assert!(ThemePreference::Dark.resolve(false));
    }

    #[test]
    fn round_trips_ui_state() {
        // UNWRAP: the test needs a writable temporary directory to exercise the round trip.
        let root = tempdir().expect("temp dir");
        let path = root.path().join("slop-editor").join("ui.yaml");
        let state = UiState {
            width: 1280.,
            height: 720.,
            window_x: Some(12.5),
            window_y: Some(-8.),
            window_display: Some("display-uuid".to_string()),
            window_maximized: true,
            theme: ThemePreference::Light,
        };
        // UNWRAP: the temporary path stays under the test directory for both calls.
        save_at(&path, &state).expect("saves state");
        // UNWRAP: the save call above writes the file the test reads back.
        assert_eq!(load_at(&path).expect("loads state"), state);
    }

    #[test]
    fn clamps_invalid_window_values() {
        let state = UiState {
            width: -5.,
            height: f32::NAN,
            window_x: Some(f32::INFINITY),
            window_display: Some(String::new()),
            ..UiState::default()
        }
        .normalized();
        assert!(state.width > 0.);
        assert!(state.height > 0.);
        assert_eq!(state.window_x, None);
        assert_eq!(state.window_display, None);
    }
}
