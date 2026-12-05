//! The `tracklet-server` binary of the server image: the server and the worker in one file.
//!
//! Owns: picking the mode. Called as `server` or `worker` (the image's links), it runs that mode
//! with all its arguments; otherwise the first argument names it: `tracklet-server server
//! --healthcheck`, `tracklet-server worker`. Each container picks its own mode, so one image runs
//! any number of servers and workers.
//! Not allowed: anything else; each mode's flags belong to `server::cli` and `worker::cli`.
use std::path::Path;
use std::process::ExitCode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Server,
    Worker,
}

impl Mode {
    fn named(name: &str) -> Option<Self> {
        match name {
            "server" => Some(Mode::Server),
            "worker" => Some(Mode::Worker),
            _ => None,
        }
    }
}

const USAGE: &str = "usage: tracklet-server <server|worker> [flags]";

/// The mode, and the arguments that mode reads (the first stands for the program's name).
fn pick(args: &[String]) -> Option<(Mode, Vec<String>)> {
    let called = args
        .first()
        .and_then(|a| Path::new(a).file_name())
        .and_then(|n| n.to_str());
    if let Some(mode) = called.and_then(Mode::named) {
        return Some((mode, args.to_vec()));
    }
    let mode = Mode::named(args.get(1)?)?;
    Some((mode, args[1..].to_vec()))
}

fn main() -> anyhow::Result<ExitCode> {
    let args: Vec<String> = std::env::args().collect();
    match pick(&args) {
        Some((Mode::Server, args)) => server::cli::main(args)?,
        Some((Mode::Worker, args)) => worker::cli::main(args)?,
        None => {
            eprintln!("{USAGE}");
            return Ok(ExitCode::from(2));
        }
    }
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|a| a.to_string()).collect()
    }

    #[test]
    fn pick_follows_the_name_it_was_called_by() {
        let call = args(&["/usr/local/bin/worker", "--healthcheck"]);
        assert_eq!(pick(&call), Some((Mode::Worker, call.clone())));
        let call = args(&["/usr/local/bin/server", "--send-test-email", "a@b.c"]);
        assert_eq!(pick(&call), Some((Mode::Server, call.clone())));
        // The name wins over a first argument that looks like a mode.
        let call = args(&["server", "worker"]);
        assert_eq!(pick(&call), Some((Mode::Server, call.clone())));
    }

    #[test]
    fn pick_takes_the_subcommand_out_of_the_mode_arguments() {
        let call = args(&["/usr/local/bin/tracklet-server", "worker", "--healthcheck"]);
        assert_eq!(
            pick(&call),
            Some((Mode::Worker, args(&["worker", "--healthcheck"])))
        );
        let call = args(&["tracklet-server", "server"]);
        assert_eq!(pick(&call), Some((Mode::Server, args(&["server"]))));
    }

    #[test]
    fn pick_refuses_an_unknown_mode() {
        assert_eq!(pick(&args(&["tracklet-server"])), None);
        assert_eq!(pick(&args(&["tracklet-server", "--healthcheck"])), None);
        assert_eq!(pick(&args(&["tracklet-server", "serve"])), None);
        assert_eq!(pick(&[]), None);
    }
}
