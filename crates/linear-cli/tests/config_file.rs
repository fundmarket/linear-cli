//! Runs the binary with a config file in a temporary directory.

// The config directory can only be redirected through the environment on Unix;
// elsewhere these tests would use the real one.
#![cfg(unix)]
// Every dependency of the package is linked into an integration test.
#![allow(unused_crate_dependencies)]

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::process::Output;
use tempfile::TempDir;

const MALFORMED: &str = "api_key = lin_api_SECRET\n";

/// An API key that is rejected before any request is made.
const UNSENDABLE_KEY: &str = "a\nb";
const UNSENDABLE_KEY_ERROR: &str = "not allowed in an HTTP header";

struct Home {
    dir: TempDir,
}

impl Home {
    fn new() -> Self {
        Self {
            dir: tempfile::tempdir().unwrap(),
        }
    }

    fn config_path(&self) -> PathBuf {
        let config_dir = if cfg!(target_os = "macos") {
            self.dir.path().join("Library/Application Support")
        } else {
            self.dir.path().join(".config")
        };
        config_dir.join("linear-cli/config.toml")
    }

    fn with_config(content: &str) -> Self {
        let home = Self::new();
        let path = home.config_path();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
        home
    }

    fn run(&self, args: &[&str], api_key: Option<&str>) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_linear"));
        command.args(args).env_clear().env("HOME", self.dir.path());
        if let Some(api_key) = api_key {
            command.env("LINEAR_API_KEY", api_key);
        }
        command.output().unwrap()
    }
}

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

#[test]
fn malformed_config_is_reported_without_its_content() {
    let home = Home::with_config(MALFORMED);
    for args in [&["me"][..], &["auth", "status"]] {
        let output = home.run(args, None);
        let stderr = stderr(&output);
        assert!(!output.status.success());
        assert!(
            stderr.contains(&home.config_path().display().to_string()),
            "{stderr}"
        );
        assert!(stderr.contains("line 1, column 11"), "{stderr}");
        assert!(!stderr.contains("SECRET"), "{stderr}");
    }
}

#[test]
fn malformed_config_is_ignored_with_a_credential_in_the_environment() {
    let home = Home::with_config(MALFORMED);
    for args in [&["me"][..], &["auth", "status"]] {
        let stderr = stderr(&home.run(args, Some(UNSENDABLE_KEY)));
        assert!(stderr.contains(UNSENDABLE_KEY_ERROR), "{stderr}");
    }
}

#[test]
fn logout_replaces_a_malformed_config() {
    let home = Home::with_config(MALFORMED);
    let output = home.run(&["auth", "logout"], None);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(fs::read_to_string(home.config_path()).unwrap(), "");
}
