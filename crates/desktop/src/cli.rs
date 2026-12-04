//! Command line of the `tracklet` binary: what a list of arguments asks for, decided before
//! anything starts, so that a mistyped or informational flag never opens a window.
//!
//! Owns: `Mode`, `classify`, `USAGE`, `harness_run`. The window opens only without arguments
//! (macOS may add a `-psn_…` serial number); the offscreen harness flags need `--capture`,
//! `--record` or `--bench-scroll`. Flag values are read by `harness::{capture, bench}`.
//! Not allowed: side effects (no files, windows or threads).

/// What a run of the binary does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    /// Open the app window.
    Gui,
    /// Render offscreen: `--capture` (a still) or `--record` (a clip).
    Capture,
    /// Time frames offscreen: `--bench-scroll`.
    Bench,
    Help,
    Version,
    /// Say whether the updater of this build starts, without a window.
    UpdaterCheck,
    /// Crash on purpose, to try crash reports (`crate::services::crash_reports`).
    CrashTest(crate::services::crash_reports::CrashTest),
}

/// Printed by `--help` and after an argument error.
pub const USAGE: &str = "\
Tracklet, a local-first issue tracker.

Usage:
  tracklet                          open the app
  tracklet --help | --version
  tracklet --updater-check          (a Mac release build: does its updater start?)
  tracklet --crash-test panic|native   (a build that sends crash reports: crash, to try them)
  tracklet --capture <out.png> [--route <r>] [--state <s>] [--fixture <f>]
           [--theme dark|light] [--size <W>x<H>] [--viewport <W>x<H>] [--scale <n>]
           [--accessibility <file>]                 (what macOS reads from the window)
  tracklet --record <out.mp4> --script <clip.jsonl>   (capture flags apply too)
  tracklet --bench-scroll <out.json>

Settings come from the environment: TRACKLET_URL, TRACKLET_PROFILE, TRACKLET_WORKSPACE,
TRACKLET_EMAIL.";

/// Flags that pick a harness run; each takes the output path.
const OUTPUT_FLAGS: [&str; 3] = ["--capture", "--record", "--bench-scroll"];
/// Flags that describe a capture; each takes a value.
const CAPTURE_FLAGS: [&str; 9] = [
    "--accessibility",
    "--script",
    "--route",
    "--theme",
    "--size",
    "--viewport",
    "--scale",
    "--fixture",
    "--state",
];

/// What the arguments (without the program name) ask for, or why they are refused.
pub fn classify<S: AsRef<str>>(args: &[S]) -> Result<Mode, String> {
    let has = |names: &[&str]| args.iter().any(|a| names.contains(&a.as_ref()));
    if has(&["--help", "-h"]) {
        return Ok(Mode::Help);
    }
    if has(&["--version", "-V"]) {
        return Ok(Mode::Version);
    }
    if args.len() == 1 && has(&["--updater-check"]) {
        return Ok(Mode::UpdaterCheck);
    }
    if let [flag, kind] = args
        && flag.as_ref() == "--crash-test"
    {
        return crate::services::crash_reports::CrashTest::parse(kind.as_ref())
            .map(Mode::CrashTest)
            .ok_or_else(|| "`--crash-test` takes `panic` or `native`".to_string());
    }
    let mut output: Option<&str> = None;
    let mut describing: Option<&str> = None;
    let mut rest = args.iter().map(AsRef::as_ref);
    while let Some(flag) = rest.next() {
        // The process serial number Finder passed to apps on older macOS.
        if flag.starts_with("-psn_") {
            continue;
        }
        let is_output = OUTPUT_FLAGS.contains(&flag);
        if !is_output && !CAPTURE_FLAGS.contains(&flag) {
            return Err(format!("unknown argument `{flag}`"));
        }
        match rest.next() {
            Some(v) if !v.is_empty() && !v.starts_with("--") => {}
            _ => return Err(format!("`{flag}` needs a value")),
        }
        if is_output {
            if let Some(other) = output.filter(|o| *o != flag) {
                return Err(format!("`{other}` and `{flag}` cannot be combined"));
            }
            output = Some(flag);
        } else {
            describing.get_or_insert(flag);
        }
    }
    match (output, describing) {
        (Some("--bench-scroll"), Some(f)) => {
            Err(format!("`{f}` cannot be combined with `--bench-scroll`"))
        }
        (Some("--bench-scroll"), None) => Ok(Mode::Bench),
        (Some(_), _) => Ok(Mode::Capture),
        (None, Some(f)) => Err(format!("`{f}` needs `--capture` or `--record`")),
        (None, None) => Ok(Mode::Gui),
    }
}

/// Whether this process was started as an offscreen harness run.
pub fn harness_run() -> bool {
    std::env::args_os().any(|a| a.to_str().is_some_and(|a| OUTPUT_FLAGS.contains(&a)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(args: &[&str]) -> Result<Mode, String> {
        classify(args)
    }

    #[test]
    fn no_arguments_open_the_window() {
        assert_eq!(run(&[]), Ok(Mode::Gui));
        assert_eq!(run(&["-psn_0_12345"]), Ok(Mode::Gui));
    }

    #[test]
    fn help_and_version_win_over_everything_else() {
        assert_eq!(run(&["--help"]), Ok(Mode::Help));
        assert_eq!(run(&["-h"]), Ok(Mode::Help));
        assert_eq!(run(&["--version"]), Ok(Mode::Version));
        assert_eq!(run(&["-V"]), Ok(Mode::Version));
        assert_eq!(run(&["--bogus", "--help"]), Ok(Mode::Help));
        assert_eq!(run(&["--capture", "a.png", "--version"]), Ok(Mode::Version));
    }

    #[test]
    fn the_updater_check_stands_alone() {
        assert_eq!(run(&["--updater-check"]), Ok(Mode::UpdaterCheck));
        assert!(run(&["--updater-check", "--bogus"]).is_err());
    }

    #[test]
    fn the_crash_test_names_its_kind_and_stands_alone() {
        use crate::services::crash_reports::CrashTest;
        assert_eq!(
            run(&["--crash-test", "panic"]),
            Ok(Mode::CrashTest(CrashTest::Panic))
        );
        assert_eq!(
            run(&["--crash-test", "native"]),
            Ok(Mode::CrashTest(CrashTest::Native))
        );
        assert!(run(&["--crash-test", "segv"]).is_err());
        assert!(run(&["--crash-test"]).is_err());
        assert!(run(&["--crash-test", "panic", "--bogus"]).is_err());
        assert!(USAGE.contains("--crash-test"));
    }

    #[test]
    fn unknown_arguments_are_refused() {
        for bad in [
            &["--bogus"][..],
            &["help"],
            &["-x"],
            &["--capture=a.png"],
            &["tracklet://issue/ENG-1"],
            &["--capture", "a.png", "--bogus"],
            &["--capture", "a.png", "extra"],
        ] {
            let err = run(bad).unwrap_err();
            assert!(err.starts_with("unknown argument"), "{bad:?}: {err}");
        }
    }

    #[test]
    fn harness_runs_are_recognised() {
        let all = [
            "--capture",
            "a.png",
            "--route",
            "team",
            "--theme",
            "light",
            "--size",
            "1440x900",
            "--viewport",
            "1366x768",
            "--scale",
            "1",
            "--fixture",
            "default",
            "--state",
            "tab-1+x",
        ];
        assert_eq!(run(&all), Ok(Mode::Capture));
        let clip = ["--record", "a.mp4", "--script", "s.jsonl"];
        assert_eq!(run(&clip), Ok(Mode::Capture));
        assert_eq!(run(&["--bench-scroll", "b.json"]), Ok(Mode::Bench));
    }

    #[test]
    fn incomplete_or_mixed_harness_flags_never_open_the_window() {
        for bad in [
            &["--capture"][..],
            &["--capture", "--route", "team"],
            &["--capture", ""],
            &["--route", "team"],
            &["--script", "s.jsonl"],
            &["--bench-scroll"],
            &["--bench-scroll", "b.json", "--route", "team"],
            &["--capture", "a.png", "--bench-scroll", "b.json"],
            &["--capture", "a.png", "--record", "a.mp4"],
        ] {
            assert!(run(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn usage_names_every_flag() {
        for f in OUTPUT_FLAGS.iter().chain(CAPTURE_FLAGS.iter()) {
            assert!(USAGE.contains(f), "{f}");
        }
    }
}
