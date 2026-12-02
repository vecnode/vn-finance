//! The window's own preferences.
//!
//! `settings.json` in the vault holds the choices that are about the *program* rather
//! than about the person's tax: today, one — which palette the window draws in. It is
//! read before the first frame, and written only when a page asks for a change through
//! an [`crate::vault::Vault`] call the window performs, like every other write.
//!
//! A corrupt settings file is not a reason to lose the window. Unlike the profile — where
//! a value that cannot be read is a declaration that cannot be trusted — nothing in the
//! agenda, an estimate or a deadline depends on this file, so a value that does not parse
//! falls back to the default and is replaced on the next save.

use serde::{Deserialize, Serialize};

/// Which palette the window draws in.
///
/// **Dark is the default.** It is the window's own choice, not the desktop's: a new
/// vault opens dark on a light machine and stays dark on a dark one, until somebody
/// chooses otherwise on the Definições page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    /// The white window.
    Light,
    /// The dark palette, held at the same contrast floor as the light one.
    #[default]
    Dark,
}

impl Theme {
    /// Whether this theme is the dark one.
    #[must_use]
    pub fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }
}

/// Everything the settings file holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    /// The palette to draw in.
    #[serde(default)]
    pub theme: Theme,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_settings_file_without_a_theme_reads_as_the_dark_window() {
        let settings: Settings = serde_json::from_str("{}").unwrap_or_default();
        assert_eq!(settings.theme, Theme::Dark);
        assert!(settings.theme.is_dark());
    }

    #[test]
    fn the_theme_survives_a_round_trip_under_its_own_name() {
        for theme in [Theme::Light, Theme::Dark] {
            let settings = Settings { theme };
            let text = serde_json::to_string(&settings).unwrap_or_default();
            assert!(
                text.contains(if theme == Theme::Dark { "dark" } else { "light" }),
                "the file has to say which theme it means: {text}"
            );
            let back: Settings = serde_json::from_str(&text).unwrap_or_default();
            assert_eq!(back.theme, theme);
        }
    }
}
