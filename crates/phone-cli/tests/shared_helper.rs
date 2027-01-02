//! Android lets one process read the screen at a time. `phone live`, `phone record` and
//! `phone walk` share the daemon's helper, so other `phone` commands keep working next to them.

#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::Value;

/// Fake phone with one screen reader: a second one is refused or killed while the first is there.
const FAKE_ADB: &str = r#"#!/bin/sh
case "$*" in
  devices*) printf 'List of devices attached\nemulator-5554 device\n' ;;
  *--serve*)
    echo start >> "$HOME/helpers"
    mkdir "$HOME/reader" 2> /dev/null && mine=1
    sleep 0.3
    while read -r line; do
      id=$(echo "$line" | sed 's/.*"id":\([0-9]*\).*/\1/')
      if [ -z "$mine" ]; then echo "{\"id\":$id,\"ok\":false,\"error\":\"not connected\"}"; continue; fi
      case "$line" in
        *'"op":"snapshot"'*) data='{"capture":{"screen_dimensions":{"width":1080,"height":2400},"nodes":[{"class_name":"android.widget.Button","text":"Send","bounds":{"left":0,"top":300,"right":1080,"bottom":400},"depth":1,"visibility_pct":100,"flags":{"clickable":true,"enabled":true}}]}}' ;;
        *'"op":"screenshot"'*) data='{"data_base64":"iVBORw0KGgo="}' ;;
        *) data='{}' ;;
      esac
      echo "{\"id\":$id,\"ok\":true,\"seq\":1,\"data\":$data}"
    done
    [ -z "$mine" ] || rmdir "$HOME/reader" ;;
  *"uiautomator dump"*) echo Killed; exit 137 ;;
esac
"#;

struct Phone {
    home: tempfile::TempDir,
}

impl Phone {
    fn new() -> Self {
        let home = tempfile::tempdir().expect("tempdir");
        let adb = home.path().join("adb");
        std::fs::write(&adb, FAKE_ADB).expect("write fake adb");
        std::fs::set_permissions(&adb, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        std::fs::write(home.path().join("classes.dex"), "dex").expect("write helper");
        Self { home }
    }

    fn path(&self, name: &str) -> std::path::PathBuf {
        self.home.path().join(name)
    }

    fn command(&self, args: &[&str]) -> Command {
        let home = self.home.path();
        let path = std::env::var("PATH").unwrap_or_default();
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_phone"));
        cmd.args(args)
            .arg("--json")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .env("HOME", home)
            .env("PATH", format!("{}:{path}", home.display()))
            .env("PHONE_CLI_ANDROID_DEX", home.join("classes.dex"))
            .env("PHONE_CLI_DAEMON_SOCK", home.join("run").join("d.sock"))
            .env("PHONE_CLI_LEASES_FILE", home.join("leases.json"))
            .env("PHONE_CLI_SESSIONS_DIR", home.join("sessions"))
            .env_remove("PHONE_CLI_DAEMON")
            .env_remove("PHONE_CLI_DIRECT_ADB")
            .env_remove("PHONE_CLI_ANDROID_DEX_TRANSPORT");
        cmd
    }

    fn run(&self, args: &[&str]) -> Value {
        let out = self.command(args).output().expect("run phone");
        serde_json::from_slice(&out.stdout).expect("parse JSON output")
    }
}

impl Drop for Phone {
    fn drop(&mut self) {
        let _ = self.command(&["daemon", "stop"]).output();
    }
}

fn wait_for(path: &Path) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while !path.exists() {
        assert!(Instant::now() < deadline, "{} is missing", path.display());
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn record_args<'a>(out: &'a str, steps: &'a str) -> [&'a str; 7] {
    let interval = "200";
    [
        "record",
        "--out",
        out,
        "--max-steps",
        steps,
        "--interval-ms",
        interval,
    ]
}

#[test]
fn an_agent_keeps_reading_while_the_phone_is_recorded() {
    let phone = Phone::new();
    let out = phone.path("recording");
    let recording = phone
        .command(&record_args(&out.to_string_lossy(), "15"))
        .spawn()
        .expect("start recording");
    wait_for(&out.join("steps.json"));

    for seq in 1..=3 {
        let screen = phone.run(&["snapshot"]);
        assert_eq!(screen["ok"], true, "{screen}");
        // The recorder's own reads must not replace the agent's refs.
        assert_eq!(screen["seq"], seq, "{screen}");
    }

    let recorded = recording.wait_with_output().expect("recording");
    let recorded: Value = serde_json::from_slice(&recorded.stdout).expect("parse JSON output");
    assert_eq!(recorded["ok"], true, "{recorded}");
    let walk = phone.run(&["walk", "--dry-run"]);
    assert_eq!(walk["ok"], true, "{walk}");
}

#[test]
fn two_first_requests_to_the_daemon_start_one_helper() {
    let phone = Phone::new();
    assert_eq!(phone.run(&["daemon", "start"])["ok"], true);
    let first = phone.command(&["snapshot"]).spawn().expect("first");
    let second = phone.command(&["screenshot", "--base64"]).spawn();
    for child in [first, second.expect("second")] {
        let out = child.wait_with_output().expect("phone");
        let out: Value = serde_json::from_slice(&out.stdout).expect("parse JSON output");
        assert_eq!(out["ok"], true, "{out}");
    }
    let helpers = std::fs::read_to_string(phone.path("helpers")).expect("helper log");
    assert_eq!(helpers.lines().count(), 1);
}

#[test]
fn recording_does_not_start_a_daemon_that_is_turned_off() {
    let phone = Phone::new();
    let out = phone.path("recording");
    let recorded = phone
        .command(&record_args(&out.to_string_lossy(), "2"))
        .env("PHONE_CLI_DAEMON", "0")
        .output()
        .expect("recording");
    let recorded: Value = serde_json::from_slice(&recorded.stdout).expect("parse JSON output");
    assert_eq!(recorded["ok"], true, "{recorded}");
    assert!(!phone.path("run").join("d.sock").exists());
}
