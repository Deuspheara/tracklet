//! The `server` binary, for development and tests: the command line is `server::cli`. The image
//! ships `tracklet-server` instead (`crates/server_bundle`), which runs the same code.
fn main() -> anyhow::Result<()> {
    server::cli::main(std::env::args().collect())
}
