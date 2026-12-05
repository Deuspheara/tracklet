//! The `worker` binary, for development and tests: the command line is `worker::cli`. The image
//! ships `tracklet-server` instead (`crates/server_bundle`), which runs the same code.
fn main() -> anyhow::Result<()> {
    worker::cli::main(std::env::args().collect())
}
