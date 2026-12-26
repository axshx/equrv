use std::ffi::{CStr, CString, c_char, c_float, c_int};
use std::time::{Duration, Instant};

use anyhow::{Result, bail};
use serde_json::json;

const FREQUENCIES: [f64; 10] = [31.0, 63.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0];

pub struct PipeWire {
    ptr: *mut EqBackend,
}

impl PipeWire {
    pub fn connect() -> Result<Self> {
        let ptr = unsafe { eq_open() };
        if ptr.is_null() {
            bail!("connect to PipeWire: ensure PipeWire is running");
        }
        Ok(Self { ptr })
    }

    pub fn pump(&mut self, timeout_ms: i32) -> Result<()> {
        let res = unsafe { eq_iterate(self.ptr, timeout_ms as c_int) };
        if res < 0 {
            bail!("PipeWire: {}", self.last_error());
        }
        Ok(())
    }

    pub fn start_filter(&mut self, gains: [f64; 10], preamp: f64) -> Result<()> {
        let args = CString::new(filter_config(gains, preamp))?;
        let res = unsafe { eq_load(self.ptr, args.as_ptr()) };
        if res < 0 {
            bail!("load EQ filter: {}", self.last_error());
        }

        let deadline = Instant::now() + Duration::from_secs(3);
        while unsafe { eq_ready(self.ptr) } == 0 {
            if Instant::now() > deadline {
                bail!("timed out waiting for EQ sink");
            }
            self.pump(10)?;
        }
        self.set_controls(gains, preamp)
    }

    pub fn set_controls(&mut self, gains: [f64; 10], preamp: f64) -> Result<()> {
        let cgains: [c_float; 10] = gains.map(|g| g as c_float);
        let res = unsafe { eq_apply(self.ptr, cgains.as_ptr(), preamp as c_float) };
        if res < 0 {
            bail!("set EQ controls: PipeWire error {res}");
        }
        Ok(())
    }

    fn last_error(&self) -> String {
        let ptr = unsafe { eq_error(self.ptr) };
        if ptr.is_null() {
            return "unknown error".to_string();
        }
        unsafe { CStr::from_ptr(ptr) }.to_string_lossy().into_owned()
    }
}

impl Drop for PipeWire {
    fn drop(&mut self) {
        unsafe { eq_close(self.ptr) };
    }
}

// builds the filter-chain module arguments: a preamp followed by ten peaking
// filters in series. the graph is mono; PipeWire runs one copy per channel
fn filter_config(gains: [f64; 10], preamp: f64) -> String {
    let mut nodes = vec![json!({
        "type": "builtin",
        "name": "preamp",
        "label": "linear",
        "control": { "Mult": preamp, "Add": 0.0 },
    })];
    let mut links = Vec::new();
    let mut previous = "preamp".to_string();

    for (i, freq) in FREQUENCIES.iter().enumerate() {
        let name = format!("band{i}");
        // Q of sqrt(2) gives each band a width of one octave
        nodes.push(json!({
            "type": "builtin",
            "name": name,
            "label": "bq_peaking",
            "control": { "Freq": freq, "Q": std::f64::consts::SQRT_2, "Gain": gains[i] },
        }));
        links.push(json!({
            "output": format!("{previous}:Out"),
            "input": format!("{name}:In"),
        }));
        previous = name;
    }

    let config = json!({
        "node.description": "EQurv",
        "media.name": "EQurv",
        "audio.channels": 2,
        "audio.position": ["FL", "FR"],
        "filter.graph": { "nodes": nodes, "links": links },
        // WirePlumber smart filter: real output stays default and routes through this sink first
        "capture.props": {
            "node.name": "equrv.input",
            "node.description": "EQurv",
            "media.class": "Audio/Sink",
            "node.virtual": true,
            "priority.session": 0,
            "filter.smart": true,
            "filter.smart.name": "equrv",
            // only the real output's volume should apply
            "channelmix.lock-volumes": true,
        },
        "playback.props": {
            "node.name": "equrv.output",
            "node.passive": true,
            "stream.dont-remix": true,
        },
    });
    config.to_string()
}

#[repr(C)]
struct EqBackend {
    _private: [u8; 0],
}

unsafe extern "C" {
    fn eq_open() -> *mut EqBackend;
    fn eq_close(b: *mut EqBackend);
    fn eq_iterate(b: *mut EqBackend, timeout_ms: c_int) -> c_int;
    fn eq_load(b: *mut EqBackend, args: *const c_char) -> c_int;
    fn eq_ready(b: *mut EqBackend) -> c_int;
    fn eq_apply(b: *mut EqBackend, gains: *const c_float, preamp: c_float) -> c_int;
    fn eq_error(b: *mut EqBackend) -> *const c_char;
}
