//! `tracklet-mcp`: the Tracklet MCP server over stdio, configured by environment variables
//! (secrets never go on the command line); see the library for the tools.
use rmcp::ServiceExt;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let server = mcp::Tracklet::from_env()?;
    // stdio transport: logs must go to stderr, stdout carries the protocol.
    eprintln!("tracklet-mcp: serving over stdio");
    let service = server.serve(rmcp::transport::stdio()).await?;
    service.waiting().await?;
    Ok(())
}
