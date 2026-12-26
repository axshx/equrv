use std::path::PathBuf;

use clap::{Parser, Subcommand, ValueEnum};

const AFTER_HELP: &str = "\
Themes: terminal, catppuccin, gruvbox, nord, tokyo-night, dracula
TUI: arrows/hjkl · p presets · s save · ? help · q quit";

#[derive(Parser, Debug)]
#[command(name = "equrv", version, about = "equrv — terminal equalizer for PipeWire", after_help = AFTER_HELP)]
pub struct Args {
    /// Run the PipeWire backend daemon
    #[arg(long)]
    pub daemon: bool,

    /// Colour theme for the TUI
    #[arg(long, default_value = "terminal")]
    pub theme: String,

    /// Custom JSON colour palette file for the TUI
    #[arg(long)]
    pub theme_file: Option<PathBuf>,

    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Set or adjust a single EQ band (1–10)
    Band {
        #[arg(value_parser = clap::value_parser!(u8).range(1..=10))]
        band: u8,
        action: BandAction,
        #[arg(allow_hyphen_values = true)]
        db: f64,
    },

    /// Set preamp gain (-24 to 0 dB)
    Preamp {
        #[command(subcommand)]
        action: PreampAction,
    },

    /// Change saved bypass state
    Bypass { action: BypassAction },

    /// List, load, or save presets
    Preset {
        #[command(subcommand)]
        action: PresetAction,
    },
}

#[derive(ValueEnum, Debug, Clone, Copy)]
pub enum BandAction {
    Set,
    Adjust,
}

#[derive(Subcommand, Debug)]
pub enum PreampAction {
    /// Set preamp gain in dB
    Set {
        #[arg(allow_hyphen_values = true)]
        db: f64,
    },
}

#[derive(ValueEnum, Debug, Clone, Copy)]
pub enum BypassAction {
    On,
    Off,
    Toggle,
}

#[derive(Subcommand, Debug)]
pub enum PresetAction {
    /// List built-in and saved presets
    List,
    /// Apply a preset to saved settings
    Load { name: String },
    /// Save current settings as a preset
    Save { name: String },
}
