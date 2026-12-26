use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn equrv(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_equrv"))
        .args(args)
        .env("XDG_STATE_HOME", dir)
        .output()
        .expect("failed to run equrv")
}

#[test]
fn cli_happy_path_and_invalid_args() {
    let dir = tempfile::tempdir().unwrap();

    for args in [
        &["preset", "load", "rock"][..],
        &["band", "3", "set", "4"][..],
        &["band", "3", "adjust", "-0.5"][..],
        &["preset", "save", "custom"][..],
        &["preamp", "set", "-6"][..],
        &["bypass", "toggle"][..],
    ] {
        let out = equrv(dir.path(), args);
        assert!(out.status.success(), "{args:?} failed: {}", String::from_utf8_lossy(&out.stderr));
    }

    let state = fs::read_to_string(dir.path().join("equrv/state.json")).unwrap();
    let json: serde_json::Value = serde_json::from_str(&state).unwrap();
    assert_eq!(json["preset"], "custom");
    assert_eq!(json["preamp_db"], -6.0);
    assert_eq!(json["bypass"], true);
    assert_eq!(json["gains_db"][2], 3.5);

    for bad in [
        &["band", "0", "set", "2"][..],
        &["band", "1", "set", "NaN"][..],
        &["preamp", "set", "1"][..],
        &["preset", "load", "missing"][..],
        &["preset", "save", "FLAT"][..],
    ] {
        let out = equrv(dir.path(), bad);
        assert!(!out.status.success(), "unexpectedly accepted {bad:?}");
    }
}
