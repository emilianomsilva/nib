use axum::body::Body;
use axum::http::{Request, StatusCode};
use nib_app::{SchemaDescriptor, Service, ServiceImpl};
use nib_httpapi::{
    create_router, ExportResponseDTO, HealthResponseDTO, IndexStatsDTO, ItemDTO, ItemInputDTO,
};
use std::sync::Arc;
use tower::ServiceExt; // for oneshot

#[tokio::test]
async fn test_health_endpoint() {
    let app = ServiceImpl::open_in_memory(None).expect("failed opening in-memory app");
    let router = create_router(Arc::new(app));

    let req = Request::builder()
        .uri("/health")
        .method("GET")
        .body(Body::empty())
        .unwrap();

    let resp = router.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    let bytes = axum::body::to_bytes(resp.into_body(), 1024 * 1024)
        .await
        .unwrap();
    let health: HealthResponseDTO = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(health.status, "ready");
    assert_eq!(health.version, "1.0.0");
}

#[tokio::test]
async fn test_database_revision_and_backup_export_endpoints() {
    let app = Arc::new(ServiceImpl::open_in_memory(None).expect("failed opening in-memory app"));
    let revision = app.database_revision().await.expect("revision");
    assert!(revision > 0);
    let router = create_router(app);

    let req = Request::builder()
        .uri("/database/revision")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let resp = router.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(resp.into_body(), 1024 * 1024)
        .await
        .unwrap();
    let revision_json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert!(revision_json["revision"].as_i64().unwrap() > 0);

    let req = Request::builder()
        .uri("/backup/export")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let resp = router.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(
        resp.headers().get("content-type").unwrap(),
        "application/octet-stream"
    );
    assert_eq!(
        resp.headers().get("content-disposition").unwrap(),
        "attachment; filename=\"nib-backup.nib\""
    );
    let bytes = axum::body::to_bytes(resp.into_body(), 1024 * 1024)
        .await
        .unwrap();
    assert!(bytes.starts_with(b"PK"));
}

#[tokio::test]
async fn test_openapi_and_schema_endpoints() {
    let app = ServiceImpl::open_in_memory(None).expect("failed opening in-memory app");
    let router = create_router(Arc::new(app));

    // 1. GET /openapi.json
    let req = Request::builder()
        .uri("/openapi.json")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let resp = router.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    // 2. GET /schema
    let req = Request::builder()
        .uri("/schema")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let resp = router.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    let bytes = axum::body::to_bytes(resp.into_body(), 1024 * 1024)
        .await
        .unwrap();
    let schema: SchemaDescriptor = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(schema.version, 1);
    assert_eq!(schema.item_types.len(), 25);
    assert_eq!(schema.item_types[0].name, "article");
    assert!(schema
        .item_types
        .iter()
        .all(|t| !t.label.is_empty() && !t.fields.is_empty()));
    assert!(schema
        .item_types
        .iter()
        .any(|t| t.name == "supplementary-materials"));
}

#[tokio::test]
async fn test_index_paths_requires_paths() {
    let app = ServiceImpl::open_in_memory(None).expect("failed opening in-memory app");
    let router = create_router(Arc::new(app));
    let req = Request::builder()
        .uri("/index-paths")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(r#"{"copy":false}"#))
        .unwrap();

    let resp = router.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_index_paths_indexes_visible_files() {
    let tempdir = tempfile::tempdir().expect("failed creating temp directory");
    let file = tempdir.path().join("paper.txt");
    std::fs::write(&file, "A useful paper title\n\nThe document body.")
        .expect("failed writing fixture");

    let app = ServiceImpl::open_in_memory(None).expect("failed opening in-memory app");
    let router = create_router(Arc::new(app));
    let body = serde_json::json!({
        "paths": [file],
        "copy": false,
        "no_enrich": true
    });
    let req = Request::builder()
        .uri("/index-paths")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(serde_json::to_vec(&body).unwrap()))
        .unwrap();

    let resp = router.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(resp.into_body(), 1024 * 1024)
        .await
        .unwrap();
    let stats: IndexStatsDTO = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(stats.total_discovered, 1);
    assert_eq!(stats.indexed_documents, 1);
    assert_eq!(stats.errors, Vec::<String>::new());
}

#[tokio::test]
async fn test_purge_endpoint_requires_confirmation_and_clears_database() {
    let app = Arc::new(ServiceImpl::open_in_memory(None).expect("failed opening app"));
    app.create_item(nib_app::LibraryItemInput {
        title: "Purge me".to_string(),
        ..Default::default()
    })
    .await
    .unwrap();
    let service: Arc<dyn Service> = app;
    let router = create_router(service);

    let req = Request::builder()
        .uri("/maintenance/purge")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(r#"{"confirm":false}"#))
        .unwrap();
    let resp = router.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);

    let req = Request::builder()
        .uri("/maintenance/purge")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(r#"{"confirm":true}"#))
        .unwrap();
    let resp = router.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(resp.into_body(), 1024 * 1024)
        .await
        .unwrap();
    let report: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(report["library_items"], 1);
    assert_eq!(report["index_rebuilt"], true);
}

#[tokio::test]
async fn test_index_run_endpoint_reports_background_completion() {
    let tempdir = tempfile::tempdir().expect("failed creating temp directory");
    let file = tempdir.path().join("background.txt");
    std::fs::write(&file, "Background API title\n\nThe document body.")
        .expect("failed writing fixture");

    let app = Arc::new(ServiceImpl::open_in_memory(None).expect("failed opening app"));
    let router = create_router(app);
    let body = serde_json::json!({ "paths": [file], "copy": false, "no_enrich": true });
    let req = Request::builder()
        .uri("/index-runs")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(serde_json::to_vec(&body).unwrap()))
        .unwrap();
    let resp = router.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::ACCEPTED);
    let bytes = axum::body::to_bytes(resp.into_body(), 1024 * 1024)
        .await
        .unwrap();
    let started: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let id = started["id"].as_u64().unwrap();

    let mut completed = false;
    for _ in 0..100 {
        let req = Request::builder()
            .uri(format!("/index-runs/{id}"))
            .method("GET")
            .body(Body::empty())
            .unwrap();
        let resp = router.clone().oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(resp.into_body(), 1024 * 1024)
            .await
            .unwrap();
        let run: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        if run["status"] == "completed" {
            assert_eq!(run["indexed_documents"], 1);
            completed = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    assert!(completed, "background HTTP index run did not finish");
}

#[tokio::test]
async fn test_zotero_export_endpoint_returns_linked_format() {
    let app = ServiceImpl::open_in_memory(None).expect("failed opening in-memory app");
    let item = app
        .create_item(nib_app::LibraryItemInput {
            title: "Linked export fixture".to_string(),
            ..Default::default()
        })
        .await
        .expect("failed creating export fixture");
    let router = create_router(Arc::new(app));
    let body = serde_json::json!({
        "format": "zotero-bibtex",
        "item_ids": [item.id]
    });
    let req = Request::builder()
        .uri("/export")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(serde_json::to_vec(&body).unwrap()))
        .unwrap();

    let resp = router.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(resp.into_body(), 1024 * 1024)
        .await
        .unwrap();
    let exported: ExportResponseDTO = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(exported.format, "zotero-bibtex");
    assert!(exported.content.contains("@misc"));
    assert!(exported.warnings.is_empty());
}

#[tokio::test]
async fn test_trash_endpoints_list_and_restore() {
    let app = ServiceImpl::open_in_memory(None).expect("failed opening app");
    let item = app
        .create_item(nib_app::LibraryItemInput {
            title: "Trash route fixture".to_string(),
            ..Default::default()
        })
        .await
        .expect("create item");
    let router = create_router(Arc::new(app));

    let req = Request::builder()
        .uri(format!("/items/{}/trash", item.id))
        .method("POST")
        .body(Body::empty())
        .unwrap();
    let resp = router.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::NO_CONTENT);

    let req = Request::builder()
        .uri("/trash")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let resp = router.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(resp.into_body(), 1024 * 1024)
        .await
        .unwrap();
    let trashed: Vec<ItemDTO> = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(trashed.len(), 1);
    assert_eq!(trashed[0].id, item.id);

    let req = Request::builder()
        .uri(format!("/items/{}/restore", item.id))
        .method("POST")
        .body(Body::empty())
        .unwrap();
    let resp = router.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::NO_CONTENT);

    let req = Request::builder()
        .uri("/trash")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let resp = router.oneshot(req).await.unwrap();
    let bytes = axum::body::to_bytes(resp.into_body(), 1024 * 1024)
        .await
        .unwrap();
    let trashed: Vec<ItemDTO> = serde_json::from_slice(&bytes).unwrap();
    assert!(trashed.is_empty());
}

#[tokio::test]
async fn test_items_crud_and_search() {
    let app = ServiceImpl::open_in_memory(None).expect("failed opening in-memory app");
    let router = create_router(Arc::new(app));

    // 1. POST /items (Create)
    let item_input = ItemInputDTO {
        title: "Quantum Entanglement in Physics".to_string(),
        document_type: Some("article".to_string()),
        authors: vec!["Alice Quantum".to_string(), "Bob Photon".to_string()],
        year: Some(2023),
        doi: Some("10.1000/182".to_string()),
        starred: true,
        tags: vec!["physics".to_string(), "quantum".to_string()],
        ..Default::default()
    };
    let body = serde_json::to_vec(&item_input).unwrap();

    let req = Request::builder()
        .uri("/items")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(body))
        .unwrap();
    let resp = router.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);

    let bytes = axum::body::to_bytes(resp.into_body(), 1024 * 1024)
        .await
        .unwrap();
    let created_item: ItemDTO = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(created_item.title, "Quantum Entanglement in Physics");
    assert!(created_item.id > 0);

    let item_id = created_item.id;

    // 2. GET /items/{id}
    let req = Request::builder()
        .uri(format!("/items/{}", item_id))
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let resp = router.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    let bytes = axum::body::to_bytes(resp.into_body(), 1024 * 1024)
        .await
        .unwrap();
    let fetched_item: ItemDTO = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(fetched_item.id, item_id);
    assert_eq!(fetched_item.title, "Quantum Entanglement in Physics");

    // 3. PUT /items/{id} (Update)
    let mut update_input = item_input.clone();
    update_input.title = "Updated Quantum Title".to_string();
    let body = serde_json::to_vec(&update_input).unwrap();

    let req = Request::builder()
        .uri(format!("/items/{}", item_id))
        .method("PUT")
        .header("Content-Type", "application/json")
        .body(Body::from(body))
        .unwrap();
    let resp = router.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    // 4. POST /search
    let search_query = serde_json::json!({
        "query": "Quantum",
        "limit": 10
    });
    let req = Request::builder()
        .uri("/search")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(serde_json::to_vec(&search_query).unwrap()))
        .unwrap();
    let resp = router.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    // 5. DELETE /items/{id}
    let req = Request::builder()
        .uri(format!("/items/{}", item_id))
        .method("DELETE")
        .body(Body::empty())
        .unwrap();
    let resp = router.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::NO_CONTENT);

    // 6. Verify 404
    let req = Request::builder()
        .uri(format!("/items/{}", item_id))
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let resp = router.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn test_collections_and_tags() {
    let app = ServiceImpl::open_in_memory(None).expect("failed opening in-memory app");
    let router = create_router(Arc::new(app));

    // 1. Create collection
    let col_body = serde_json::json!({
        "name": "Physics Papers",
        "description": "Important physics literature"
    });
    let req = Request::builder()
        .uri("/collections")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(serde_json::to_vec(&col_body).unwrap()))
        .unwrap();
    let resp = router.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);

    // 2. List collections
    let req = Request::builder()
        .uri("/collections")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let resp = router.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    // 3. Create tag
    let tag_body = serde_json::json!({
        "name": "quantum-gravity"
    });
    let req = Request::builder()
        .uri("/tags")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(serde_json::to_vec(&tag_body).unwrap()))
        .unwrap();
    let resp = router.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);

    // 4. List tags
    let req = Request::builder()
        .uri("/tags")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let resp = router.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
}
