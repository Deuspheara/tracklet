//! The built `tracklet-server` runs the mode it is asked for, under each name the image gives it.
use std::os::unix::process::CommandExt;
use std::process::{Command, Output};

fn run(arg0: Option<&str>, args: &[&str]) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_tracklet-server"));
    if let Some(name) = arg0 {
        cmd.arg0(name);
    }
    // Without these, each mode stops early with a known answer and touches nothing.
    cmd.args(args)
        .env_remove("SENTRY_DSN")
        .env_remove("TEMPORAL_ADDRESS")
        .output()
        .expect("run tracklet-server")
}

#[test]
fn server_mode_answers_its_own_flags() {
    for (arg0, args) in [
        (None, &["server", "--schema-hash"][..]),
        (Some("/usr/local/bin/server"), &["--schema-hash"][..]),
    ] {
        let out = run(arg0, args);
        assert!(out.status.success(), "{out:?}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout).trim(),
            model::SCHEMA_HASH.to_string()
        );
    }
}

#[test]
fn worker_mode_runs_the_worker() {
    for (arg0, args) in [
        (None, &["worker", "--healthcheck"][..]),
        (Some("/usr/local/bin/worker"), &["--healthcheck"][..]),
    ] {
        let out = run(arg0, args);
        assert!(!out.status.success(), "{out:?}");
        assert!(
            String::from_utf8_lossy(&out.stderr).contains("set TEMPORAL_ADDRESS"),
            "{out:?}"
        );
    }
}

#[test]
fn no_mode_is_refused() {
    for args in [&[][..], &["--healthcheck"][..], &["serve"][..]] {
        let out = run(None, args);
        assert_eq!(out.status.code(), Some(2), "{out:?}");
        assert!(String::from_utf8_lossy(&out.stderr).contains("usage: tracklet-server"));
    }
}
