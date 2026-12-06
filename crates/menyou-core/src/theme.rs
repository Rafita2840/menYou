//! Themes (T29): small files that set the bar's look, so looks can be shared and
//! switched with one key. A theme sets `bar.background`, `bar.text` and
//! `bar.accent`; keys the config itself sets win over the theme's.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_yaml_ng::{Mapping, Value};

use crate::config::ConfigError;
use crate::look::{Accent, Background, Text};

/// A theme file, `themes/<name>.yaml` next to the config.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Theme {
    /// What is drawn behind the bar, as `bar.background`.
    pub background: Option<Background>,
    /// The colour of the bar's text, as `bar.text`.
    pub text: Option<Text>,
    /// The colour of the start button and the active app's line, as `bar.accent`.
    pub accent: Option<Accent>,
}

/// The themes MenYou ships, by name: `glass` is Windows' dark glass, `solid` is
/// Windows' accent colour, `light` is a white glass and `oled` is pure black.
pub const BUILT_IN: &[(&str, &str)] = &[
    (
        "glass",
        "background:\n  style: glass\n  color: '#1C1C1C'\ntext: auto\naccent: windows\n",
    ),
    (
        "solid",
        "background:\n  style: solid\n  color: windows\ntext: auto\naccent: windows\n",
    ),
    (
        "light",
        "background:\n  style: glass\n  color: '#F3F3F3'\n  opacity: 0.8\ntext: dark\naccent: windows\n",
    ),
    (
        "oled",
        "background:\n  style: solid\n  color: '#000000'\ntext: light\naccent: windows\n",
    ),
];

/// The text of the theme `name`: a built-in one, else what `load` finds for it.
pub fn text_of(name: &str, load: impl Fn(&str) -> Option<String>) -> Result<String, ConfigError> {
    if let Some((_, text)) = BUILT_IN.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)) {
        return Ok((*text).to_owned());
    }
    let valid = !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ' ' | '.'))
        && !name.starts_with('.');
    if !valid {
        return Err(ConfigError(format!("theme `{name}` is not a theme name")));
    }
    load(name).ok_or_else(|| {
        let built_in: Vec<&str> = BUILT_IN.iter().map(|(n, _)| *n).collect();
        ConfigError(format!(
            "theme `{name}` is neither built in ({}) nor a file themes/{name}.yaml",
            built_in.join(", ")
        ))
    })
}

/// Lays the theme in `theme` (a theme file's text) under the config in `config`
/// (a config file's text): every theme key the config's `bar` does not set is added.
pub fn merge(config: &str, theme: &str) -> Result<Value, ConfigError> {
    let theme_error = |e: serde_yaml_ng::Error| ConfigError(format!("theme: {e}"));
    // Checked typed first, so mistakes name the key.
    let _: Theme = if theme.trim().is_empty() {
        Theme::default()
    } else {
        serde_yaml_ng::from_str(theme).map_err(theme_error)?
    };
    let theme: Value = serde_yaml_ng::from_str(theme).map_err(theme_error)?;
    let mut root: Value =
        serde_yaml_ng::from_str(config).map_err(|e| ConfigError(e.to_string()))?;
    if root.is_null() {
        root = Value::Mapping(Mapping::new());
    }
    let Value::Mapping(theme) = theme else {
        return Ok(root);
    };
    let Value::Mapping(map) = &mut root else {
        return Err(ConfigError("the config is not a list of keys".into()));
    };
    let bar = map
        .entry(Value::from("bar"))
        .or_insert_with(|| Value::Mapping(Mapping::new()));
    if bar.is_null() {
        *bar = Value::Mapping(Mapping::new());
    }
    let Value::Mapping(bar) = bar else {
        return Err(ConfigError("bar is not a list of keys".into()));
    };
    for (key, value) in theme {
        match bar.get_mut(&key) {
            None => {
                bar.insert(key, value);
            }
            // Background keys merge one by one.
            Some(Value::Mapping(own)) => {
                if let Value::Mapping(from_theme) = value {
                    for (k, v) in from_theme {
                        own.entry(k).or_insert(v);
                    }
                }
            }
            Some(_) => {}
        }
    }
    Ok(root)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::look::{Rgb, Style};

    fn none(_: &str) -> Option<String> {
        None
    }

    #[test]
    fn built_in_themes_are_valid() {
        for (name, text) in BUILT_IN {
            let theme: Theme =
                serde_yaml_ng::from_str(text).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(theme.background.is_some(), "{name}");
        }
    }

    #[test]
    fn config_keys_win_over_the_theme() {
        let config = Config::from_yaml_themed(
            "theme: light\nbar:\n  background:\n    color: '#FFFFFF'\n  height: 40\n",
            none,
        )
        .unwrap();
        let b = &config.bar.background;
        // From the config.
        assert_eq!(b.color, Rgb(0xFFFFFF).into());
        assert_eq!(config.bar.height, 40);
        // From the theme.
        assert_eq!(b.style, Style::Glass);
        assert_eq!(b.opacity, Some(0.8));
        assert_eq!(config.bar.text, Text::Dark);
    }

    #[test]
    fn theme_files_are_found_by_name() {
        let load = |name: &str| {
            (name == "mine")
                .then(|| "background:\n  style: transparent\naccent: '#FF0000'\n".to_owned())
        };
        let config = Config::from_yaml_themed("theme: mine\n", load).unwrap();
        assert_eq!(config.bar.background.style, Style::Transparent);
        assert_eq!(config.bar.accent, Accent::Color(Rgb(0xFF0000)));
    }

    #[test]
    fn bad_themes_are_errors() {
        let missing = Config::from_yaml_themed("theme: nope\n", none).unwrap_err();
        assert!(
            missing.to_string().contains("themes/nope.yaml"),
            "{missing}"
        );
        assert!(Config::from_yaml_themed("theme: ../x\n", |_| Some(String::new())).is_err());
        let bad =
            Config::from_yaml_themed("theme: x\n", |_| Some("colour: red\n".into())).unwrap_err();
        assert!(bad.to_string().contains("colour"), "{bad}");
    }

    #[test]
    fn no_theme_is_the_plain_config() {
        let text = "bar:\n  height: 40\n";
        assert_eq!(
            Config::from_yaml_themed(text, none).unwrap(),
            Config::from_yaml(text).unwrap()
        );
    }
}
