//! Model Context Protocol (MCP) stdio server for Toth.

pub mod protocol;
pub mod tools;

use serde_json::json;
use std::sync::Arc;
use thiserror::Error;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use toth_app::Service;

use protocol::*;
pub use toth_app::Service as AppService;

#[derive(Debug, Error)]
pub enum McpError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),

    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("application error: {0}")]
    App(#[from] toth_app::AppError),
}

/// MCP Server handle.
pub struct McpServer {
    svc: Arc<dyn Service>,
}

impl McpServer {
    pub fn new(svc: Arc<dyn Service>) -> Self {
        Self { svc }
    }

    /// Process a single incoming JSON-RPC 2.0 message and generate response if applicable.
    pub async fn handle_message(&self, raw: &str) -> Option<JSONRPCMessage> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return None;
        }

        let msg: JSONRPCMessage = match serde_json::from_str(trimmed) {
            Ok(m) => m,
            Err(e) => {
                return Some(JSONRPCMessage {
                    jsonrpc: "2.0".to_string(),
                    id: None,
                    method: None,
                    params: None,
                    result: None,
                    error: Some(JSONRPCError {
                        code: CODE_PARSE_ERROR,
                        message: format!("Parse error: {}", e),
                        data: None,
                    }),
                });
            }
        };

        // Notifications have no ID and do not return a response
        let id = match msg.id {
            Some(ref id_val) => id_val.clone(),
            None => {
                // Handle notification
                return None;
            }
        };

        let method = msg.method.as_deref().unwrap_or("");

        // Notifications sent as requests
        if method.starts_with("notifications/") || method == "initialized" {
            return None;
        }

        match method {
            "initialize" => {
                let res = InitializeResult {
                    protocol_version: PROTOCOL_VERSION.to_string(),
                    capabilities: ServerCapabilities { tools: json!({}) },
                    server_info: Implementation {
                        name: "toth-mcp".to_string(),
                        version: "0.1.0".to_string(),
                    },
                };
                Some(JSONRPCMessage {
                    jsonrpc: "2.0".to_string(),
                    id: Some(id),
                    method: None,
                    params: None,
                    result: serde_json::to_value(res).ok(),
                    error: None,
                })
            }
            "ping" => Some(JSONRPCMessage {
                jsonrpc: "2.0".to_string(),
                id: Some(id),
                method: None,
                params: None,
                result: Some(json!({})),
                error: None,
            }),
            "tools/list" => {
                let list = tools::all_tools();
                Some(JSONRPCMessage {
                    jsonrpc: "2.0".to_string(),
                    id: Some(id),
                    method: None,
                    params: None,
                    result: Some(json!({ "tools": list })),
                    error: None,
                })
            }
            "tools/call" => {
                let params = msg
                    .params
                    .and_then(|p| serde_json::from_value::<CallToolParams>(p).ok());
                if let Some(tool_params) = params {
                    let res = tools::execute_tool(
                        &self.svc,
                        &tool_params.name,
                        tool_params.arguments.as_ref(),
                    )
                    .await;
                    Some(JSONRPCMessage {
                        jsonrpc: "2.0".to_string(),
                        id: Some(id),
                        method: None,
                        params: None,
                        result: serde_json::to_value(res).ok(),
                        error: None,
                    })
                } else {
                    Some(JSONRPCMessage {
                        jsonrpc: "2.0".to_string(),
                        id: Some(id),
                        method: None,
                        params: None,
                        result: None,
                        error: Some(JSONRPCError {
                            code: CODE_INVALID_PARAMS,
                            message: "Invalid params for tools/call".to_string(),
                            data: None,
                        }),
                    })
                }
            }
            unknown => Some(JSONRPCMessage {
                jsonrpc: "2.0".to_string(),
                id: Some(id),
                method: None,
                params: None,
                result: None,
                error: Some(JSONRPCError {
                    code: CODE_METHOD_NOT_FOUND,
                    message: format!("Method not found: {}", unknown),
                    data: None,
                }),
            }),
        }
    }
}

/// Run standard stdio loop for MCP server.
pub async fn run_stdio(svc: Arc<dyn Service>) -> Result<(), McpError> {
    let stdin = tokio::io::stdin();
    let stdout = tokio::io::stdout();
    run_stdio_streams(svc, stdin, stdout).await
}

/// Run stdio loop over arbitrary async reader and writer.
pub async fn run_stdio_streams<R, W>(
    svc: Arc<dyn Service>,
    reader: R,
    mut writer: W,
) -> Result<(), McpError>
where
    R: tokio::io::AsyncRead + Unpin,
    W: tokio::io::AsyncWrite + Unpin,
{
    let server = McpServer::new(svc);
    let mut lines = BufReader::new(reader).lines();

    while let Some(line) = lines.next_line().await? {
        if let Some(resp) = server.handle_message(&line).await {
            let mut out = serde_json::to_vec(&resp)?;
            out.push(b'\n');
            writer.write_all(&out).await?;
            writer.flush().await?;
        }
    }

    Ok(())
}
