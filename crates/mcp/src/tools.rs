use nib_app::*;
use serde_json::json;
use std::sync::Arc;

use crate::protocol::{CallToolResult, ToolDef};

/// Returns definitions for all 38 MCP tools.
pub fn all_tools() -> Vec<ToolDef> {
    vec![
        // 1. Ingest & Extraction
        ToolDef {
            name: "process_pdf".to_string(),
            description: "Parse a PDF file and ingest document into library storage.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "pdf_path": { "type": "string", "description": "Absolute path to PDF file to process." },
                    "path": { "type": "string", "description": "Alias for pdf_path." },
                    "name": { "type": "string", "description": "Optional custom name for the document." },
                    "external": { "type": "boolean", "description": "Track the source at its current path instead of copying it into managed storage." }
                },
                "anyOf": [
                    { "required": ["pdf_path"] },
                    { "required": ["path"] }
                ]
            }),
        },
        ToolDef {
            name: "ingest".to_string(),
            description: "Alias for process_pdf. Ingest document into library storage.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Path to document file to process." },
                    "name": { "type": "string", "description": "Optional custom name." },
                    "external": { "type": "boolean", "description": "Track the source at its current path instead of copying it into managed storage." },
                    "no_enrich": { "type": "boolean", "description": "Disable automatic network enrichment." }
                },
                "required": ["path"]
            }),
        },
        ToolDef {
            name: "analyze_document".to_string(),
            description:
                "Analyze document metadata and run best-effort enrichment without chunking."
                    .to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Path to the document file." },
                    "name": { "type": "string", "description": "Optional document name." },
                    "external": { "type": "boolean", "description": "Track the source at its current path." }
                },
                "required": ["path"]
            }),
        },
        ToolDef {
            name: "chunk_document".to_string(),
            description: "Chunk an analyzed library item and persist its full text chunks."
                .to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "item_id": { "type": "integer", "description": "Library item ID." }
                },
                "required": ["item_id"]
            }),
        },
        ToolDef {
            name: "chunk_status".to_string(),
            description: "List metadata and chunk processing states.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "status": { "type": "string", "description": "Optional chunk status filter." },
                    "limit": { "type": "integer", "description": "Maximum states to return." }
                }
            }),
        },
        // 2. Search
        ToolDef {
            name: "search".to_string(),
            description: "Search library documents via FTS5 BM25 text search.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Search query string." },
                    "top_k": { "type": "integer", "description": "Maximum number of results to return (default: 50)." },
                    "limit": { "type": "integer", "description": "Alias for top_k." }
                },
                "required": ["query"]
            }),
        },
        // 3. Item CRUD & List
        ToolDef {
            name: "list_papers".to_string(),
            description: "List items in the library.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "limit": { "type": "integer", "description": "Maximum items to return." },
                    "offset": { "type": "integer", "description": "Pagination offset." }
                }
            }),
        },
        ToolDef {
            name: "get_paper".to_string(),
            description: "Get a library item by ID.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "id": { "type": "integer", "description": "Library item row ID." },
                    "item_id": { "type": "integer", "description": "Alias for id." }
                }
            }),
        },
        ToolDef {
            name: "delete_paper".to_string(),
            description: "Delete a paper from library by ID.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "id": { "type": "integer", "description": "Library item row ID to delete." },
                    "item_id": { "type": "integer", "description": "Alias for id." }
                }
            }),
        },
        // 4. Import / Export / Cite
        ToolDef {
            name: "export_bibtex".to_string(),
            description: "Export library items to BibTeX format.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "ids": { "type": "array", "items": { "type": "integer" }, "description": "Optional list of item IDs to export." },
                    "item_id": { "type": "integer", "description": "Single item ID." }
                }
            }),
        },
        ToolDef {
            name: "export_zotero_bibtex".to_string(),
            description: "Export library items to Zotero BibTeX with linked attachment paths."
                .to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "ids": { "type": "array", "items": { "type": "integer" }, "description": "Optional list of item IDs to export." },
                    "item_id": { "type": "integer", "description": "Single item ID." }
                }
            }),
        },
        ToolDef {
            name: "export_ris".to_string(),
            description: "Export library items to RIS format.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "ids": { "type": "array", "items": { "type": "integer" }, "description": "Optional list of item IDs to export." },
                    "item_id": { "type": "integer", "description": "Single item ID." }
                }
            }),
        },
        ToolDef {
            name: "export_csl_json".to_string(),
            description: "Export library items to CSL-JSON format.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "ids": { "type": "array", "items": { "type": "integer" }, "description": "Optional list of item IDs to export." },
                    "item_id": { "type": "integer", "description": "Single item ID." }
                }
            }),
        },
        ToolDef {
            name: "cite".to_string(),
            description:
                "Format citation for an item in standard academic styles (apa, mla, chicago, abnt)."
                    .to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "item_id": { "type": "integer", "description": "Item ID." },
                    "style": { "type": "string", "description": "Citation style (apa, mla, chicago, abnt)." }
                },
                "required": ["item_id"]
            }),
        },
        ToolDef {
            name: "enrich_metadata".to_string(),
            description: "Query metadata providers by DOI or title.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "doi": { "type": "string", "description": "Document DOI." },
                    "title": { "type": "string", "description": "Document title." }
                }
            }),
        },
        // 5. Collections
        ToolDef {
            name: "create_collection".to_string(),
            description: "Create a named collection for organizing references.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "name": { "type": "string", "description": "Collection name." },
                    "description": { "type": "string", "description": "Optional description." },
                    "parent_id": { "type": "integer", "description": "Optional parent collection ID." }
                },
                "required": ["name"]
            }),
        },
        ToolDef {
            name: "list_collections".to_string(),
            description: "List all collections.".to_string(),
            input_schema: json!({ "type": "object", "properties": {} }),
        },
        ToolDef {
            name: "add_item_to_collection".to_string(),
            description: "Add a library item to a collection.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "item_id": { "type": "integer", "description": "Library item ID." },
                    "collection_id": { "type": "integer", "description": "Collection ID." }
                },
                "required": ["item_id", "collection_id"]
            }),
        },
        // 6. Tags
        ToolDef {
            name: "create_tag".to_string(),
            description: "Create a new tag.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "name": { "type": "string", "description": "Tag name." }
                },
                "required": ["name"]
            }),
        },
        ToolDef {
            name: "list_tags".to_string(),
            description: "List all tags in the library.".to_string(),
            input_schema: json!({ "type": "object", "properties": {} }),
        },
        ToolDef {
            name: "add_tag_to_item".to_string(),
            description: "Add a tag to a library item.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "item_id": { "type": "integer", "description": "Library item ID." },
                    "tag_id": { "type": "integer", "description": "Tag ID." }
                },
                "required": ["item_id", "tag_id"]
            }),
        },
        // 7. Notes
        ToolDef {
            name: "create_note".to_string(),
            description: "Attach a markdown note to a library item.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "item_id": { "type": "integer", "description": "Library item ID." },
                    "content": { "type": "string", "description": "Markdown note content." }
                },
                "required": ["item_id", "content"]
            }),
        },
        ToolDef {
            name: "list_notes".to_string(),
            description: "List notes for a library item.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "item_id": { "type": "integer", "description": "Library item ID." }
                },
                "required": ["item_id"]
            }),
        },
        // 8. Annotations
        ToolDef {
            name: "create_annotation".to_string(),
            description:
                "Create an annotation with page, highlight, and bounding box on a library item."
                    .to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "item_id": { "type": "integer", "description": "Library item ID." },
                    "page": { "type": "integer", "description": "Page number." },
                    "highlight": { "type": "string", "description": "Highlighted text." },
                    "comment": { "type": "string", "description": "Comment note." },
                    "bbox_json": { "type": "string", "description": "JSON bounding box coordinates." }
                },
                "required": ["item_id"]
            }),
        },
        ToolDef {
            name: "list_annotations".to_string(),
            description: "List annotations for a library item.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "item_id": { "type": "integer", "description": "Library item ID." }
                },
                "required": ["item_id"]
            }),
        },
        // 9. Jobs
        ToolDef {
            name: "list_jobs".to_string(),
            description: "List background jobs.".to_string(),
            input_schema: json!({ "type": "object", "properties": {} }),
        },
        ToolDef {
            name: "get_job".to_string(),
            description: "Get background job details by ID.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "id": { "type": "integer", "description": "Job ID." },
                    "job_id": { "type": "integer", "description": "Alias for id." }
                }
            }),
        },
        // 10. Deduplication & Review
        ToolDef {
            name: "find_duplicates".to_string(),
            description: "Find potential duplicate items in the library.".to_string(),
            input_schema: json!({ "type": "object", "properties": {} }),
        },
        ToolDef {
            name: "merge_items".to_string(),
            description: "Merge duplicate library item into primary item.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "primary_id": { "type": "integer", "description": "Primary library item ID to keep." },
                    "duplicate_id": { "type": "integer", "description": "Duplicate library item ID to merge." }
                },
                "required": ["primary_id", "duplicate_id"]
            }),
        },
        ToolDef {
            name: "preview_filename_proposals".to_string(),
            description: "Preview proposed deterministic filesystem renames.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "item_ids": { "type": "array", "items": { "type": "integer" } },
                    "scope": { "type": "string" },
                    "limit": { "type": "integer" }
                }
            }),
        },
        ToolDef {
            name: "apply_filename_proposals".to_string(),
            description: "Apply selected filename proposals with transactional safety.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "proposal_ids": { "type": "array", "items": { "type": "integer" } },
                    "confirm": { "type": "boolean" }
                },
                "required": ["proposal_ids", "confirm"]
            }),
        },
        ToolDef {
            name: "preview_duplicate_reviews".to_string(),
            description: "Generate review records for candidate duplicates.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "limit": { "type": "integer" }
                }
            }),
        },
        ToolDef {
            name: "list_duplicate_reviews".to_string(),
            description: "List duplicate reviews by status.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "status": { "type": "string" },
                    "limit": { "type": "integer" }
                }
            }),
        },
        ToolDef {
            name: "get_duplicate_review".to_string(),
            description: "Get duplicate review record by ID.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "id": { "type": "integer" },
                    "review_id": { "type": "integer" }
                }
            }),
        },
        ToolDef {
            name: "resolve_duplicate_review".to_string(),
            description: "Resolve duplicate review decision safely.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "review_id": { "type": "integer" },
                    "decision": { "type": "string" },
                    "confirm": { "type": "boolean" },
                    "expected_left_version": { "type": "integer" },
                    "expected_right_version": { "type": "integer" }
                },
                "required": ["review_id", "decision", "confirm"]
            }),
        },
        ToolDef {
            name: "file_operation_status".to_string(),
            description: "Check file operation status by operation ID.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "operation_id": { "type": "string" }
                },
                "required": ["operation_id"]
            }),
        },
        // 11. System & Hardware
        ToolDef {
            name: "status".to_string(),
            description: "Get overall system health and status.".to_string(),
            input_schema: json!({ "type": "object", "properties": {} }),
        },
        ToolDef {
            name: "hardware_info".to_string(),
            description: "Get system hardware, CPU, memory, and runtime statistics.".to_string(),
            input_schema: json!({ "type": "object", "properties": {} }),
        },
    ]
}

use std::future::Future;

async fn json_call<T, F>(future: F) -> CallToolResult
where
    T: serde::Serialize,
    F: Future<Output = Result<T, nib_app::AppError>>,
{
    match future.await {
        Ok(value) => CallToolResult::json(&value),
        Err(error) => CallToolResult::error(error.to_string()),
    }
}

fn arg_i64(args: &serde_json::Value, names: &[&str]) -> Option<i64> {
    names
        .iter()
        .find_map(|name| args.get(*name).and_then(|value| value.as_i64()))
}

fn arg_ids(args: &serde_json::Value) -> Vec<i64> {
    args.get("ids")
        .and_then(|value| value.as_array())
        .map(|values| values.iter().filter_map(|value| value.as_i64()).collect())
        .or_else(|| arg_i64(args, &["item_id"]).map(|id| vec![id]))
        .unwrap_or_default()
}

fn parse_scope(value: Option<&str>) -> SearchScope {
    match value.unwrap_or("both").to_ascii_lowercase().as_str() {
        "items" => SearchScope::Items,
        "chunks" => SearchScope::Chunks,
        _ => SearchScope::Both,
    }
}

/// Execute a tool call on the asynchronous application service.
pub async fn execute_tool(
    svc: &Arc<dyn Service>,
    name: &str,
    args: Option<&serde_json::Value>,
) -> CallToolResult {
    let empty = json!({});
    let args = args.unwrap_or(&empty);

    match name {
        "process_pdf" | "ingest" => {
            let Some(path) = args
                .get("pdf_path")
                .or_else(|| args.get("path"))
                .and_then(|value| value.as_str())
            else {
                return CallToolResult::error("path or pdf_path is required");
            };
            let name = args
                .get("name")
                .and_then(|value| value.as_str())
                .filter(|value| !value.trim().is_empty())
                .map(ToString::to_string)
                .unwrap_or_else(|| {
                    std::path::Path::new(path)
                        .file_name()
                        .and_then(|value| value.to_str())
                        .unwrap_or("document")
                        .to_string()
                });
            json_call(
                svc.ingest(IngestRequest {
                    name,
                    path: Some(path.to_string()),
                    content: None,
                    external: args
                        .get("external")
                        .and_then(|value| value.as_bool())
                        .unwrap_or(false),
                    no_enrich: args
                        .get("no_enrich")
                        .and_then(|value| value.as_bool())
                        .unwrap_or(false),
                }),
            )
            .await
        }
        "analyze_document" => {
            let Some(path) = args.get("path").and_then(|value| value.as_str()) else {
                return CallToolResult::error("path is required");
            };
            let name = args
                .get("name")
                .and_then(|value| value.as_str())
                .filter(|value| !value.trim().is_empty())
                .map(ToString::to_string)
                .unwrap_or_else(|| {
                    std::path::Path::new(path)
                        .file_name()
                        .and_then(|value| value.to_str())
                        .unwrap_or("document")
                        .to_string()
                });
            json_call(
                svc.analyze(IngestRequest {
                    name,
                    path: Some(path.to_string()),
                    content: None,
                    external: args
                        .get("external")
                        .and_then(|value| value.as_bool())
                        .unwrap_or(false),
                    no_enrich: false,
                }),
            )
            .await
        }
        "chunk_document" => match arg_i64(args, &["item_id"]) {
            Some(id) => json_call(svc.chunk_item(id)).await,
            None => CallToolResult::error("item_id is required"),
        },
        "chunk_status" => {
            let status = args.get("status").and_then(|value| value.as_str());
            let limit = args
                .get("limit")
                .and_then(|value| value.as_u64())
                .unwrap_or(50) as usize;
            json_call(svc.list_processing_states(status, limit)).await
        }
        "search" => {
            let Some(query) = args.get("query").and_then(|value| value.as_str()) else {
                return CallToolResult::error("query is required");
            };
            let limit = args
                .get("top_k")
                .or_else(|| args.get("limit"))
                .and_then(|value| value.as_u64())
                .unwrap_or(50) as usize;
            json_call(svc.search(SearchQuery {
                query: query.to_string(),
                scope: parse_scope(args.get("scope").and_then(|value| value.as_str())),
                filter: SearchFilter::default(),
                page: Pagination { limit, offset: 0 },
            }))
            .await
        }
        "list_papers" => {
            let limit = args
                .get("limit")
                .and_then(|value| value.as_u64())
                .unwrap_or(50) as usize;
            let offset = args
                .get("offset")
                .and_then(|value| value.as_u64())
                .unwrap_or(0) as usize;
            json_call(svc.list_items(Pagination { limit, offset })).await
        }
        "get_paper" => match arg_i64(args, &["id", "item_id"]) {
            Some(id) => match svc.get_item(id).await {
                Ok(Some(item)) => CallToolResult::json(&item),
                Ok(None) => CallToolResult::error(format!("item {id} not found")),
                Err(error) => CallToolResult::error(error.to_string()),
            },
            None => CallToolResult::error("id is required"),
        },
        "delete_paper" => match arg_i64(args, &["id", "item_id"]) {
            Some(id) => match svc.delete_item(id).await {
                Ok(true) => CallToolResult::json(&json!({"status": "deleted", "id": id})),
                Ok(false) => CallToolResult::error(format!("item {id} not found")),
                Err(error) => CallToolResult::error(error.to_string()),
            },
            None => CallToolResult::error("id is required"),
        },
        "export_bibtex" | "export_zotero_bibtex" | "export_ris" | "export_csl_json" => {
            let format = match name {
                "export_bibtex" => "bibtex",
                "export_zotero_bibtex" => "zotero-bibtex",
                "export_ris" => "ris",
                _ => "csl-json",
            };
            match svc
                .export_items(ExportRequest {
                    format: format.to_string(),
                    item_ids: arg_ids(args),
                })
                .await
            {
                Ok(result) => CallToolResult::text(result.content),
                Err(error) => CallToolResult::error(error.to_string()),
            }
        }
        "cite" => match arg_i64(args, &["item_id"]) {
            Some(item_id) => {
                let style = args
                    .get("style")
                    .and_then(|value| value.as_str())
                    .unwrap_or("apa")
                    .to_string();
                match svc.cite_item(CiteRequest { item_id, style }).await {
                    Ok(result) => CallToolResult::text(result.citation),
                    Err(error) => CallToolResult::error(error.to_string()),
                }
            }
            None => CallToolResult::error("item_id is required"),
        },
        "enrich_metadata" => {
            json_call(
                svc.enrich_metadata(EnrichMetadataRequest {
                    doi: args
                        .get("doi")
                        .and_then(|value| value.as_str())
                        .unwrap_or_default()
                        .to_string(),
                    title: args
                        .get("title")
                        .and_then(|value| value.as_str())
                        .unwrap_or_default()
                        .to_string(),
                }),
            )
            .await
        }
        "create_collection" => {
            let Some(name) = args.get("name").and_then(|value| value.as_str()) else {
                return CallToolResult::error("name is required");
            };
            json_call(
                svc.create_collection(CollectionInput {
                    name: name.to_string(),
                    description: args
                        .get("description")
                        .and_then(|value| value.as_str())
                        .map(ToString::to_string),
                    parent_id: args.get("parent_id").and_then(|value| value.as_i64()),
                }),
            )
            .await
        }
        "list_collections" => json_call(svc.list_collections()).await,
        "add_item_to_collection" => {
            let item_id = args.get("item_id").and_then(|value| value.as_i64());
            let collection_id = args.get("collection_id").and_then(|value| value.as_i64());
            match (item_id, collection_id) {
                (Some(item_id), Some(collection_id)) => {
                    match svc.add_item_to_collection(item_id, collection_id).await {
                        Ok(()) => CallToolResult::json(
                            &json!({"status": "added", "item_id": item_id, "collection_id": collection_id}),
                        ),
                        Err(error) => CallToolResult::error(error.to_string()),
                    }
                }
                _ => CallToolResult::error("item_id and collection_id are required"),
            }
        }
        "create_tag" => {
            let Some(name) = args.get("name").and_then(|value| value.as_str()) else {
                return CallToolResult::error("name is required");
            };
            json_call(svc.create_tag(name)).await
        }
        "list_tags" => json_call(svc.list_tags()).await,
        "add_tag_to_item" => {
            let item_id = args.get("item_id").and_then(|value| value.as_i64());
            let tag_id = args.get("tag_id").and_then(|value| value.as_i64());
            match (item_id, tag_id) {
                (Some(item_id), Some(tag_id)) => match svc.add_tag_to_item(item_id, tag_id).await {
                    Ok(()) => CallToolResult::json(
                        &json!({"status": "added", "item_id": item_id, "tag_id": tag_id}),
                    ),
                    Err(error) => CallToolResult::error(error.to_string()),
                },
                _ => CallToolResult::error("item_id and tag_id are required"),
            }
        }
        "create_note" => {
            let item_id = args.get("item_id").and_then(|value| value.as_i64());
            let content = args.get("content").and_then(|value| value.as_str());
            match (item_id, content) {
                (Some(item_id), Some(content)) => {
                    json_call(svc.create_note(NoteInput {
                        item_id,
                        content: content.to_string(),
                    }))
                    .await
                }
                _ => CallToolResult::error("item_id and content are required"),
            }
        }
        "list_notes" => match arg_i64(args, &["item_id"]) {
            Some(item_id) => json_call(svc.list_notes_for_item(item_id)).await,
            None => CallToolResult::error("item_id is required"),
        },
        "create_annotation" => match arg_i64(args, &["item_id"]) {
            Some(item_id) => {
                json_call(
                    svc.create_annotation(AnnotationInput {
                        item_id,
                        page: args.get("page").and_then(|value| value.as_i64()),
                        highlight: args
                            .get("highlight")
                            .and_then(|value| value.as_str())
                            .map(ToString::to_string),
                        comment: args
                            .get("comment")
                            .and_then(|value| value.as_str())
                            .map(ToString::to_string),
                        bbox_json: args
                            .get("bbox_json")
                            .and_then(|value| value.as_str())
                            .map(ToString::to_string),
                    }),
                )
                .await
            }
            None => CallToolResult::error("item_id is required"),
        },
        "list_annotations" => match arg_i64(args, &["item_id"]) {
            Some(item_id) => json_call(svc.list_annotations_for_item(item_id)).await,
            None => CallToolResult::error("item_id is required"),
        },
        "list_jobs" => json_call(svc.list_jobs()).await,
        "get_job" => match arg_i64(args, &["id", "job_id"]) {
            Some(id) => match svc.get_job(id).await {
                Ok(Some(job)) => CallToolResult::json(&job),
                Ok(None) => CallToolResult::error(format!("job {id} not found")),
                Err(error) => CallToolResult::error(error.to_string()),
            },
            None => CallToolResult::error("id is required"),
        },
        "find_duplicates" => json_call(svc.find_duplicates()).await,
        "merge_items" => {
            let primary = arg_i64(args, &["primary_id", "primary_item_id"]);
            let duplicate = arg_i64(args, &["duplicate_id", "duplicate_item_id"]);
            match (primary, duplicate) {
                (Some(primary), Some(duplicate)) => {
                    json_call(svc.merge_items(primary, duplicate)).await
                }
                _ => CallToolResult::error("primary_id and duplicate_id are required"),
            }
        }
        "preview_filename_proposals" => {
            json_call(
                svc.preview_filename_proposals(FilenameProposalPreviewRequest {
                    item_ids: args
                        .get("item_ids")
                        .and_then(|value| value.as_array())
                        .map(|values| values.iter().filter_map(|value| value.as_i64()).collect())
                        .unwrap_or_default(),
                    scope: args
                        .get("scope")
                        .and_then(|value| value.as_str())
                        .map(ToString::to_string),
                    limit: args
                        .get("limit")
                        .and_then(|value| value.as_u64())
                        .unwrap_or(50) as usize,
                }),
            )
            .await
        }
        "apply_filename_proposals" => {
            json_call(
                svc.apply_filename_proposals(FilenameProposalApplyRequest {
                    proposal_ids: args
                        .get("proposal_ids")
                        .and_then(|value| value.as_array())
                        .map(|values| values.iter().filter_map(|value| value.as_i64()).collect())
                        .unwrap_or_default(),
                    confirm: args
                        .get("confirm")
                        .and_then(|value| value.as_bool())
                        .unwrap_or(false),
                }),
            )
            .await
        }
        "preview_duplicate_reviews" | "list_duplicate_reviews" => {
            let limit = args
                .get("limit")
                .and_then(|value| value.as_u64())
                .unwrap_or(50) as usize;
            match svc.preview_duplicate_reviews(limit).await {
                Ok(mut reviews) => {
                    if name == "list_duplicate_reviews" {
                        if let Some(status) = args.get("status").and_then(|value| value.as_str()) {
                            reviews.retain(|review| review.status == status);
                        }
                    }
                    CallToolResult::json(&reviews)
                }
                Err(error) => CallToolResult::error(error.to_string()),
            }
        }
        "get_duplicate_review" => match arg_i64(args, &["id", "review_id"]) {
            Some(id) => match svc.get_duplicate_review(id).await {
                Ok(Some(review)) => CallToolResult::json(&review),
                Ok(None) => CallToolResult::error(format!("duplicate review {id} not found")),
                Err(error) => CallToolResult::error(error.to_string()),
            },
            None => CallToolResult::error("id is required"),
        },
        "resolve_duplicate_review" => {
            let Some(review_id) = arg_i64(args, &["review_id", "id"]) else {
                return CallToolResult::error("review_id is required");
            };
            json_call(
                svc.resolve_duplicate_review(DuplicateResolutionRequest {
                    review_id,
                    decision: args
                        .get("decision")
                        .and_then(|value| value.as_str())
                        .unwrap_or("keep_left")
                        .to_string(),
                    confirm: args
                        .get("confirm")
                        .and_then(|value| value.as_bool())
                        .unwrap_or(false),
                    expected_left_version: args
                        .get("expected_left_version")
                        .and_then(|value| value.as_i64())
                        .unwrap_or(1),
                    expected_right_version: args
                        .get("expected_right_version")
                        .and_then(|value| value.as_i64())
                        .unwrap_or(1),
                }),
            )
            .await
        }
        "file_operation_status" => {
            let Some(operation_id) = args.get("operation_id").and_then(|value| value.as_str())
            else {
                return CallToolResult::error("operation_id is required");
            };
            match svc.get_file_operation(operation_id).await {
                Ok(Some(status)) => CallToolResult::json(&status),
                Ok(None) => {
                    CallToolResult::error(format!("file operation {operation_id} not found"))
                }
                Err(error) => CallToolResult::error(error.to_string()),
            }
        }
        "status" => json_call(svc.health()).await,
        "hardware_info" => CallToolResult::json(&json!({
            "os": std::env::consts::OS,
            "arch": std::env::consts::ARCH,
            "version": "1.0.0",
            "threads": std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1),
            "search_engine": "SQLite FTS5 BM25"
        })),
        unknown => CallToolResult::error(format!("unknown tool: {unknown}")),
    }
}
