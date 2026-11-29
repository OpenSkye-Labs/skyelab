//! `skyelab mcp`: the stdio bridge an app outside SkyeLab runs as its MCP server.

use anyhow::Result;
use std::io::{Read, Write};
use std::path::Path;

/// Finds the running app under `runs`, proves the connection, then pipes MCP lines both ways.
pub fn run(
    runs: &Path,
    data: &Path,
    client: Option<&str>,
    input: impl Read + Send + 'static,
    output: impl Write,
) -> Result<()> {
    let _ = (runs, data, client, input, output);
    todo!("bridge")
}
