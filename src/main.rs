mod commands;
mod daemon;
mod pipewire;
mod settings;
mod theme;
mod tui;

use std::process::ExitCode;

use anyhow::{Result, bail};
use clap::Parser;

use commands::{Args, BandAction, BypassAction, Command, PreampAction, PresetAction};

fn main() -> ExitCode {
    match run(Args::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("equrv: {err:#}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: Args) -> Result<()> {
    if args.daemon {
        if args.command.is_some() {
            bail!("usage: equrv --daemon");
        }
        return daemon::run();
    }

    match args.command {
        None => {
            let palette = theme::load_theme(&args.theme, args.theme_file.as_deref())?;
            tui::run(palette)
        }
        Some(Command::Band { band, action, db }) => run_band(band, action, db),
        Some(Command::Preamp { action }) => run_preamp(action),
        Some(Command::Bypass { action }) => run_bypass(action),
        Some(Command::Preset { action }) => run_preset(action),
    }
}

fn run_band(band: u8, action: BandAction, db: f64) -> Result<()> {
    let mut current = settings::read()?;
    let index = usize::from(band - 1);
    match action {
        BandAction::Set => {
            if !(-12.0..=12.0).contains(&db) {
                bail!("band gain must be between -12 and 12 dB");
            }
            current.gains_db[index] = db;
        }
        BandAction::Adjust => {
            if !db.is_finite() {
                bail!("invalid gain {db}");
            }
            current.adjust(index, db);
        }
    }
    settings::write(&current)
}

fn run_preamp(action: PreampAction) -> Result<()> {
    let PreampAction::Set { db } = action;
    if !(-24.0..=0.0).contains(&db) {
        bail!("preamp must be between -24 and 0 dB");
    }
    let mut current = settings::read()?;
    current.preamp_db = db;
    settings::write(&current)
}

fn run_bypass(action: BypassAction) -> Result<()> {
    let mut current = settings::read()?;
    current.bypass = match action {
        BypassAction::On => true,
        BypassAction::Off => false,
        BypassAction::Toggle => !current.bypass,
    };
    settings::write(&current)
}

fn run_preset(action: PresetAction) -> Result<()> {
    let mut current = settings::read()?;
    match action {
        PresetAction::List => {
            for name in current.preset_names() {
                println!("{name}");
            }
            return Ok(());
        }
        PresetAction::Load { name } => current.load_preset(&name)?,
        PresetAction::Save { name } => current.save_preset(&name)?,
    }
    settings::write(&current)
}
