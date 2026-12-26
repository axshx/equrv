use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

struct ChildGuard(Child);

impl Drop for ChildGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

const PIPEWIRE_CONF: &str = r#"context.properties = {
    core.daemon = true
    core.name = pipewire-equrv-test
    default.clock.rate = 48000
    default.clock.quantum = 256
    support.dbus = false
}
context.spa-libs = {
    audio.convert.* = audioconvert/libspa-audioconvert
    support.* = support/libspa-support
}
context.modules = [
    { name = libpipewire-module-protocol-native }
    { name = libpipewire-module-access args = { access.force = unrestricted } }
    { name = libpipewire-module-metadata }
    { name = libpipewire-module-spa-node-factory }
    { name = libpipewire-module-client-node }
    { name = libpipewire-module-adapter }
    { name = libpipewire-module-link-factory }
]
context.objects = [
    { factory = spa-node-factory args = {
        factory.name = support.node.driver
        node.name = Dummy-Driver
        priority.driver = 20000
        node.group = pipewire.dummy
    } }
    { factory = adapter args = {
        factory.name = support.null-audio-sink
        node.name = equrv-test-output
        node.description = "EQurv test output"
        media.class = Audio/Sink
        node.virtual = false
        audio.position = [ FL FR ]
    } }
]
"#;

// opt-in: launches a private PipeWire server with a dummy output and never touches desktop audio
#[test]
fn pipewire_daemon_applies_live_controls() {
    if std::env::var("EQURV_INTEGRATION").as_deref() != Ok("1") {
        eprintln!("skipping: set EQURV_INTEGRATION=1 to exercise a private PipeWire server");
        return;
    }

    let dir = tempfile::tempdir().unwrap();
    let conf_path = dir.path().join("pipewire.conf");
    fs::write(&conf_path, PIPEWIRE_CONF).unwrap();

    let _server = ChildGuard(
        Command::new("pipewire")
            .args(["-c", conf_path.to_str().unwrap()])
            .env("PIPEWIRE_RUNTIME_DIR", dir.path())
            .env("XDG_RUNTIME_DIR", dir.path())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("failed to start private pipewire server"),
    );

    wait_until(Duration::from_secs(3), || dir.path().join("pipewire-equrv-test").exists())
        .expect("private pipewire server did not start");

    let _daemon = ChildGuard(
        Command::new(env!("CARGO_BIN_EXE_equrv"))
            .arg("--daemon")
            .env("PIPEWIRE_RUNTIME_DIR", dir.path())
            .env("XDG_RUNTIME_DIR", dir.path())
            .env("XDG_STATE_HOME", dir.path())
            .env("PIPEWIRE_REMOTE", "pipewire-equrv-test")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("failed to start equrv daemon"),
    );

    wait_until(Duration::from_secs(5), || dump_equrv_params(dir.path()).is_some())
        .expect("equrv daemon did not register PipeWire sink");

    assert!(run_cli(dir.path(), &["band", "1", "set", "2"]).status.success());
    assert!(run_cli(dir.path(), &["preamp", "set", "-4"]).status.success());
    let expected_preamp = 10.0_f64.powf(-4.0 / 20.0);
    assert_live_controls(dir.path(), 2.0, expected_preamp);

    assert!(run_cli(dir.path(), &["band", "1", "set", "-3"]).status.success());
    assert_live_controls(dir.path(), -3.0, expected_preamp);

    assert!(run_cli(dir.path(), &["bypass", "on"]).status.success());
    assert_live_controls(dir.path(), 0.0, 1.0);
}

fn run_cli(dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_equrv"))
        .args(args)
        .env("PIPEWIRE_RUNTIME_DIR", dir)
        .env("XDG_RUNTIME_DIR", dir)
        .env("XDG_STATE_HOME", dir)
        .env("PIPEWIRE_REMOTE", "pipewire-equrv-test")
        .output()
        .expect("failed to run equrv CLI")
}

fn assert_live_controls(dir: &Path, want_gain: f64, want_preamp: f64) {
    let ok = wait_until(Duration::from_secs(3), || {
        let Some(params) = dump_equrv_params(dir) else {
            return false;
        };
        let Some(&gain) = params.get("band0:Gain") else {
            return false;
        };
        let Some(&preamp) = params.get("preamp:Mult") else {
            return false;
        };
        (gain - want_gain).abs() < 1e-4 && (preamp - want_preamp).abs() < 1e-4
    });
    assert!(
        ok.is_ok(),
        "live controls did not converge to gain={want_gain}, preamp={want_preamp}; last={:?}",
        dump_equrv_params(dir)
    );
}

fn dump_equrv_params(dir: &Path) -> Option<HashMap<String, f64>> {
    let out = Command::new("pw-dump")
        .env("PIPEWIRE_RUNTIME_DIR", dir)
        .env("XDG_RUNTIME_DIR", dir)
        .env("PIPEWIRE_REMOTE", "pipewire-equrv-test")
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let objects: Vec<serde_json::Value> = serde_json::from_slice(&out.stdout).ok()?;
    for object in objects {
        if object["info"]["props"]["node.name"] != "equrv.input" {
            continue;
        }
        let mut found = HashMap::new();
        if let Some(props) = object["info"]["params"]["Props"].as_array() {
            for prop in props {
                if let Some(params) = prop["params"].as_array() {
                    for [key, val] in params.as_chunks::<2>().0 {
                        if let (Some(key), Some(val)) = (key.as_str(), val.as_f64()) {
                            found.insert(key.to_string(), val);
                        }
                    }
                }
            }
        }
        return Some(found);
    }
    None
}

fn wait_until(timeout: Duration, mut check: impl FnMut() -> bool) -> Result<(), ()> {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if check() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    Err(())
}
