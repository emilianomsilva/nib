use axum::body::Body;
use axum::http::{Request, StatusCode};
use std::sync::Arc;
use toth_app::{SchemaDescriptor, ServiceImpl};
use toth_httpapi::{create_router, HealthResponseDTO, ItemDTO, ItemInputDTO};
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
    assert!(!schema.item_types.is_empty());
}

#[tokio::test]
async fn test_items_crud_and_search() {
    let app = ServiceImpl::open_in_memory(None).expect("failed opening in-memory app");
    let router = create_router(Arc::new(app));

    // 1. POST /items (Create)
    let item_input = ItemInputDTO {
        title: "Quantum Entanglement in Physics".to_string(),
        document_type: Some("journal-article".to_string()),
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
