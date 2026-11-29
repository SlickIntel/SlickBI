//! The shipped binary is the window, the CLI and (later) the MCP server.
//!
//! One binary, one installation, one version: these tests run the real `slickbi` executable, not
//! the library, so a regression that moves the CLI back into a second binary fails here.

use std::process::{Command, Output};

fn slickbi(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_slickbi"))
        .args(arguments)
        .output()
        .expect("the slickbi binary must start")
}

#[test]
fn the_binary_answers_the_cli_version() {
    let output = slickbi(&["--version"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        format!("slickbi {}", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn the_binary_prints_the_workbook_schema() {
    let output = slickbi(&["schema"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.trim_start().starts_with('{'), "{stdout}");
    assert!(stdout.contains("\"$schema\""), "{stdout}");
}

#[test]
fn the_binary_rejects_an_unknown_command() {
    let output = slickbi(&["not-a-command"]);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("unknown command 'not-a-command'"),
        "{stderr}"
    );
    assert!(stderr.contains("Usage:"), "{stderr}");
}
