use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Settings {
    pub gains_db: [f64; 10],
    pub preamp_db: f64,
    pub bypass: bool,
    pub preset: String,
    pub presets: Vec<Preset>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Preset {
    pub name: String,
    pub gains_db: [f64; 10],
    pub preamp_db: f64,
}

pub fn path() -> PathBuf {
    let base = match std::env::var("XDG_STATE_HOME") {
        Ok(dir) if !dir.is_empty() => PathBuf::from(dir),
        _ => PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".local/state"),
    };
    base.join("equrv").join("state.json")
}

pub fn read() -> Result<Settings> {
    let file = path();
    if !file.exists() {
        return Ok(Settings::flat());
    }
    let text = fs::read_to_string(&file)?;
    serde_json::from_str(&text).with_context(|| format!("read {}", file.display()))
}

pub fn write(settings: &Settings) -> Result<()> {
    let file = path();
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    let json = serde_json::to_string_pretty(settings)?;
    fs::write(&file, format!("{json}\n"))?;
    Ok(())
}

impl Settings {
    pub fn flat() -> Self {
        Self { gains_db: [0.0; 10], preamp_db: 0.0, bypass: false, preset: "flat".into(), presets: Vec::new() }
    }

    pub fn adjust(&mut self, band: usize, delta: f64) {
        let clamped = (self.gains_db[band] + delta).clamp(-12.0, 12.0);
        // avoid binary float drift after repeated 0.1 dB steps
        self.gains_db[band] = (clamped * 10.0).round() / 10.0;
    }

    pub fn adjust_preamp(&mut self, delta: f64) {
        let clamped = (self.preamp_db + delta).clamp(-24.0, 0.0);
        self.preamp_db = (clamped * 10.0).round() / 10.0;
    }

    pub fn reset_flat(&mut self) {
        self.gains_db = [0.0; 10];
        self.preamp_db = 0.0;
        self.preset = "flat".into();
    }

    pub fn preset_names(&self) -> Vec<&str> {
        BUILTIN_PRESETS.iter().map(|(name, _)| *name).chain(self.presets.iter().map(|p| p.name.as_str())).collect()
    }

    pub fn load_preset(&mut self, name: &str) -> Result<()> {
        if let Some((preset_name, gains)) = BUILTIN_PRESETS.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)) {
            self.gains_db = *gains;
            self.preamp_db = 0.0;
            self.preset = (*preset_name).to_string();
            return Ok(());
        }
        if let Some(p) = self.presets.iter().find(|p| p.name.eq_ignore_ascii_case(name)) {
            self.gains_db = p.gains_db;
            self.preamp_db = p.preamp_db;
            self.preset = p.name.clone();
            return Ok(());
        }
        bail!("unknown preset {name:?}");
    }

    pub fn save_preset(&mut self, name: &str) -> Result<()> {
        let name = name.trim();
        if name.is_empty() {
            bail!("preset name cannot be empty");
        }
        if BUILTIN_PRESETS.iter().any(|(n, _)| n.eq_ignore_ascii_case(name)) {
            bail!("{name:?} is a built-in preset; choose a new name");
        }

        let preset = Preset { name: name.to_string(), gains_db: self.gains_db, preamp_db: self.preamp_db };
        self.preset = name.to_string();

        if let Some(existing) = self.presets.iter_mut().find(|p| p.name.eq_ignore_ascii_case(name)) {
            *existing = preset;
        } else {
            self.presets.push(preset);
        }
        Ok(())
    }

    pub fn is_modified(&self) -> bool {
        if let Some((_, gains)) = BUILTIN_PRESETS.iter().find(|(n, _)| n.eq_ignore_ascii_case(&self.preset)) {
            return *gains != self.gains_db || self.preamp_db != 0.0;
        }
        match self.presets.iter().find(|p| p.name.eq_ignore_ascii_case(&self.preset)) {
            Some(p) => p.gains_db != self.gains_db || p.preamp_db != self.preamp_db,
            None => true,
        }
    }
}

// from Hapibits' 10-band presets (CC BY 4.0):
// https://hapibits.com/echo/learn/best-10-band-equalizer-presets
// each curve averages to ~0 dB so switching presets changes tone, not volume
const BUILTIN_PRESETS: &[(&str, [f64; 10])] = &[
    ("flat", [0.0; 10]),
    ("normal", [1.38, 1.03, -0.12, -0.68, -0.92, -0.92, -0.92, -0.71, 0.43, 1.42]),
    ("classical", [1.33, 1.61, 0.79, -0.35, -0.91, -1.27, -1.65, -2.27, 0.85, 1.85]),
    ("dance", [1.41, 3.15, 1.48, -0.79, -2.29, -2.79, -1.79, 0.21, 1.21, 0.21]),
    ("heavy metal", [0.93, 2.69, 1.57, -1.27, -3.82, -2.85, -0.02, 2.3, 0.73, -0.27]),
    ("hip hop", [2.31, 2.98, 1.12, -1.01, -2.15, -2.65, -1.65, -0.15, 0.85, 0.35]),
    ("jazz", [0.24, 1.77, 2.15, 1.47, 0.33, -0.95, -2.25, -1.75, -0.25, -0.75]),
    ("pop", [-0.4, 1.51, 0.98, -0.91, -2.41, -1.58, 0.59, 1.84, 0.81, -0.41]),
    ("rock", [0.73, 2.49, 1.4, -0.87, -2.94, -2.96, -0.96, 1.54, 1.54, 0.04]),
    ("acoustic", [-1.55, 0.9, 1.75, -0.14, -3.07, -2.31, -0.14, 1.86, 1.86, 0.86]),
    ("vocal boost", [-3.55, -2.92, -2.15, -1.21, 0.15, 2.55, 3.55, 2.49, 1.05, 0.05]),
    ("bass boost", [2.54, 4.45, 3.12, -0.01, -1.46, -1.73, -1.73, -1.73, -1.73, -1.73]),
    ("treble boost", [-1.45, -1.45, -1.45, -1.45, -1.45, -0.95, 0.05, 2.05, 4.05, 2.05]),
    ("deep house", [2.92, 3.6, 1.73, -0.52, -2.04, -2.54, -1.54, -0.04, -0.04, -1.54]),
    ("edm", [2.08, 3.2, 1.24, -1.72, -2.72, -2.22, -0.72, 0.28, 0.78, -0.22]),
    ("r&b", [1.46, 2.64, 1.26, -0.63, -2.33, -2.79, -1.23, 0.37, 0.87, 0.37]),
    ("dream", [4.74, 5.27, 3.74, 2.04, 0.48, -0.66, -2.16, -3.66, -4.66, -5.16]),
    ("podcast", [-4.51, -2.69, -0.8, -0.63, -0.32, 1.75, 3.45, 3.68, 0.54, -0.46]),
    ("reggae", [2.02, 3.45, 1.87, -0.78, -2.38, -2.65, -1.09, 0.52, 0.02, -0.98]),
    ("country", [-2.11, 0.05, 1.2, 0.29, -1.53, -1.51, 0.74, 2.0, 0.87, 0.0]),
    ("k-pop", [0.78, 2.21, 0.67, -1.22, -2.62, -2.89, -0.28, 1.78, 1.28, 0.28]),
];
