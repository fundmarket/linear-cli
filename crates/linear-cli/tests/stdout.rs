//! Runs the binary with a stdout that can't be written to.

// Every dependency of the package is linked into an integration test.
#![allow(unused_crate_dependencies)]

use std::process::Command;
use std::process::Stdio;

fn version_with_stdout(stdout: impl Into<Stdio>) -> (Option<i32>, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_linear"))
        .arg("version")
        .stdout(stdout)
        .output()
        .unwrap();
    (
        output.status.code(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

#[test]
fn closed_pipe_is_a_quiet_success() {
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    assert_eq!(version_with_stdout(writer), (Some(0), String::new()));
}

/// Writes to `/dev/full` fail as they do on a full disk.
#[cfg(target_os = "linux")]
#[test]
fn full_disk_is_an_error() {
    let full = std::fs::OpenOptions::new()
        .write(true)
        .open("/dev/full")
        .unwrap();
    let (code, stderr) = version_with_stdout(full);
    assert_eq!(code, Some(1));
    assert!(stderr.contains("failed to write to stdout"), "{stderr}");
}
