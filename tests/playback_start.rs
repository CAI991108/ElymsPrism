//! Start-epoch handshake acceptance tests.
//!
//! A player announces readiness, then waits for the host to write one shared
//! Unix start epoch. The wait is bounded: a host that never writes the file
//! must produce an error, not a hang. These tests use short deadlines so they
//! stay fast.

use std::fs;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use elymsprism::playback::{self, DEFAULT_START_TIMEOUT, StartSpec};

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("elymsprism-start-{}-{tag}", std::process::id()));
    fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

#[test]
fn default_timeout_is_thirty_seconds() {
    assert_eq!(DEFAULT_START_TIMEOUT, Duration::from_secs(30));
}

#[test]
fn no_wait_for_uses_start_at_and_writes_nothing() {
    let dir = scratch("start-at");
    let ready = dir.join("ready");
    let spec = StartSpec {
        wait_for: None,
        ready: Some(ready.clone()),
        start_at: Some(1234.5),
        timeout: None,
    };
    assert_eq!(playback::resolve_start(&spec).expect("resolves"), 1234.5);
    // Without wait_for there is nothing to handshake, so ready is not written.
    assert!(!ready.exists());
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn ready_file_is_written_before_waiting() {
    let dir = scratch("ready");
    let ready = dir.join("nested/ready");
    let wait_for = dir.join("start");
    fs::write(&wait_for, "1700000000.25\n").expect("seed start file");

    let spec = StartSpec {
        wait_for: Some(wait_for),
        ready: Some(ready.clone()),
        start_at: None,
        timeout: Some(Duration::from_secs(2)),
    };
    assert_eq!(
        playback::resolve_start(&spec).expect("resolves"),
        1700000000.25
    );
    assert_eq!(
        fs::read_to_string(&ready).expect("ready written"),
        "ready\n"
    );
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn waits_for_a_late_file_then_returns_it() {
    let dir = scratch("late");
    let wait_for = dir.join("start");
    let writer = {
        let wait_for = wait_for.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(120));
            fs::write(&wait_for, "1700000001.5\n").expect("write start file");
        })
    };

    let spec = StartSpec {
        wait_for: Some(wait_for),
        ready: None,
        start_at: None,
        timeout: Some(Duration::from_secs(5)),
    };
    assert_eq!(
        playback::resolve_start(&spec).expect("resolves"),
        1700000001.5
    );
    writer.join().expect("writer thread");
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_host_that_never_writes_times_out_with_a_clear_error() {
    let dir = scratch("timeout");
    let wait_for = dir.join("never-written");
    let spec = StartSpec {
        wait_for: Some(wait_for.clone()),
        ready: None,
        start_at: None,
        timeout: Some(Duration::from_millis(150)),
    };

    let started = std::time::Instant::now();
    let error = playback::resolve_start(&spec).expect_err("must not hang");
    let waited = started.elapsed();

    assert!(
        error.message().contains("did not write a start timestamp"),
        "message should say the host never wrote one, got: {}",
        error.message()
    );
    assert!(
        error.location().ends_with("never-written"),
        "error must name the file it waited on, got: {}",
        error.location()
    );
    // Bounded: comfortably past the deadline, nowhere near default 30 s.
    assert!(waited >= Duration::from_millis(150), "returned too early");
    assert!(
        waited < Duration::from_secs(5),
        "waited far past the deadline"
    );
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn non_numeric_content_is_rejected_not_ignored() {
    let dir = scratch("garbage");
    let wait_for = dir.join("start");
    fs::write(&wait_for, "not-a-timestamp\n").expect("seed bad start file");
    let spec = StartSpec {
        wait_for: Some(wait_for),
        ready: None,
        start_at: None,
        timeout: Some(Duration::from_secs(2)),
    };

    let error = playback::resolve_start(&spec).expect_err("must reject");
    assert!(
        error.message().contains("expected a Unix timestamp"),
        "got: {}",
        error.message()
    );
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_blank_file_keeps_waiting_then_times_out() {
    // An empty file is treated as "not written yet", not as epoch zero.
    let dir = scratch("blank");
    let wait_for = dir.join("start");
    fs::write(&wait_for, "  \n").expect("seed blank start file");
    let spec = StartSpec {
        wait_for: Some(wait_for),
        ready: None,
        start_at: None,
        timeout: Some(Duration::from_millis(150)),
    };

    let error = playback::resolve_start(&spec).expect_err("must time out");
    assert!(error.message().contains("did not write a start timestamp"));
    fs::remove_dir_all(&dir).ok();
}
