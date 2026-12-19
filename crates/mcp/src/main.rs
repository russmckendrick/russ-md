//! `russmd-mcp`: the MCP server that will give AI assistants access to a notes folder.
//!
//! This is a placeholder. The server is built in milestone 7 (plan, sections 3.10 and 5.7).
//! Standard output is reserved for protocol messages, so even this placeholder writes only
//! to standard error.

use std::process::ExitCode;

fn main() -> ExitCode {
    eprintln!(
        "russmd-mcp {} is a placeholder: the {} MCP server has not been built yet.",
        env!("CARGO_PKG_VERSION"),
        russmd_core::APP_NAME,
    );
    ExitCode::from(1)
}
