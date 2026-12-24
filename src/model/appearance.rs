//! Visual preferences. They never affect controls or connections.
use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Palette {
    #[default]
    Vrcq,
    Neon,
    Classic,
    Catppuccin,
    Everforest,
    Gruvbox,
    Kanagawa,
    RosePine,
    Solarized,
    TokyoNight,
    Mono,
    HighContrast,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    #[default]
    Default,
    Sharp,
    Round,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Effect {
    #[default]
    None,
    LiquidGlass,
    Glass,
    Mica,
    Transparent,
    Wave,
    Crt,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Appearance {
    pub theme: ThemeMode,
    /// Saved as `colors` by earlier versions.
    #[serde(alias = "colors")]
    pub palette: Palette,
    /// `#rrggbb`, or `gaming` to cycle through the hues. An empty value follows
    /// the selected palette in both light and dark modes.
    pub accent: String,
    pub style: Style,
    pub effects: Effect,
}

impl Appearance {
    pub fn set(&mut self, key: &str, value: &Value) -> Res<()> {
        match key {
            "theme" => {
                self.theme = serde_json::from_value(value.clone()).map_err(|_| "Unknown theme")?
            }
            "palette" => {
                self.palette =
                    serde_json::from_value(value.clone()).map_err(|_| "Unknown palette")?
            }
            "accent" => {
                self.accent = value
                    .as_str()
                    .ok_or("Expected a color")?
                    .to_ascii_lowercase()
            }
            "style" => {
                self.style = serde_json::from_value(value.clone()).map_err(|_| "Unknown style")?
            }
            "effects" => {
                self.effects =
                    serde_json::from_value(value.clone()).map_err(|_| "Unknown effect")?
            }
            _ => return Err("Unknown appearance setting".into()),
        }
        Ok(())
    }
}
