//! The server as the protocol sees it: what it says about itself, the list of tools, and
//! a call to one. Everything is answered from [`Vault`], which reads the settings again
//! before each answer; nothing about access is decided here.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation,
    ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool,
    ToolAnnotations,
};
use rmcp::service::{Peer, RequestContext};
use rmcp::{ErrorData, RoleServer, ServerHandler};
use russmd_core::{APP_NAME, assistant};
use serde_json::Value;

use crate::tools::{self, Spec};
use crate::vault::Vault;

/// The name the server gives the protocol for itself.
const NAME: &str = "russmd";
/// How often the settings are looked at for a change in which tools are offered.
const WATCH_EVERY: Duration = Duration::from_secs(2);

#[derive(Clone)]
pub struct Server {
    vault: Arc<Mutex<Vault>>,
}

impl Server {
    pub fn new(vault: Vault) -> Self {
        Server {
            vault: Arc::new(Mutex::new(vault)),
        }
    }

    /// Does something with the notes folder on a thread that may wait for the disk. One
    /// call at a time: two changes never run into each other.
    async fn with_vault<T: Send + 'static>(
        &self,
        work: impl FnOnce(&mut Vault) -> T + Send + 'static,
    ) -> Result<T, ErrorData> {
        let vault = self.vault.clone();
        tokio::task::spawn_blocking(move || {
            let mut vault = vault.lock().unwrap_or_else(PoisonError::into_inner);
            work(&mut vault)
        })
        .await
        .map_err(|problem| ErrorData::internal_error(problem.to_string(), None))
    }

    /// The names of the tools on offer at this moment.
    async fn offered(&self) -> Vec<&'static str> {
        self.with_vault(|vault| {
            tools::offered(vault)
                .into_iter()
                .map(|spec| spec.name)
                .collect()
        })
        .await
        .unwrap_or_default()
    }

    /// Tells the client when the tools on offer change, because access was turned on or
    /// off or the level was changed in Settings. A client that does not listen still
    /// gets the right answer: every call checks the settings for itself.
    pub async fn watch_settings(self, peer: Peer<RoleServer>) {
        let mut last = self.offered().await;
        loop {
            tokio::time::sleep(WATCH_EVERY).await;
            let now = self.offered().await;
            if now != last {
                last = now;
                if let Err(problem) = peer.notify_tool_list_changed().await {
                    eprintln!("russmd-mcp: could not say that the tools changed: {problem}");
                }
            }
        }
    }
}

fn tool(spec: &Spec) -> Tool {
    let schema = match (spec.schema)() {
        Value::Object(schema) => schema,
        _ => serde_json::Map::new(),
    };
    Tool::new(spec.name, spec.description, schema)
        .with_title(spec.title)
        .with_annotations(
            ToolAnnotations::new()
                .read_only(spec.read_only())
                // No tool deletes, and none reaches past the notes folder.
                .destructive(false)
                .idempotent(spec.idempotent)
                .open_world(false),
        )
}

impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        let instructions = self
            .vault
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .instructions();
        ServerConfig::new(
            ServerCapabilities::builder()
                .enable_tools()
                .enable_tool_list_changed()
                .build(),
        )
        .with_server_info(Implementation::new(NAME, env!("CARGO_PKG_VERSION")).with_title(APP_NAME))
        .with_instructions(instructions)
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        let tools = self
            .with_vault(|vault| tools::offered(vault).into_iter().map(tool).collect())
            .await?;
        Ok(ListToolsResult::with_all_items(tools))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        // Who is asking, for signing an entry and for the list of changes.
        let who = match context.client_info() {
            Some(client) => assistant::display_name(&client.name, client.title.as_deref()),
            None => assistant::UNNAMED.to_owned(),
        };
        let name = request.name.to_string();
        let arguments = Value::Object(request.arguments.unwrap_or_default());
        let called = name.clone();
        let outcome = self
            .with_vault(move |vault| tools::call(vault, &called, arguments, &who))
            .await?;
        let result = match outcome {
            None => {
                return Err(ErrorData::invalid_params(
                    format!("there is no tool called \"{name}\""),
                    None,
                ));
            }
            Some(Ok(reply)) => {
                CallToolResult::success(reply.blocks.into_iter().map(ContentBlock::text).collect())
            }
            // A refusal is for the assistant to read and act on, not a protocol failure.
            Some(Err(why)) => CallToolResult::error(vec![ContentBlock::text(why)]),
        };
        Ok(result.into())
    }
}
