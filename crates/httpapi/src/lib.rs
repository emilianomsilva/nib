//! High-performance Axum HTTP API and embedded Web UI server for Nib.

pub mod dto;
pub mod error;
pub mod middleware;
pub mod openapi;
pub mod routes;
pub mod ui;

use axum::routing::{delete, get, post};
use axum::Router;
use nib_app::Service as AppServiceTrait;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

pub use dto::*;
pub use error::ApiError;
pub use middleware::ActivityCounter;
pub use nib_app::Service as AppService;
pub use openapi::ApiDoc;

/// Construct the Axum Router with all 40+ endpoints, CORS, timeout, metrics, Swagger UI, and SPA UI.
pub fn create_router(svc: Arc<dyn AppServiceTrait>) -> Router {
    create_router_with_activity(svc, middleware::ActivityCounter::default())
}

/// Same as [`create_router`], but with a shared activity timestamp used by
/// the UI watchdog to detect a closed browser tab.
pub fn create_router_with_activity(
    svc: Arc<dyn AppServiceTrait>,
    activity: middleware::ActivityCounter,
) -> Router {
    let _ = middleware::get_metrics_handle();
    let api_routes = Router::new()
        // Health & System
        .route("/health", get(routes::health::get_health))
        .route("/stats", get(routes::health::get_stats))
        .route("/metrics", get(routes::health::get_metrics))
        .route("/openapi.json", get(routes::health::get_openapi_json))
        .route("/schema", get(routes::health::get_schema))
        .route(
            "/database/revision",
            get(routes::health::get_database_revision),
        )
        // Ingestion
        .route("/ingest", post(routes::ingest::post_ingest))
        .route("/ingest/analyze", post(routes::ingest::post_ingest_analyze))
        .route("/index-paths", post(routes::ingest::post_index_paths))
        .route("/index-runs", post(routes::ingest::post_index_runs))
        .route("/index-runs/{id}", get(routes::ingest::get_index_run))
        .route(
            "/index-runs/{id}/cancel",
            post(routes::ingest::cancel_index_run),
        )
        // Search & Saved Searches
        .route("/search", post(routes::search::post_search))
        .route("/search/rebuild", post(routes::search::post_search_rebuild))
        .route("/search/reindex", post(routes::search::post_search_reindex))
        .route(
            "/saved-searches",
            get(routes::search::get_saved_searches).post(routes::search::post_saved_searches),
        )
        .route(
            "/saved-searches/{id}",
            delete(routes::search::delete_saved_search),
        )
        // Library Items
        .route("/items/page", get(routes::items::get_items_page))
        .route("/trash", get(routes::items::get_trash))
        .route(
            "/items",
            get(routes::items::get_items).post(routes::items::post_items),
        )
        .route(
            "/items/{id}",
            get(routes::items::get_item)
                .put(routes::items::put_item)
                .delete(routes::items::delete_item),
        )
        .route("/items/{id}/trash", post(routes::items::post_item_trash))
        .route(
            "/items/{id}/restore",
            post(routes::items::post_item_restore),
        )
        .route(
            "/items/{id}/metadata",
            get(routes::items::get_item_metadata).put(routes::items::put_item_metadata),
        )
        // Attachments
        .route(
            "/items/{id}/attachments",
            get(routes::attachments::get_item_attachments)
                .post(routes::attachments::post_item_attachments),
        )
        .route(
            "/attachments/{id}",
            get(routes::attachments::get_attachment).delete(routes::attachments::delete_attachment),
        )
        .route(
            "/attachments/{id}/file",
            get(routes::attachments::get_attachment_file),
        )
        .route(
            "/attachments/{id}/open",
            post(routes::attachments::post_attachment_open),
        )
        // Processing & Chunks
        .route("/processing", get(routes::processing::get_processing))
        .route(
            "/items/{id}/processing",
            get(routes::processing::get_item_processing),
        )
        .route(
            "/items/{id}/chunk",
            post(routes::processing::post_item_chunk),
        )
        .route(
            "/items/{id}/chunk/run",
            post(routes::processing::post_item_chunk_run),
        )
        .route(
            "/items/{id}/chunks",
            get(routes::processing::get_item_chunks),
        )
        .route(
            "/items/{id}/fulltext",
            get(routes::processing::get_item_chunks),
        )
        .route("/chunks/{id}", get(routes::processing::get_chunk))
        // Collections
        .route(
            "/collections",
            get(routes::collections::get_collections).post(routes::collections::post_collections),
        )
        .route(
            "/collections/{id}",
            get(routes::collections::get_collection).delete(routes::collections::delete_collection),
        )
        .route(
            "/collections/{id}/items/{item_id}",
            post(routes::collections::post_collection_item)
                .delete(routes::collections::delete_collection_item),
        )
        .route(
            "/items/{id}/collections",
            get(routes::collections::get_item_collections),
        )
        // Tags
        .route(
            "/tags",
            get(routes::tags::get_tags).post(routes::tags::post_tags),
        )
        .route("/tags/{id}", delete(routes::tags::delete_tag))
        .route(
            "/items/{id}/tags/{tag_id}",
            post(routes::tags::post_item_tag).delete(routes::tags::delete_item_tag),
        )
        .route("/items/{id}/tags", get(routes::tags::get_item_tags))
        // Notes
        .route(
            "/notes",
            get(routes::notes::get_notes).post(routes::notes::post_notes),
        )
        .route(
            "/notes/{id}",
            get(routes::notes::get_note)
                .put(routes::notes::put_note)
                .delete(routes::notes::delete_note),
        )
        // Annotations
        .route(
            "/annotations",
            get(routes::annotations::get_annotations).post(routes::annotations::post_annotations),
        )
        .route(
            "/annotations/{id}",
            get(routes::annotations::get_annotation).delete(routes::annotations::delete_annotation),
        )
        // Citations
        .route(
            "/citations",
            get(routes::citations::get_citations).post(routes::citations::post_citations),
        )
        .route(
            "/citations/{id}",
            get(routes::citations::get_citation).delete(routes::citations::delete_citation),
        )
        // Metadata Enrichment
        .route(
            "/enrichment/providers",
            get(routes::enrichment::get_enrichment_providers),
        )
        .route(
            "/items/{id}/enrichment/preview",
            post(routes::enrichment::post_enrichment_preview),
        )
        .route(
            "/items/{id}/enrichment/apply",
            post(routes::enrichment::post_enrichment_apply),
        )
        .route(
            "/items/{id}/enrichment/history",
            get(routes::enrichment::get_enrichment_history),
        )
        .route("/enrich", post(routes::enrichment::post_enrich))
        .route("/enrich-all", post(routes::enrichment::post_enrich_all))
        // Import / Export / Cite
        .route("/import", post(routes::import_export::post_import))
        .route("/export", post(routes::import_export::post_export))
        .route(
            "/backup/export",
            get(routes::import_export::get_backup_export),
        )
        .route("/cite", post(routes::import_export::post_cite))
        // Jobs
        .route("/jobs", get(routes::jobs::get_jobs))
        .route("/jobs/{id}", get(routes::jobs::get_job))
        .route("/jobs/{id}/retry", post(routes::jobs::post_job_retry))
        // Deduplication & Reviews
        .route(
            "/dedup/reviews/preview",
            post(routes::dedup::post_dedup_reviews_preview),
        )
        .route("/dedup/reviews", get(routes::dedup::get_dedup_reviews))
        .route("/dedup/reviews/{id}", get(routes::dedup::get_dedup_review))
        .route(
            "/dedup/reviews/{id}/resolve",
            post(routes::dedup::post_dedup_review_resolve),
        )
        .route(
            "/dedup/candidates",
            get(routes::dedup::get_dedup_candidates),
        )
        .route("/dedup/merge", post(routes::dedup::post_dedup_merge))
        .route("/dedup/auto", post(routes::dedup::post_dedup_auto))
        // Maintenance & File Operations
        .route(
            "/maintenance/filename-proposals",
            post(routes::maintenance::post_filename_proposals),
        )
        .route(
            "/maintenance/filename-proposals/apply",
            post(routes::maintenance::post_filename_proposals_apply),
        )
        .route(
            "/maintenance/blob-gc",
            post(routes::maintenance::post_blob_gc),
        )
        .route("/maintenance/purge", post(routes::maintenance::post_purge))
        .route(
            "/maintenance/file-operations/{operation_id}",
            get(routes::maintenance::get_file_operation_status),
        )
        .with_state(svc);

    Router::new()
        .merge(api_routes.clone())
        .nest("/api", api_routes)
        .fallback(ui::static_handler)
        .layer(middleware::cors_layer())
        .layer(middleware::timeout_layer())
        .layer(axum::extract::DefaultBodyLimit::max(256 * 1024 * 1024))
        .layer(axum::middleware::from_fn(middleware::record_request))
        .layer(axum::middleware::from_fn_with_state(
            activity,
            middleware::record_activity,
        ))
}

/// Serve HTTP API on `addr` with graceful shutdown signal.
pub async fn serve(addr: SocketAddr, router: Router) -> Result<(), std::io::Error> {
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!("Nib HTTP API listening on http://{}", addr);

    axum::serve(listener, router)
        .with_graceful_shutdown(shutdown_signal())
        .await
}

async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("failed to install SIGTERM handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {
            tracing::info!("Received Ctrl+C, shutting down gracefully");
        },
        _ = terminate => {
            tracing::info!("Received SIGTERM, shutting down gracefully");
        },
    }
}

/// Serve HTTP API on `addr`; shuts down gracefully when no UI activity is
/// observed for `idle_timeout`, or on Ctrl+C/SIGTERM. Used by `serve --open`
/// so the server exits when the browser tab closes.
pub async fn serve_with_idle_shutdown(
    addr: SocketAddr,
    router: Router,
    activity: middleware::ActivityCounter,
    idle_timeout: Duration,
) -> Result<(), std::io::Error> {
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!("Nib HTTP API listening on http://{}", addr);

    axum::serve(listener, router)
        .with_graceful_shutdown(idle_shutdown_signal(activity, idle_timeout))
        .await
}

async fn idle_shutdown_signal(activity: middleware::ActivityCounter, idle_timeout: Duration) {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("failed to install SIGTERM handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    let idle = async {
        loop {
            tokio::time::sleep(idle_timeout).await;
            let last = activity
                .0
                .as_ref()
                .map(|counter| counter.load(std::sync::atomic::Ordering::Relaxed))
                .unwrap_or(0);
            if last == 0
                || middleware::ActivityCounter::now().saturating_sub(last)
                    >= idle_timeout.as_millis() as u64
            {
                tracing::info!(
                    "No UI activity for {idle_timeout:?}; shutting down (browser tab closed)"
                );
                return;
            }
        }
    };

    tokio::select! {
        _ = ctrl_c => {
            tracing::info!("Received Ctrl+C, shutting down gracefully");
        },
        _ = terminate => {
            tracing::info!("Received SIGTERM, shutting down gracefully");
        },
        _ = idle => {},
    }
}
