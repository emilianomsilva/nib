use nib_app::ServiceImpl;
use nib_mcp::protocol::*;
use nib_mcp::McpServer;
use serde_json::json;
use std::sync::Arc;

#[tokio::test]
async fn test_mcp_initialize_and_ping() {
    let app = ServiceImpl::open_in_memory(None).expect("failed opening in-memory app");
    let server = McpServer::new(Arc::new(app));

    // 1. Initialize
    let init_msg = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {}
    });

    let resp = server.handle_message(&init_msg.to_string()).await;
    assert!(resp.is_some());
    let resp = resp.unwrap();
    assert_eq!(resp.jsonrpc, "2.0");
    assert_eq!(resp.id, Some(json!(1)));

    let result: InitializeResult = serde_json::from_value(resp.result.unwrap()).unwrap();
    assert_eq!(result.protocol_version, PROTOCOL_VERSION);
    assert_eq!(result.server_info.name, "nib-mcp");

    // 2. Ping
    let ping_msg = json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "ping"
    });
    let resp = server.handle_message(&ping_msg.to_string()).await.unwrap();
    assert_eq!(resp.id, Some(json!(2)));
    assert_eq!(resp.result, Some(json!({})));
}

#[tokio::test]
async fn test_mcp_tools_list() {
    let app = ServiceImpl::open_in_memory(None).expect("failed opening in-memory app");
    let server = McpServer::new(Arc::new(app));

    let list_msg = json!({
        "jsonrpc": "2.0",
        "id": 3,
        "method": "tools/list"
    });
    let resp = server.handle_message(&list_msg.to_string()).await.unwrap();
    assert_eq!(resp.id, Some(json!(3)));

    let res_obj = resp.result.unwrap();
    let tools_list: Vec<ToolDef> =
        serde_json::from_value(res_obj.get("tools").unwrap().clone()).unwrap();
    assert_eq!(tools_list.len(), 38);

    // Verify key tools exist
    let tool_names: Vec<&str> = tools_list.iter().map(|t| t.name.as_str()).collect();
    assert!(tool_names.contains(&"process_pdf"));
    assert!(tool_names.contains(&"ingest"));
    assert!(tool_names.contains(&"search"));
    assert!(tool_names.contains(&"list_papers"));
    assert!(tool_names.contains(&"get_paper"));
    assert!(tool_names.contains(&"export_bibtex"));
    assert!(tool_names.contains(&"export_zotero_bibtex"));
    assert!(tool_names.contains(&"cite"));
    assert!(tool_names.contains(&"create_collection"));
    assert!(tool_names.contains(&"status"));
    assert!(tool_names.contains(&"hardware_info"));
}

#[tokio::test]
async fn test_mcp_tool_calls() {
    let app = ServiceImpl::open_in_memory(None).expect("failed opening in-memory app");
    let server = McpServer::new(Arc::new(app));

    // 1. Call status
    let call_status = json!({
        "jsonrpc": "2.0",
        "id": 4,
        "method": "tools/call",
        "params": {
            "name": "status",
            "arguments": {}
        }
    });
    let resp = server
        .handle_message(&call_status.to_string())
        .await
        .unwrap();
    assert_eq!(resp.id, Some(json!(4)));
    let tool_result: CallToolResult = serde_json::from_value(resp.result.unwrap()).unwrap();
    assert_eq!(tool_result.content.len(), 1);
    assert!(tool_result.content[0].text.contains("ready"));

    // 2. Call hardware_info
    let call_hw = json!({
        "jsonrpc": "2.0",
        "id": 5,
        "method": "tools/call",
        "params": {
            "name": "hardware_info",
            "arguments": {}
        }
    });
    let resp = server.handle_message(&call_hw.to_string()).await.unwrap();
    let tool_result: CallToolResult = serde_json::from_value(resp.result.unwrap()).unwrap();
    assert!(tool_result.content[0].text.contains("SQLite FTS5 BM25"));

    // 3. Call create_collection
    let call_create_col = json!({
        "jsonrpc": "2.0",
        "id": 6,
        "method": "tools/call",
        "params": {
            "name": "create_collection",
            "arguments": {
                "name": "MCP Literature",
                "description": "Created via MCP tool"
            }
        }
    });
    let resp = server
        .handle_message(&call_create_col.to_string())
        .await
        .unwrap();
    let tool_result: CallToolResult = serde_json::from_value(resp.result.unwrap()).unwrap();
    assert!(tool_result.content[0].text.contains("MCP Literature"));

    // 4. Call list_collections
    let call_list_col = json!({
        "jsonrpc": "2.0",
        "id": 7,
        "method": "tools/call",
        "params": {
            "name": "list_collections",
            "arguments": {}
        }
    });
    let resp = server
        .handle_message(&call_list_col.to_string())
        .await
        .unwrap();
    let tool_result: CallToolResult = serde_json::from_value(resp.result.unwrap()).unwrap();
    assert!(tool_result.content[0].text.contains("MCP Literature"));
}
