use std::fs;
use std::path::Path;

use anyhow::{Result, bail};
use ratatui::style::Color;
use serde::Deserialize;

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub accent: Color,
    pub muted: Color,
    pub track: Color,
}

#[derive(Deserialize)]
struct RawPalette {
    accent: Option<String>,
    muted: Option<String>,
    track: Option<String>,
}

pub fn load_theme(name: &str, file: Option<&Path>) -> Result<Palette> {
    let mut palette = match name {
        "terminal" => Palette { accent: Color::Indexed(5), muted: Color::Indexed(8), track: Color::Indexed(8) },
        "catppuccin" => Palette {
            accent: Color::Rgb(0xcb, 0xa6, 0xf7),
            muted: Color::Rgb(0x93, 0x99, 0xb2),
            track: Color::Rgb(0x45, 0x47, 0x5a),
        },
        "gruvbox" => Palette {
            accent: Color::Rgb(0xd8, 0xa6, 0x57),
            muted: Color::Rgb(0xa8, 0x99, 0x84),
            track: Color::Rgb(0x50, 0x49, 0x45),
        },
        "nord" => Palette {
            accent: Color::Rgb(0x88, 0xc0, 0xd0),
            muted: Color::Rgb(0x81, 0xa1, 0xc1),
            track: Color::Rgb(0x4c, 0x56, 0x6a),
        },
        "tokyo-night" => Palette {
            accent: Color::Rgb(0xbb, 0x9a, 0xf7),
            muted: Color::Rgb(0x9a, 0xa5, 0xce),
            track: Color::Rgb(0x41, 0x48, 0x68),
        },
        "dracula" => Palette {
            accent: Color::Rgb(0xbd, 0x93, 0xf9),
            muted: Color::Rgb(0xa3, 0xa6, 0xbf),
            track: Color::Rgb(0x44, 0x47, 0x5a),
        },
        _ => bail!("unknown theme {name:?}"),
    };

    if let Some(path) = file {
        let overrides: RawPalette = serde_json::from_str(&fs::read_to_string(path)?)?;
        if let Some(c) = overrides.accent {
            palette.accent = parse_color(&c)?;
        }
        if let Some(c) = overrides.muted {
            palette.muted = parse_color(&c)?;
        }
        if let Some(c) = overrides.track {
            palette.track = parse_color(&c)?;
        }
    }

    Ok(palette)
}

fn parse_color(value: &str) -> Result<Color> {
    if let Some(hex) = value.strip_prefix('#')
        && hex.len() == 6
        && hex.is_ascii()
        && let (Ok(r), Ok(g), Ok(b)) =
            (u8::from_str_radix(&hex[0..2], 16), u8::from_str_radix(&hex[2..4], 16), u8::from_str_radix(&hex[4..6], 16))
    {
        return Ok(Color::Rgb(r, g, b));
    }
    if let Ok(index) = value.parse::<u8>() {
        return Ok(Color::Indexed(index));
    }
    bail!("theme colours must be ANSI indexes (0–255) or #rrggbb");
}
