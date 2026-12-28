// SPDX-License-Identifier: GPL-3.0-or-later
//! Integration tests for sigmaos-ipcmk.

use std::process::Command;

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_sigmaos-ipcmk"))
}

#[test]
fn no_args_is_bad_usage() {
    let o = bin().output().unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("bad usage"));
}

#[test]
fn queue_creates_and_reports_id() {
    let o = bin().arg("-Q").output().unwrap();
    assert_eq!(o.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&o.stdout).contains("Message queue id:"));
    // clean up the queue we just created
    let id = String::from_utf8_lossy(&o.stdout)
        .split_whitespace()
        .last()
        .unwrap()
        .to_string();
    let _ = Command::new("ipcrm").args(["-q", &id]).status();
}

#[test]
fn posix_requires_name() {
    let o = bin().arg("-m").arg("1K").output().unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("name is required"));
}

#[test]
fn bad_size_is_parse_error() {
    let o = bin().args(["-M", "bogus", "-Q"]).output().unwrap();
    assert_eq!(o.status.code(), Some(1));
    let e = String::from_utf8_lossy(&o.stderr);
    assert!(e.contains("failed to parse size: 'bogus'"));
    assert!(e.contains("Invalid argument"));
}

#[test]
fn bad_mode_reports_success_errno() {
    // strtoul leaves errno == 0 on trailing junk → "Success" suffix.
    let o = bin().args(["-p", "xyz", "-Q"]).output().unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("failed to parse mode: Success"));
}

#[test]
fn help_and_version() {
    for a in ["--help", "-h", "--version", "-V"] {
        let o = bin().arg(a).output().unwrap();
        assert_eq!(o.status.code(), Some(0), "{a}");
    }
}
