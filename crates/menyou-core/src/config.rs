//! The config file (`%USERPROFILE%\.config\menyou\config.yaml`).
//!
//! Every key is documented in `docs/CONFIG.md`. A new key goes into these
//! types, the settings app and that doc in the same pull request.

use serde::{Deserialize, Serialize};

/// The whole config file. Missing keys take their defaults.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub bar: Bar,
}

/// The bar on each monitor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Bar {
    /// Screen edge the bar sits on.
    pub position: Edge,
    /// Height in pixels at 100% scaling.
    pub height: u32,
    /// Where the app icons line up.
    pub alignment: Alignment,
}

impl Default for Bar {
    fn default() -> Self {
        Self {
            position: Edge::Bottom,
            height: 48,
            alignment: Alignment::Center,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Edge {
    Bottom,
    Top,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Alignment {
    Left,
    Center,
}

impl Config {
    /// Parses a config file's text. An empty file gives the defaults.
    pub fn from_yaml(text: &str) -> Result<Self, serde_yaml_ng::Error> {
        if text.trim().is_empty() {
            return Ok(Self::default());
        }
        serde_yaml_ng::from_str(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_file_gives_defaults() {
        assert_eq!(Config::from_yaml("").unwrap(), Config::default());
    }

    #[test]
    fn partial_file_keeps_other_defaults() {
        let config = Config::from_yaml("bar:\n  position: top\n").unwrap();
        assert_eq!(config.bar.position, Edge::Top);
        assert_eq!(config.bar.height, 48);
        assert_eq!(config.bar.alignment, Alignment::Center);
    }

    #[test]
    fn unknown_key_is_an_error() {
        assert!(Config::from_yaml("bar:\n  colour: red\n").is_err());
    }
}
