//! How the bar looks: its background style and colours, and whether its text is
//! light or dark (T23).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// A colour written `#RRGGBB` in the config, held as `0xRRGGBB`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Rgb(pub u32);

impl JsonSchema for Rgb {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Rgb".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "type": "string",
            "pattern": "^#[0-9A-Fa-f]{6}$",
            "description": "A colour, #RRGGBB."
        })
    }
}

impl TryFrom<String> for Rgb {
    type Error = String;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        let hex = text.trim().strip_prefix('#').unwrap_or_default();
        if hex.len() == 6
            && hex.bytes().all(|b| b.is_ascii_hexdigit())
            && let Ok(value) = u32::from_str_radix(hex, 16)
        {
            return Ok(Self(value));
        }
        Err(format!(
            "`{text}` is not a colour; write it as #RRGGBB, such as #1C1C1C"
        ))
    }
}

impl From<Rgb> for String {
    fn from(color: Rgb) -> Self {
        format!("#{:06X}", color.0)
    }
}

impl Rgb {
    /// Relative luminance from 0 (black) to 1 (white), as WCAG defines it.
    pub fn luminance(self) -> f32 {
        let channel = |shift: u32| {
            let c = ((self.0 >> shift) & 0xFF) as f32 / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
    }
}

/// A colour that can follow Windows' accent: `windows`, or `#RRGGBB`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum Paint {
    /// Windows' accent colour (Personalization > Colors).
    #[default]
    Windows,
    Color(Rgb),
}

/// The accent colour (`bar.accent`).
pub type Accent = Paint;

impl From<Rgb> for Paint {
    fn from(rgb: Rgb) -> Self {
        Self::Color(rgb)
    }
}

impl TryFrom<String> for Paint {
    type Error = String;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        if text.trim().eq_ignore_ascii_case("windows") {
            return Ok(Self::Windows);
        }
        Rgb::try_from(text)
            .map(Self::Color)
            .map_err(|e| format!("{e}, or `windows`"))
    }
}

impl From<Paint> for String {
    fn from(paint: Paint) -> Self {
        match paint {
            Paint::Windows => "windows".to_owned(),
            Paint::Color(rgb) => rgb.into(),
        }
    }
}

impl JsonSchema for Paint {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Paint".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "type": "string",
            "pattern": "^(windows|#[0-9A-Fa-f]{6})$",
            "description": "`windows` for Windows' accent colour, or #RRGGBB."
        })
    }
}

impl Paint {
    /// The colour as `0xRRGGBB`, given Windows' accent.
    pub fn rgb(self, windows: u32) -> u32 {
        match self {
            Self::Windows => windows,
            Self::Color(rgb) => rgb.0,
        }
    }

    /// This colour with `windows` (Windows' accent, `0xRRGGBB`) put in.
    pub fn resolve(self, windows: u32) -> Rgb {
        Rgb(self.rgb(windows))
    }
}

/// What is drawn behind the bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    /// Blurred desktop under `color` (Windows' transparency effects must be on).
    #[default]
    Glass,
    /// `color` alone.
    Solid,
    /// From `color` to `gradient_to`.
    Gradient,
    /// Nothing: the wallpaper and windows show through.
    Transparent,
}

/// Which way a gradient runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    /// Left to right.
    #[default]
    Horizontal,
    /// Top to bottom.
    Vertical,
}

/// The colour of the bar's text and glyphs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Text {
    /// Light or dark, whichever reads better on the background.
    #[default]
    Auto,
    Light,
    Dark,
}

/// The bar's background.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Background {
    /// glass, solid, gradient or transparent.
    pub style: Style,
    /// The tint over the glass, the solid colour, or the gradient's first colour.
    /// `windows` follows Windows' accent colour.
    pub color: Paint,
    /// How much of the colours shows, 0 to 1. Default 0.72 for glass, 1 otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0, max = 1.0))]
    pub opacity: Option<f32>,
    /// The gradient's last colour.
    pub gradient_to: Paint,
    /// More gradient colours, between `color` and `gradient_to`, evenly spaced.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub gradient_stops: Vec<Paint>,
    /// Which way the gradient runs.
    pub direction: Direction,
}

/// Windows 11's dark taskbar grey.
pub const DEFAULT_COLOR: Rgb = Rgb(0x1C1C1C);
/// How much of the tint shows over the glass by default.
pub const GLASS_OPACITY: f32 = 0.72;

impl Default for Background {
    fn default() -> Self {
        Self {
            style: Style::Glass,
            color: Paint::Color(DEFAULT_COLOR),
            opacity: None,
            gradient_to: Paint::Color(Rgb(0x2B2B40)),
            gradient_stops: Vec::new(),
            direction: Direction::Horizontal,
        }
    }
}

impl Background {
    /// The opacity in use: the configured one, or the style's default.
    pub fn opacity(&self) -> f32 {
        self.opacity
            .unwrap_or(match self.style {
                Style::Glass => GLASS_OPACITY,
                _ => 1.0,
            })
            .clamp(0.0, 1.0)
    }

    /// Every gradient colour in order: `color`, the stops, then `gradient_to`.
    pub fn gradient(&self) -> Vec<Paint> {
        let mut colors = Vec::with_capacity(self.gradient_stops.len() + 2);
        colors.push(self.color);
        colors.extend(&self.gradient_stops);
        colors.push(self.gradient_to);
        colors
    }

    /// Whether light text reads better than dark on this background. `glass_on` is
    /// whether Windows' transparency effects are on; `windows` is Windows' accent.
    pub fn wants_light_text(&self, glass_on: bool, windows: u32) -> bool {
        let lum = |paint: Paint| paint.resolve(windows).luminance();
        let lum = match self.style {
            // The wallpaper could be anything; light text with a shadow is safest.
            Style::Transparent => return true,
            // Without transparency effects the tint is drawn opaque.
            Style::Glass if !glass_on => lum(self.color),
            // Mostly glass shows through, and Windows' glass is dark in dark mode.
            Style::Glass | Style::Solid if self.opacity() < 0.5 => return true,
            Style::Glass | Style::Solid => lum(self.color),
            Style::Gradient => {
                let colors = self.gradient();
                colors.iter().map(|c| lum(*c)).sum::<f32>() / colors.len() as f32
            }
        };
        // Where black and white text have the same contrast ratio.
        lum < 0.179
    }
}

/// Light text on a dark bar, or dark text on a light one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Light,
    Dark,
}

/// The text tone for a background and a `bar.text` setting. `windows` is Windows'
/// accent colour.
pub fn tone(text: Text, background: &Background, glass_on: bool, windows: u32) -> Tone {
    match text {
        Text::Light => Tone::Light,
        Text::Dark => Tone::Dark,
        Text::Auto if background.wants_light_text(glass_on, windows) => Tone::Light,
        Text::Auto => Tone::Dark,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_parse_and_print() {
        assert_eq!(Rgb::try_from("#1c1C1c".to_owned()), Ok(Rgb(0x1C1C1C)));
        assert_eq!(String::from(Rgb(0x0078D4)), "#0078D4");
        for bad in ["1C1C1C", "#1C1C1", "#GGGGGG", "#1C1C1C1C", "", "#+1C1C1"] {
            assert!(Rgb::try_from(bad.to_owned()).is_err(), "{bad}");
        }
    }

    #[test]
    fn accents_parse_and_print() {
        assert_eq!(Accent::try_from("Windows".to_owned()), Ok(Accent::Windows));
        assert_eq!(
            Accent::try_from("#00ff00".to_owned()),
            Ok(Accent::Color(Rgb(0x00FF00)))
        );
        assert!(Accent::try_from("blue".to_owned()).is_err());
        assert_eq!(String::from(Accent::Color(Rgb(1))), "#000001");
        assert_eq!(Accent::Color(Rgb(5)).rgb(9), 5);
        assert_eq!(Accent::Windows.rgb(9), 9);
    }

    #[test]
    fn luminance_ends() {
        assert!(Rgb(0x000000).luminance() < 0.001);
        assert!(Rgb(0xFFFFFF).luminance() > 0.999);
    }

    #[test]
    fn opacity_defaults_by_style() {
        let mut b = Background::default();
        assert_eq!(b.opacity(), GLASS_OPACITY);
        b.style = Style::Solid;
        assert_eq!(b.opacity(), 1.0);
        b.opacity = Some(0.3);
        assert_eq!(b.opacity(), 0.3);
    }

    #[test]
    fn text_tone_follows_the_background() {
        let dark = Background::default();
        assert_eq!(tone(Text::Auto, &dark, true, 0x0078D4), Tone::Light);
        let white = Background {
            style: Style::Solid,
            color: Rgb(0xF3F3F3).into(),
            ..Background::default()
        };
        assert_eq!(tone(Text::Auto, &white, true, 0x0078D4), Tone::Dark);
        assert_eq!(tone(Text::Light, &white, true, 0x0078D4), Tone::Light);
        // Light glass tint: dark text, whether or not the glass shows.
        let light_glass = Background {
            color: Rgb(0xF3F3F3).into(),
            opacity: Some(0.8),
            ..Background::default()
        };
        assert_eq!(tone(Text::Auto, &light_glass, true, 0x0078D4), Tone::Dark);
        assert_eq!(tone(Text::Auto, &light_glass, false, 0x0078D4), Tone::Dark);
        // A faint tint lets the dark glass through.
        let faint = Background {
            opacity: Some(0.2),
            ..light_glass.clone()
        };
        assert_eq!(tone(Text::Auto, &faint, true, 0x0078D4), Tone::Light);
        let clear = Background {
            style: Style::Transparent,
            color: Rgb(0xFFFFFF).into(),
            ..Background::default()
        };
        assert_eq!(tone(Text::Auto, &clear, true, 0x0078D4), Tone::Light);
        let gradient = Background {
            style: Style::Gradient,
            color: Rgb(0xFFFFFF).into(),
            gradient_to: Rgb(0xDDDDDD).into(),
            ..Background::default()
        };
        assert_eq!(tone(Text::Auto, &gradient, true, 0x0078D4), Tone::Dark);
        let darker = Background {
            color: Rgb(0).into(),
            gradient_stops: vec![Rgb(0).into(); 3],
            gradient_to: Rgb(0x808080).into(),
            ..gradient.clone()
        };
        assert_eq!(tone(Text::Auto, &darker, true, 0x0078D4), Tone::Light);
        assert_eq!(darker.gradient().len(), 5);
        assert_eq!(
            gradient.gradient(),
            [Rgb(0xFFFFFF).into(), Rgb(0xDDDDDD).into()]
        );
        // A background in Windows' accent takes its tone from that accent.
        let accent = Background {
            style: Style::Solid,
            color: Paint::Windows,
            ..Background::default()
        };
        assert_eq!(tone(Text::Auto, &accent, true, 0x003E92), Tone::Light);
        assert_eq!(tone(Text::Auto, &accent, true, 0xFFD700), Tone::Dark);
    }

    #[test]
    fn background_colours_can_follow_windows() {
        let b: Background = serde_yaml_ng::from_str("style: solid\ncolor: windows\n").unwrap();
        assert_eq!(b.color, Paint::Windows);
        assert_eq!(b.color.resolve(0x112233), Rgb(0x112233));
    }
}
