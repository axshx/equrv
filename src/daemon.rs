use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use anyhow::Result;

use crate::pipewire::PipeWire;
use crate::settings::{self, Settings};

static STOP: AtomicBool = AtomicBool::new(false);

pub fn run() -> Result<()> {
    ctrlc::set_handler(|| STOP.store(true, Ordering::Relaxed))?;

    while !STOP.load(Ordering::Relaxed) {
        let Err(err) = run_session() else {
            break;
        };
        if STOP.load(Ordering::Relaxed) {
            break;
        }
        eprintln!("{err:#}; retrying in 1s");
        std::thread::sleep(Duration::from_secs(1));
    }
    Ok(())
}

// keeps the PipeWire EQ in sync with state.json until PipeWire disconnects or Ctrl+C
fn run_session() -> Result<()> {
    let mut pw = PipeWire::connect()?;
    let (mut gains, mut preamp) = controls(&settings::read()?);
    pw.start_filter(gains, preamp)?;
    println!("EQurv ready. Audio for your default output now goes through it.");

    let mut next_check = Instant::now();
    while !STOP.load(Ordering::Relaxed) {
        pw.pump(10)?;

        // poll state.json every 25ms so we don't hit disk on every 10ms PipeWire tick
        if Instant::now() < next_check {
            continue;
        }
        next_check = Instant::now() + Duration::from_millis(25);

        let Ok(current) = settings::read() else {
            continue;
        };
        let (new_gains, new_preamp) = controls(&current);
        if new_gains != gains || new_preamp != preamp {
            pw.set_controls(new_gains, new_preamp)?;
            gains = new_gains;
            preamp = new_preamp;
        }
    }
    Ok(())
}

// turns saved settings into live filter values: dB gains and a linear preamp multiplier
fn controls(s: &Settings) -> ([f64; 10], f64) {
    if s.bypass {
        return ([0.0; 10], 1.0);
    }
    (s.gains_db, 10.0_f64.powf(s.preamp_db / 20.0))
}
