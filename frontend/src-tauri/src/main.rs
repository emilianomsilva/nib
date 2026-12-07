#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use base64::Engine as _;
use nib_app::*;
use nib_etl::metadata::CanonicalMetadata;
use nib_httpapi::dto::{
    to_annotation_dto, to_attachment_dto, to_citation_edge_dto, to_collection_dto, to_item_dto,
    to_job_dto, to_note_dto, to_tag_dto,
};
use serde::Serialize;
use serde_json::{json, Value};
use tauri::{Manager, RunEvent, State};
use tauri_plugin_dialog::DialogExt;

struct DesktopState {
    svc: Arc<dyn Service>,
    worker_cancel: tokio::sync::watch::Sender<bool>,
    _worker_rt: tokio::runtime::Runtime,
}

#[derive(Debug, Serialize)]
struct BridgeError {
    status: u16,
    code: String,
    message: String,
}

impl BridgeError {
    fn bad(message: impl Into<String>) -> Self {
        Self {
            status: 400,
            code: "INVALID_INPUT".into(),
            message: message.into(),
        }
    }

    fn not_found(message: impl Into<String>) -> Self {
        Self {
            status: 404,
            code: "NOT_FOUND".into(),
            message: message.into(),
        }
    }
}

impl From<AppError> for BridgeError {
    fn from(err: AppError) -> Self {
        let (status, code, message) = match err {
            AppError::NotFound(msg) => (404, "NOT_FOUND", msg),
            AppError::InvalidInput(msg) => (400, "INVALID_INPUT", msg),
            AppError::PayloadTooLarge(msg) => (413, "PAYLOAD_TOO_LARGE", msg),
            AppError::AlreadyExists(msg) => (409, "ALREADY_EXISTS", msg),
            AppError::Conflict(msg) => (409, "VERSION_CONFLICT", msg),
            AppError::ConfirmationRequired => (
                400,
                "CONFIRMATION_REQUIRED",
                "explicit confirmation is required".to_string(),
            ),
            AppError::PathConflict(msg) => (409, "PATH_CONFLICT", msg),
            AppError::FileChanged(msg) => (409, "FILE_CHANGED", msg),
            AppError::SearchIndexRebuilding => (
                503,
                "SEARCH_INDEX_REBUILDING",
                "search index is rebuilding; retry shortly".to_string(),
            ),
            AppError::RecoveryRequired(msg) => (409, "RECOVERY_REQUIRED", msg),
            other => (500, "INTERNAL_ERROR", other.to_string()),
        };
        Self {
            status,
            code: code.to_string(),
            message,
        }
    }
}

impl From<serde_json::Error> for BridgeError {
    fn from(err: serde_json::Error) -> Self {
        Self {
            status: 500,
            code: "INTERNAL_ERROR".into(),
            message: err.to_string(),
        }
    }
}

#[tauri::command]
async fn bridge(
    state: State<'_, DesktopState>,
    method: String,
    path: String,
    body: Option<Value>,
) -> Result<Value, BridgeError> {
    let data = dispatch(&*state.svc, &method, &path, body).await?;
    Ok(json!({ "ok": true, "data": data }))
}

#[tauri::command]
async fn pick_folders(app: tauri::AppHandle) -> Result<Vec<String>, String> {
    let Some(paths) = app
        .dialog()
        .file()
        .set_title("Select folders to index")
        .blocking_pick_folders()
    else {
        return Ok(Vec::new());
    };

    paths
        .into_iter()
        .map(|path| {
            path.into_path()
                .map(|path| path.to_string_lossy().into_owned())
                .map_err(|error| error.to_string())
        })
        .collect()
}

#[tauri::command]
async fn pick_files(app: tauri::AppHandle) -> Result<Vec<String>, String> {
    let Some(paths) = app
        .dialog()
        .file()
        .set_title("Select files to index")
        .blocking_pick_files()
    else {
        return Ok(Vec::new());
    };

    paths
        .into_iter()
        .map(|path| {
            path.into_path()
                .map(|path| path.to_string_lossy().into_owned())
                .map_err(|error| error.to_string())
        })
        .collect()
}

async fn dispatch(
    svc: &dyn Service,
    method: &str,
    raw_path: &str,
    body: Option<Value>,
) -> Result<Value, BridgeError> {
    let (path, query_raw) = raw_path.split_once('?').unwrap_or((raw_path, ""));
    let query = parse_query(query_raw);
    let segs: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();

    match (method, segs.as_slice()) {
        // ── Health & System ────────────────────────────────────────────────
        ("GET", ["health"]) => {
            let health = svc.health().await?;
            Ok(json!({
                "status": health.status,
                "version": health.version,
                "etl_reachable": health.etl_reachable,
                "enrichment_available": health.enrichment_available,
                "max_upload_bytes": health.max_upload_bytes,
                "search_index_status": health.search_index_status,
                "database_info": {
                    "path": health.database_info.path,
                    "status": health.database_info.status,
                },
            }))
        }
        ("GET", ["schema"]) => Ok(serde_json::to_value(svc.get_schema().await?)?),
        ("GET", ["metrics"]) => Ok(json!("")),
        ("GET", ["stats"]) => Ok(serde_json::to_value(svc.stats().await?)?),
        ("GET", ["database", "revision"]) => {
            Ok(json!({ "revision": svc.database_revision().await? }))
        }
        ("GET", ["backup", "export"]) => Ok(json!(
            base64::engine::general_purpose::STANDARD.encode(svc.export_backup().await?)
        )),

        // ── Library Items ─────────────────────────────────────────────────
        ("GET", ["items", "page"]) => {
            let page = svc.query_items(library_query(&query)?).await?;
            Ok(json!({
                "items": page.items.into_iter().map(to_item_dto).collect::<Vec<_>>(),
                "next_cursor": page.next_cursor,
                "has_more": page.has_more,
                "total_count": page.total_count,
            }))
        }
        ("GET", ["trash"]) => {
            let items = svc.list_trashed_items().await?;
            Ok(serde_json::to_value(
                items.into_iter().map(to_item_dto).collect::<Vec<_>>(),
            )?)
        }
        ("GET", ["items"]) => {
            let page = svc.query_items(library_query(&query)?).await?;
            Ok(json!({
                "items": page.items.into_iter().map(to_item_dto).collect::<Vec<_>>(),
                "next_cursor": page.next_cursor,
                "has_more": page.has_more,
                "total_count": page.total_count,
            }))
        }
        ("POST", ["items"]) => {
            let input = to_item_input(obj(&body))?;
            Ok(serde_json::to_value(to_item_dto(
                svc.create_item(input).await?,
            ))?)
        }
        ("GET", ["items", id]) => {
            let id = parse_id(id)?;
            let item = svc
                .get_item(id)
                .await?
                .ok_or_else(|| BridgeError::not_found(format!("item {id}")))?;
            Ok(serde_json::to_value(to_item_dto(item))?)
        }
        ("PUT", ["items", id]) => {
            let id = parse_id(id)?;
            let input = to_item_input(obj(&body))?;
            let expected_version = input.expected_version;
            let item = svc
                .update_item_versioned(id, input, expected_version)
                .await?;
            Ok(serde_json::to_value(to_item_dto(item))?)
        }
        ("DELETE", ["items", id]) => {
            let id = parse_id(id)?;
            if !svc.delete_item(id).await? {
                return Err(BridgeError::not_found(format!("item {id}")));
            }
            Ok(Value::Null)
        }
        ("POST", ["items", id, "trash"]) => {
            if !svc.trash_item(parse_id(id)?).await? {
                return Err(BridgeError::not_found(format!("active item {id}")));
            }
            Ok(Value::Null)
        }
        ("POST", ["items", id, "restore"]) => {
            if !svc.restore_item(parse_id(id)?).await? {
                return Err(BridgeError::not_found(format!("trashed item {id}")));
            }
            Ok(Value::Null)
        }
        ("GET", ["items", id, "metadata"]) => {
            let id = parse_id(id)?;
            Ok(serde_json::to_value(svc.get_item_metadata(id).await?)?)
        }
        ("PUT", ["items", id, "metadata"]) => {
            let id = parse_id(id)?;
            let payload = obj(&body);
            let expected_version = payload.get("expected_version").and_then(Value::as_i64);
            let metadata = payload
                .get("metadata")
                .ok_or_else(|| BridgeError::bad("metadata payload missing"))?;
            let metadata: CanonicalMetadata = serde_json::from_value(metadata.clone())
                .map_err(|e| BridgeError::bad(e.to_string()))?;
            let (item, updated) = svc
                .update_item_metadata(id, &metadata, expected_version)
                .await?;
            Ok(json!({ "item": to_item_dto(item), "metadata": updated }))
        }

        // ── Collections ───────────────────────────────────────────────────
        ("GET", ["collections"]) => {
            let list = svc.list_collections().await?;
            Ok(serde_json::to_value(
                list.into_iter().map(to_collection_dto).collect::<Vec<_>>(),
            )?)
        }
        ("POST", ["collections"]) => {
            let payload = obj(&body);
            let input = CollectionInput {
                name: opt_str(payload, "name").unwrap_or_default(),
                description: opt_str(payload, "description"),
                parent_id: opt_i64(payload, "parent_id"),
            };
            let col = svc.create_collection(input).await?;
            Ok(serde_json::to_value(to_collection_dto(col))?)
        }
        ("GET", ["collections", id]) => {
            let id = parse_id(id)?;
            let col = svc
                .get_collection(id)
                .await?
                .ok_or_else(|| BridgeError::not_found(format!("collection {id}")))?;
            Ok(serde_json::to_value(to_collection_dto(col))?)
        }
        ("DELETE", ["collections", id]) => {
            let id = parse_id(id)?;
            if !svc.delete_collection(id).await? {
                return Err(BridgeError::not_found(format!("collection {id}")));
            }
            Ok(Value::Null)
        }
        ("POST", ["collections", id, "items", item_id]) => {
            svc.add_item_to_collection(parse_id(item_id)?, parse_id(id)?)
                .await?;
            Ok(json!({ "status": "ok" }))
        }
        ("DELETE", ["collections", id, "items", item_id]) => {
            svc.remove_item_from_collection(parse_id(item_id)?, parse_id(id)?)
                .await?;
            Ok(Value::Null)
        }
        ("GET", ["items", id, "collections"]) => {
            let list = svc.list_item_collections(parse_id(id)?).await?;
            Ok(serde_json::to_value(
                list.into_iter().map(to_collection_dto).collect::<Vec<_>>(),
            )?)
        }

        // ── Tags ──────────────────────────────────────────────────────────
        ("GET", ["tags"]) => {
            let list = svc.list_tags().await?;
            Ok(serde_json::to_value(
                list.into_iter().map(to_tag_dto).collect::<Vec<_>>(),
            )?)
        }
        ("POST", ["tags"]) => {
            let payload = obj(&body);
            let name = opt_str(payload, "name").unwrap_or_default();
            if name.trim().is_empty() {
                return Err(BridgeError::bad("tag name cannot be empty"));
            }
            let tag = svc.create_tag(&name).await?;
            Ok(serde_json::to_value(to_tag_dto(tag))?)
        }
        ("DELETE", ["tags", id]) => {
            let id = parse_id(id)?;
            if !svc.delete_tag(id).await? {
                return Err(BridgeError::not_found(format!("tag {id}")));
            }
            Ok(Value::Null)
        }
        ("POST", ["items", id, "tags", tag_id]) => {
            svc.add_tag_to_item(parse_id(id)?, parse_id(tag_id)?)
                .await?;
            Ok(json!({ "status": "ok" }))
        }
        ("DELETE", ["items", id, "tags", tag_id]) => {
            svc.remove_tag_from_item(parse_id(id)?, parse_id(tag_id)?)
                .await?;
            Ok(Value::Null)
        }
        ("GET", ["items", id, "tags"]) => {
            let list = svc.list_item_tags(parse_id(id)?).await?;
            Ok(serde_json::to_value(
                list.into_iter().map(to_tag_dto).collect::<Vec<_>>(),
            )?)
        }

        // ── Notes ──────────────────────────────────────────────────────────
        ("GET", ["notes"]) => {
            let item_id = required_i64(&query, "item_id")?;
            let list = svc.list_notes_for_item(item_id).await?;
            Ok(serde_json::to_value(
                list.into_iter().map(to_note_dto).collect::<Vec<_>>(),
            )?)
        }
        ("POST", ["notes"]) => {
            let payload = obj(&body);
            let input = NoteInput {
                item_id: opt_i64(payload, "item_id")
                    .ok_or_else(|| BridgeError::bad("item_id required"))?,
                content: opt_str(payload, "content").unwrap_or_default(),
            };
            let note = svc.create_note(input).await?;
            Ok(serde_json::to_value(to_note_dto(note))?)
        }
        ("GET", ["notes", id]) => {
            let id = parse_id(id)?;
            let note = svc
                .get_note(id)
                .await?
                .ok_or_else(|| BridgeError::not_found(format!("note {id}")))?;
            Ok(serde_json::to_value(to_note_dto(note))?)
        }
        ("PUT", ["notes", id]) => {
            let payload = obj(&body);
            let content = opt_str(payload, "content").unwrap_or_default();
            let note = svc.update_note(parse_id(id)?, &content).await?;
            Ok(serde_json::to_value(to_note_dto(note))?)
        }
        ("DELETE", ["notes", id]) => {
            let id = parse_id(id)?;
            if !svc.delete_note(id).await? {
                return Err(BridgeError::not_found(format!("note {id}")));
            }
            Ok(Value::Null)
        }

        // ── Annotations ───────────────────────────────────────────────────
        ("GET", ["annotations"]) => {
            let item_id = required_i64(&query, "item_id")?;
            let list = svc.list_annotations_for_item(item_id).await?;
            Ok(serde_json::to_value(
                list.into_iter().map(to_annotation_dto).collect::<Vec<_>>(),
            )?)
        }
        ("POST", ["annotations"]) => {
            let payload = obj(&body);
            let input = AnnotationInput {
                item_id: opt_i64(payload, "item_id")
                    .ok_or_else(|| BridgeError::bad("item_id required"))?,
                page: opt_i64(payload, "page"),
                highlight: opt_str(payload, "highlight"),
                comment: opt_str(payload, "comment"),
                bbox_json: opt_str(payload, "bbox_json"),
            };
            let ann = svc.create_annotation(input).await?;
            Ok(serde_json::to_value(to_annotation_dto(ann))?)
        }
        ("DELETE", ["annotations", id]) => {
            let id = parse_id(id)?;
            if !svc.delete_annotation(id).await? {
                return Err(BridgeError::not_found(format!("annotation {id}")));
            }
            Ok(Value::Null)
        }

        // ── Citations ─────────────────────────────────────────────────────
        ("GET", ["citations"]) => {
            let item_id = required_i64(&query, "item_id")?;
            let list = svc.list_citations_for_item(item_id).await?;
            Ok(serde_json::to_value(
                list.into_iter()
                    .map(to_citation_edge_dto)
                    .collect::<Vec<_>>(),
            )?)
        }
        ("POST", ["citations"]) => {
            let payload = obj(&body);
            let citing = opt_i64(payload, "citing_item_id")
                .ok_or_else(|| BridgeError::bad("citing_item_id required"))?;
            let cited = opt_i64(payload, "cited_item_id")
                .ok_or_else(|| BridgeError::bad("cited_item_id required"))?;
            let edge = svc.create_citation_edge(citing, cited).await?;
            Ok(serde_json::to_value(to_citation_edge_dto(edge))?)
        }
        ("DELETE", ["citations", id]) => {
            let id = parse_id(id)?;
            if !svc.delete_citation_edge(id).await? {
                return Err(BridgeError::not_found(format!("citation {id}")));
            }
            Ok(Value::Null)
        }

        // ── Attachments & Chunks ──────────────────────────────────────────
        ("GET", ["items", id, "attachments"]) => {
            let list = svc.list_attachments(parse_id(id)?).await?;
            Ok(serde_json::to_value(
                list.into_iter().map(to_attachment_dto).collect::<Vec<_>>(),
            )?)
        }
        ("POST", ["items", id, "attachments"]) => {
            let item_id = parse_id(id)?;
            let (name, bytes) = decode_file_payload(body.as_ref())?;
            if bytes.is_empty() {
                return Err(BridgeError::bad("attachment content is empty"));
            }
            let result = svc.upload_attachment(item_id, &name, &bytes).await?;
            Ok(serde_json::to_value(to_attachment_dto(result.attachment))?)
        }
        ("GET", ["attachments", id]) => {
            let id = parse_id(id)?;
            let att = svc
                .get_attachment(id)
                .await?
                .ok_or_else(|| BridgeError::not_found(format!("attachment {id}")))?;
            Ok(serde_json::to_value(to_attachment_dto(att))?)
        }
        ("DELETE", ["attachments", id]) => {
            let id = parse_id(id)?;
            if !svc.delete_attachment(id).await? {
                return Err(BridgeError::not_found(format!("attachment {id}")));
            }
            Ok(Value::Null)
        }
        ("POST", ["attachments", id, "open"]) => {
            svc.open_attachment(parse_id(id)?).await?;
            Ok(json!({ "status": "ok" }))
        }
        ("GET", ["items", id, "chunks"]) => {
            let after = query.get("after").and_then(|v| v.parse().ok()).unwrap_or(0);
            let limit = query
                .get("limit")
                .and_then(|v| v.parse().ok())
                .unwrap_or(50);
            let page = svc.list_item_chunks(parse_id(id)?, after, limit).await?;
            Ok(json!({
                "chunks": page.chunks,
                "has_more": page.has_more,
                "next_after": page.next_after,
            }))
        }
        ("GET", ["chunks", id]) => {
            let id = parse_id(id)?;
            let chunk = svc
                .get_chunk(id)
                .await?
                .ok_or_else(|| BridgeError::not_found(format!("chunk {id}")))?;
            Ok(serde_json::to_value(chunk)?)
        }

        // ── Processing ────────────────────────────────────────────────────
        ("POST", ["items", id, "chunk"]) => {
            let job = svc
                .queue_chunking(parse_id(id)?)
                .await?
                .ok_or_else(|| BridgeError::bad("item already queued or unavailable"))?;
            Ok(serde_json::to_value(to_job_dto(job))?)
        }
        ("GET", ["items", id, "processing"]) => {
            let state = svc
                .get_processing_state(parse_id(id)?)
                .await?
                .ok_or_else(|| BridgeError::not_found("processing state"))?;
            Ok(serde_json::to_value(state)?)
        }
        ("GET", ["processing"]) => {
            let status = query.get("status").map(String::as_str);
            let limit = query
                .get("limit")
                .and_then(|v| v.parse().ok())
                .unwrap_or(50);
            let list = svc.list_processing_states(status, limit).await?;
            Ok(serde_json::to_value(list)?)
        }

        // ── Search ────────────────────────────────────────────────────────
        ("POST", ["search"]) => {
            let req = parse_search_query(obj(&body))?;
            Ok(serde_json::to_value(svc.search(req).await?)?)
        }
        ("POST", ["search", "rebuild"]) => {
            svc.rebuild_fts().await?;
            Ok(json!({
                "status": "ok",
                "message": "derived metadata index rebuilt successfully"
            }))
        }
        ("POST", ["search", "reindex"]) => {
            svc.rebuild_fts().await?;
            Ok(json!({ "status": "ok", "message": "reindexed all items" }))
        }

        // ── Saved Searches ────────────────────────────────────────────────
        ("GET", ["saved-searches"]) => {
            let list = svc.list_saved_searches().await?;
            let dtos = list
                .into_iter()
                .map(to_saved_search_value)
                .collect::<Result<Vec<_>, _>>()?;
            Ok(json!(dtos))
        }
        ("POST", ["saved-searches"]) => {
            let payload = obj(&body);
            let name = opt_str(payload, "name").unwrap_or_default();
            if name.trim().is_empty() {
                return Err(BridgeError::bad("saved search name cannot be empty"));
            }
            let query = payload
                .get("query")
                .ok_or_else(|| BridgeError::bad("query required"))?;
            let saved = svc
                .create_saved_search(&name, parse_search_query(query)?)
                .await?;
            Ok(to_saved_search_value(saved)?)
        }
        ("DELETE", ["saved-searches", id]) => {
            let id = parse_id(id)?;
            if !svc.delete_saved_search(id).await? {
                return Err(BridgeError::not_found(format!("saved search {id}")));
            }
            Ok(Value::Null)
        }

        // ── Enrichment ────────────────────────────────────────────────────
        ("GET", ["enrichment", "providers"]) => {
            let providers = svc.get_enrichment_providers().await?;
            Ok(json!({ "canonical_provider": "openalex", "providers": providers }))
        }
        ("POST", ["items", id, "enrichment", "preview"]) => {
            let payload = obj(&body);
            let req = EnrichmentPreviewRequest {
                item_id: parse_id(id)?,
                provider: opt_str(payload, "provider"),
            };
            Ok(serde_json::to_value(svc.preview_enrichment(req).await?)?)
        }
        ("POST", ["items", id, "enrichment", "apply"]) => {
            let payload = obj(&body);
            let mut req: EnrichmentApplyRequest = serde_json::from_value(payload.clone())
                .map_err(|e| BridgeError::bad(e.to_string()))?;
            req.item_id = parse_id(id)?;
            Ok(serde_json::to_value(svc.apply_enrichment(req).await?)?)
        }
        ("GET", ["items", id, "enrichment", "history"]) => {
            let limit = query
                .get("limit")
                .and_then(|v| v.parse().ok())
                .unwrap_or(20);
            let rows = svc.enrichment_history(parse_id(id)?, limit).await?;
            Ok(serde_json::to_value(rows)?)
        }
        ("POST", ["enrich"]) => {
            let payload = obj(&body);
            let req: EnrichMetadataRequest = serde_json::from_value(payload.clone())
                .map_err(|e| BridgeError::bad(e.to_string()))?;
            Ok(serde_json::to_value(svc.enrich_metadata(req).await?)?)
        }
        ("POST", ["enrich-all"]) => Ok(serde_json::to_value(svc.enrich_all(None).await?)?),

        // ── Import / Export / Ingest / Cite ───────────────────────────────
        ("POST", ["index-paths"]) => {
            let payload = obj(&body);
            let paths = payload
                .get("paths")
                .and_then(Value::as_array)
                .map(|rows| {
                    rows.iter()
                        .filter_map(Value::as_str)
                        .map(PathBuf::from)
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            if paths.is_empty() {
                return Err(BridgeError::bad("paths required"));
            }
            let options = nib_app::IndexOptions {
                enrich: !opt_bool(payload, "no_enrich").unwrap_or(false),
                force: opt_bool(payload, "force").unwrap_or(false),
                batch_size: opt_i64(payload, "batch_size")
                    .and_then(|v| usize::try_from(v).ok())
                    .unwrap_or(500),
                concurrency: opt_i64(payload, "concurrency").and_then(|v| usize::try_from(v).ok()),
                external: !opt_bool(payload, "copy").unwrap_or(false),
            };
            Ok(serde_json::to_value(
                svc.index_paths(&paths, options).await?,
            )?)
        }
        ("POST", ["index-runs"]) => {
            let payload = obj(&body);
            let paths = opt_vec_str(payload, "paths")
                .into_iter()
                .map(PathBuf::from)
                .collect::<Vec<_>>();
            if paths.is_empty() {
                return Err(BridgeError::bad("paths required"));
            }
            let options = nib_app::IndexOptions {
                enrich: !opt_bool(payload, "no_enrich").unwrap_or(false),
                force: opt_bool(payload, "force").unwrap_or(false),
                batch_size: opt_i64(payload, "batch_size")
                    .and_then(|v| usize::try_from(v).ok())
                    .unwrap_or(500),
                concurrency: opt_i64(payload, "concurrency").and_then(|v| usize::try_from(v).ok()),
                external: !opt_bool(payload, "copy").unwrap_or(false),
            };
            Ok(serde_json::to_value(
                svc.start_index_run(paths, options).await?,
            )?)
        }
        ("GET", ["index-runs", id]) => Ok(serde_json::to_value(
            svc.get_index_run(parse_index_run_id(id)?)
                .await?
                .ok_or_else(|| BridgeError::not_found(format!("index run {id}")))?,
        )?),
        ("POST", ["index-runs", id, "cancel"]) => Ok(serde_json::to_value(
            svc.cancel_index_run(parse_index_run_id(id)?).await?,
        )?),
        ("POST", ["import"]) => {
            let payload = obj(&body);
            let format = opt_str(payload, "format").unwrap_or_default();
            let result = if let Some(content) = opt_str(payload, "content") {
                svc.import_content(ImportContentRequest {
                    format: format.clone(),
                    content: content.into_bytes(),
                    source_path: opt_str(payload, "source_path"),
                })
                .await?
            } else {
                let records = payload
                    .get("records")
                    .and_then(Value::as_array)
                    .map(|rows| {
                        rows.iter()
                            .map(to_item_input)
                            .collect::<Result<Vec<_>, _>>()
                    })
                    .transpose()?
                    .unwrap_or_default();
                svc.import_items(ImportRequest { format, records }).await?
            };
            Ok(json!({
                "imported_count": result.imported_count,
                "errors": result.errors,
                "diagnostics": result.diagnostics,
            }))
        }
        ("POST", ["ingest", "analyze"]) => {
            let (name, bytes) = decode_file_payload(body.as_ref())?;
            let no_enrich = opt_bool(obj(&body), "no_enrich").unwrap_or(false);
            let req = IngestRequest {
                name,
                path: None,
                content: Some(bytes),
                external: false,
                no_enrich,
            };
            let res = svc.analyze(req).await?;
            Ok(ingest_response(res))
        }
        ("POST", ["ingest"]) => {
            let (name, bytes) = decode_file_payload(body.as_ref())?;
            let no_enrich = opt_bool(obj(&body), "no_enrich").unwrap_or(false);
            let req = IngestRequest {
                name,
                path: None,
                content: Some(bytes),
                external: false,
                no_enrich,
            };
            let res = svc.ingest(req).await?;
            Ok(ingest_response(res))
        }
        ("POST", ["export"]) => {
            let payload = obj(&body);
            let req = ExportRequest {
                format: opt_str(payload, "format").unwrap_or_default(),
                item_ids: opt_i64_array(payload, "item_ids"),
            };
            let res = svc.export_items(req).await?;
            Ok(json!({
                "format": res.format,
                "content": res.content,
                "warnings": res.warnings,
            }))
        }
        ("POST", ["cite"]) => {
            let payload = obj(&body);
            let req = CiteRequest {
                item_id: opt_i64(payload, "item_id")
                    .ok_or_else(|| BridgeError::bad("item_id required"))?,
                style: opt_str(payload, "style").unwrap_or_default(),
            };
            let res = svc.cite_item(req).await?;
            Ok(json!({ "style": res.style, "citation": res.citation }))
        }

        // ── Jobs & Dedup ──────────────────────────────────────────────────
        ("GET", ["jobs"]) => {
            let list = svc.list_jobs().await?;
            Ok(serde_json::to_value(
                list.into_iter().map(to_job_dto).collect::<Vec<_>>(),
            )?)
        }
        ("GET", ["jobs", id]) => {
            let id = parse_id(id)?;
            let job = svc
                .get_job(id)
                .await?
                .ok_or_else(|| BridgeError::not_found(format!("job {id}")))?;
            Ok(serde_json::to_value(to_job_dto(job))?)
        }
        ("POST", ["jobs", id, "retry"]) => {
            let job = svc.retry_job(parse_id(id)?).await?;
            Ok(serde_json::to_value(to_job_dto(job))?)
        }
        ("GET", ["dedup", "candidates"]) => {
            let candidates = svc.find_duplicates().await?;
            Ok(json!(candidates
                .into_iter()
                .map(|c| json!({
                    "primary_item": to_item_dto(c.primary_item),
                    "duplicate_item": to_item_dto(c.duplicate_item),
                    "match_reason": c.match_reason,
                }))
                .collect::<Vec<_>>()))
        }
        ("POST", ["dedup", "merge"]) => {
            let payload = obj(&body);
            let primary = opt_i64(payload, "primary_item_id")
                .ok_or_else(|| BridgeError::bad("primary_item_id required"))?;
            let duplicate = opt_i64(payload, "duplicate_item_id")
                .ok_or_else(|| BridgeError::bad("duplicate_item_id required"))?;
            let item = svc.merge_items(primary, duplicate).await?;
            Ok(serde_json::to_value(to_item_dto(item))?)
        }
        ("POST", ["dedup", "auto"]) => {
            let res = svc.run_auto_dedup().await?;
            Ok(json!({ "merged_count": res.merged_count, "merged_ids": res.merged_ids }))
        }
        ("POST", ["dedup", "reviews", "preview"]) => {
            let limit = body
                .as_ref()
                .and_then(|b| b.get("limit"))
                .and_then(Value::as_u64)
                .map(|v| v as usize)
                .unwrap_or(50);
            let reviews = svc.preview_duplicate_reviews(limit).await?;
            Ok(json!({ "reviews": serde_json::to_value(reviews)? }))
        }
        ("GET", ["dedup", "reviews"]) => {
            let status = query.get("status").map(String::as_str);
            let limit = query
                .get("limit")
                .and_then(|v| v.parse().ok())
                .unwrap_or(100);
            let reviews = svc.list_duplicate_reviews(status, limit).await?;
            Ok(json!({ "reviews": serde_json::to_value(reviews)? }))
        }
        ("GET", ["dedup", "reviews", id]) => {
            let id = parse_id(id)?;
            let review = svc
                .get_duplicate_review(id)
                .await?
                .ok_or_else(|| BridgeError::not_found(format!("duplicate review {id}")))?;
            Ok(serde_json::to_value(review)?)
        }
        ("POST", ["dedup", "reviews", id, "resolve"]) => {
            let id = parse_id(id)?;
            let payload = obj(&body);
            let mut req: DuplicateResolutionRequest = serde_json::from_value(payload.clone())
                .map_err(|e| BridgeError::bad(e.to_string()))?;
            req.review_id = id;
            Ok(serde_json::to_value(
                svc.resolve_duplicate_review(req).await?,
            )?)
        }

        // ── Maintenance & File Review ─────────────────────────────────────
        ("POST", ["maintenance", "blob-gc"]) => {
            let apply = opt_bool(obj(&body), "apply").unwrap_or(false);
            Ok(serde_json::to_value(svc.blob_gc(apply).await?)?)
        }
        ("POST", ["maintenance", "purge"]) => {
            let confirm = opt_bool(obj(&body), "confirm").unwrap_or(false);
            Ok(serde_json::to_value(svc.purge(confirm).await?)?)
        }
        ("POST", ["maintenance", "filename-proposals"]) => {
            let payload = obj(&body);
            let req: FilenameProposalPreviewRequest = serde_json::from_value(payload.clone())
                .map_err(|e| BridgeError::bad(e.to_string()))?;
            Ok(serde_json::to_value(
                svc.preview_filename_proposals(req).await?,
            )?)
        }
        ("POST", ["maintenance", "filename-proposals", "apply"]) => {
            let payload = obj(&body);
            let req: FilenameProposalApplyRequest = serde_json::from_value(payload.clone())
                .map_err(|e| BridgeError::bad(e.to_string()))?;
            Ok(serde_json::to_value(
                svc.apply_filename_proposals(req).await?,
            )?)
        }
        ("GET", ["maintenance", "file-operations", op_id]) => {
            let op = svc
                .get_file_operation(&percent_decode(op_id))
                .await?
                .ok_or_else(|| BridgeError::not_found(format!("file operation {op_id}")))?;
            Ok(serde_json::to_value(op)?)
        }

        _ => Err(BridgeError {
            status: 404,
            code: "NOT_FOUND".into(),
            message: format!("unknown command: {method} {path}"),
        }),
    }
}

fn ingest_response(res: IngestResult) -> Value {
    json!({
        "status": "success",
        "job_id": res.job_id,
        "document_id": res.document_id,
        "item_id": res.item_id,
        "sha256": res.sha256,
        "title": res.title,
        "warnings": res.warnings,
        "duplicates": res.duplicates,
        "chunk_count": res.chunk_count,
        "section_count": res.section_count,
        "metadata_status": res.metadata_status,
        "chunk_status": res.chunk_status,
    })
}

// ── Helpers ────────────────────────────────────────────────────────────────

fn empty_value() -> &'static Value {
    static EMPTY: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    EMPTY.get_or_init(|| json!({}))
}

fn obj(body: &Option<Value>) -> &Value {
    match body {
        Some(value) => value,
        None => empty_value(),
    }
}

fn parse_query(raw: &str) -> HashMap<String, String> {
    raw.split('&')
        .filter(|part| !part.is_empty())
        .map(|part| {
            let (key, value) = part.split_once('=').unwrap_or((part, ""));
            (percent_decode(key), percent_decode(value))
        })
        .collect()
}

fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hi = (bytes[i + 1] as char).to_digit(16);
            let lo = (bytes[i + 2] as char).to_digit(16);
            if let (Some(hi), Some(lo)) = (hi, lo) {
                out.push((hi * 16 + lo) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn parse_id(value: &str) -> Result<i64, BridgeError> {
    value
        .parse::<i64>()
        .map_err(|_| BridgeError::bad(format!("invalid id: {value}")))
}

fn parse_index_run_id(value: &str) -> Result<u64, BridgeError> {
    value
        .parse::<u64>()
        .map_err(|_| BridgeError::bad(format!("invalid index run id: {value}")))
}

fn required_i64(query: &HashMap<String, String>, key: &str) -> Result<i64, BridgeError> {
    query
        .get(key)
        .and_then(|v| v.parse().ok())
        .ok_or_else(|| BridgeError::bad(format!("{key} query parameter required")))
}

fn opt_str(payload: &Value, key: &str) -> Option<String> {
    payload.get(key).and_then(Value::as_str).map(String::from)
}

fn opt_i64(payload: &Value, key: &str) -> Option<i64> {
    payload.get(key).and_then(Value::as_i64)
}

fn opt_bool(payload: &Value, key: &str) -> Option<bool> {
    payload.get(key).and_then(Value::as_bool)
}

fn opt_i64_array(payload: &Value, key: &str) -> Vec<i64> {
    payload
        .get(key)
        .and_then(Value::as_array)
        .map(|rows| rows.iter().filter_map(Value::as_i64).collect())
        .unwrap_or_default()
}

fn opt_vec_str(payload: &Value, key: &str) -> Vec<String> {
    payload
        .get(key)
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .filter_map(Value::as_str)
                .map(String::from)
                .collect()
        })
        .unwrap_or_default()
}

fn to_item_input(payload: &Value) -> Result<LibraryItemInput, BridgeError> {
    let title = opt_str(payload, "title").unwrap_or_default();
    if title.trim().is_empty() {
        return Err(BridgeError::bad("title cannot be empty"));
    }
    let year = opt_i64(payload, "year")
        .map(|value| {
            i32::try_from(value)
                .map_err(|_| BridgeError::bad("year is outside the supported range"))
        })
        .transpose()?;
    Ok(LibraryItemInput {
        sha256: opt_str(payload, "sha256"),
        document_type: opt_str(payload, "document_type"),
        title,
        authors: opt_vec_str(payload, "authors"),
        year,
        doi: opt_str(payload, "doi"),
        isbn: opt_str(payload, "isbn"),
        arxiv_id: opt_str(payload, "arxiv_id"),
        pmid: opt_str(payload, "pmid"),
        pmcid: opt_str(payload, "pmcid"),
        abstract_text: opt_str(payload, "abstract_text"),
        journal: opt_str(payload, "journal"),
        volume: opt_str(payload, "volume"),
        issue: opt_str(payload, "issue"),
        pages: opt_str(payload, "pages"),
        publisher: opt_str(payload, "publisher"),
        url: opt_str(payload, "url"),
        starred: opt_bool(payload, "starred"),
        tags: Some(opt_vec_str(payload, "tags")),
        expected_version: opt_i64(payload, "expected_version"),
    })
}

fn library_query(query: &HashMap<String, String>) -> Result<LibraryQuery, BridgeError> {
    let starred = query.get("starred").map(|v| v == "true");
    Ok(LibraryQuery {
        limit: query
            .get("limit")
            .and_then(|v| v.parse().ok())
            .unwrap_or(50),
        cursor: query.get("cursor").cloned(),
        sort: query.get("sort").cloned(),
        direction: query.get("direction").cloned(),
        document_type: query
            .get("document_type")
            .or_else(|| query.get("doc_type"))
            .cloned(),
        author: query.get("author").cloned(),
        year_min: query.get("year_min").and_then(|v| v.parse().ok()),
        year_max: query.get("year_max").and_then(|v| v.parse().ok()),
        tag: query.get("tag").cloned(),
        collection_id: query.get("collection_id").and_then(|v| v.parse().ok()),
        starred,
    })
}

fn parse_scope(value: Option<&str>) -> SearchScope {
    match value.unwrap_or("both").to_ascii_lowercase().as_str() {
        "items" => SearchScope::Items,
        "chunks" => SearchScope::Chunks,
        _ => SearchScope::Both,
    }
}

fn parse_search_query(payload: &Value) -> Result<SearchQuery, BridgeError> {
    let binding = json!({});
    let nested = payload.get("filter").unwrap_or(&binding);
    let page = payload.get("page").unwrap_or(&binding);
    let limit = opt_i64(payload, "limit")
        .or_else(|| opt_i64(page, "limit"))
        .unwrap_or(50) as usize;
    let offset = opt_i64(payload, "offset")
        .or_else(|| opt_i64(page, "offset"))
        .unwrap_or(0) as usize;
    Ok(SearchQuery {
        query: opt_str(payload, "query").unwrap_or_default(),
        scope: parse_scope(payload.get("scope").and_then(Value::as_str)),
        filter: SearchFilter {
            collection_id: opt_i64(nested, "collection_id")
                .or_else(|| opt_i64(payload, "collection_id")),
            tag: opt_str(nested, "tag").or_else(|| opt_str(payload, "tag")),
            document_type: opt_str(nested, "document_type")
                .or_else(|| opt_str(payload, "document_type")),
            starred: opt_bool(nested, "starred").or_else(|| opt_bool(payload, "starred")),
            author: opt_str(nested, "author").or_else(|| opt_str(payload, "authors")),
            year_min: opt_i64(nested, "year_min").or_else(|| opt_i64(payload, "year_min")),
            year_max: opt_i64(nested, "year_max").or_else(|| opt_i64(payload, "year_max")),
        },
        page: Pagination { limit, offset },
    })
}

fn to_saved_search_value(saved: SavedSearch) -> Result<Value, BridgeError> {
    Ok(json!({
        "id": saved.id,
        "name": saved.name,
        "query": search_query_value(saved.query)?,
        "created_at": saved.created_at,
        "updated_at": saved.updated_at,
    }))
}

fn search_query_value(query: SearchQuery) -> Result<Value, BridgeError> {
    let scope = match query.scope {
        SearchScope::Items => "items",
        SearchScope::Chunks => "chunks",
        SearchScope::Both => "both",
    };
    Ok(json!({
        "query": query.query,
        "scope": scope,
        "filter": {
            "collection_id": query.filter.collection_id,
            "tag": query.filter.tag,
            "document_type": query.filter.document_type,
            "starred": query.filter.starred,
            "author": query.filter.author,
            "year_min": query.filter.year_min,
            "year_max": query.filter.year_max,
        },
        "page": { "limit": query.page.limit, "offset": query.page.offset },
        "limit": query.page.limit,
        "offset": query.page.offset,
        "authors": query.filter.author,
        "year_min": query.filter.year_min,
        "year_max": query.filter.year_max,
        "document_type": query.filter.document_type,
        "tag": query.filter.tag,
        "collection_id": query.filter.collection_id,
        "starred": query.filter.starred,
    }))
}

fn decode_file_payload(payload: Option<&Value>) -> Result<(String, Vec<u8>), BridgeError> {
    let payload = payload.ok_or_else(|| BridgeError::bad("file payload missing"))?;
    let name = opt_str(payload, "filename").unwrap_or_else(|| "upload".to_string());
    let encoded =
        opt_str(payload, "content_b64").ok_or_else(|| BridgeError::bad("file content missing"))?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(encoded.as_bytes())
        .map_err(|e| BridgeError::bad(format!("invalid base64 content: {e}")))?;
    Ok((name, bytes))
}

fn resolve_antiword_binary() -> Option<PathBuf> {
    let candidates = [
        std::env::var_os("NIB_ANTIWORD_BIN").map(PathBuf::from),
        std::env::current_exe()
            .ok()
            .map(|exe| exe.with_file_name("antiword")),
        Some(PathBuf::from("/usr/lib/nib/runtime/antiword")),
        Some(PathBuf::from("/usr/local/bin/antiword")),
    ];
    candidates
        .into_iter()
        .flatten()
        .find(|candidate| candidate.exists())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![bridge, pick_folders, pick_files])
        .setup(|app| {
            let data_dir = std::env::var("NIB_DATA_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|_| {
                    app.path()
                        .app_data_dir()
                        .unwrap_or_else(|_| PathBuf::from(".nib_data"))
                });
            std::fs::create_dir_all(&data_dir)?;
            std::env::set_var("NIB_DATA_DIR", &data_dir);
            if let Some(antiword) = resolve_antiword_binary() {
                std::env::set_var("NIB_ANTIWORD_PATH", &antiword);
            }

            let config = Config::load_from_env()?;
            config.ensure_directories()?;
            let db_path = config.database_path.clone();
            let svc: Arc<dyn Service> = Arc::new(ServiceImpl::open(&db_path, Some(config))?);
            // The durable job worker spawns its own tokio tasks; run it inside
            // a dedicated runtime so it is not tied to Tauri's event loop.
            let worker_rt = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .thread_name("nib-worker")
                .build()
                .map_err(|e| {
                    Box::<dyn std::error::Error>::from(format!(
                        "failed to build worker runtime: {e}"
                    ))
                })?;
            let worker_svc = svc.clone();
            let worker_cancel = worker_rt.block_on(async move { worker_svc.start_job_worker() });
            app.manage(DesktopState {
                svc,
                worker_cancel,
                _worker_rt: worker_rt,
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building Nib desktop application")
        .run(|app_handle, event| {
            if matches!(event, RunEvent::Exit) {
                if let Some(state) = app_handle.try_state::<DesktopState>() {
                    let _ = state.worker_cancel.send(true);
                }
            }
        });
}
