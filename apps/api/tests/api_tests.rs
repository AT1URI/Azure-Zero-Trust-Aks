use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use azure_zero_trust_api::config::AppConfig;
use azure_zero_trust_api::routes::build_router;
use azure_zero_trust_api::state::AppState;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;
use tower::ServiceExt;
use uuid::Uuid;

fn test_config(secrets_dir: PathBuf, required_secret_file: Option<String>) -> AppConfig {
    AppConfig {
        port: 8080,
        secrets_dir,
        required_secret_file,
        max_workloads: 2,
        shutdown_drain_ms: 0,
    }
}

#[tokio::test]
async fn healthz_and_metrics_expose_openmetrics_counters() {
    let app = build_router(AppState::new(test_config(PathBuf::from("."), None)));

    let health = app
        .clone()
        .oneshot(Request::get("/healthz").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(health.status(), StatusCode::OK);

    let ready = app
        .clone()
        .oneshot(Request::get("/readyz").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(ready.status(), StatusCode::OK);

    let metrics = app
        .oneshot(Request::get("/metrics").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(metrics.status(), StatusCode::OK);

    let body = metrics.into_body().collect().await.unwrap().to_bytes();
    let text = String::from_utf8(body.to_vec()).unwrap();
    assert!(text.contains("http_requests_total"));
    assert!(text.contains("service_draining"));
}

#[tokio::test]
async fn readyz_returns_503_when_draining_or_when_csi_secret_missing() {
    let temp_dir = std::env::temp_dir().join(format!("az-zt-{}", Uuid::new_v4()));
    fs::create_dir_all(&temp_dir).unwrap();

    let state = AppState::new(test_config(
        temp_dir.clone(),
        Some("workload-signing-cert".to_string()),
    ));
    let app = build_router(state.clone());

    let missing = app
        .clone()
        .oneshot(Request::get("/readyz").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(missing.status(), StatusCode::SERVICE_UNAVAILABLE);

    fs::write(temp_dir.join("workload-signing-cert"), "mounted-csi-value").unwrap();
    let ready = app
        .clone()
        .oneshot(Request::get("/readyz").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(ready.status(), StatusCode::OK);

    let bytes = ready.into_body().collect().await.unwrap().to_bytes();
    let body_text = String::from_utf8(bytes.to_vec()).unwrap();
    assert!(!body_text.contains("mounted-csi-value"));
    assert!(body_text.contains("verified"));

    state.start_draining();
    let draining = app
        .oneshot(Request::get("/readyz").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(draining.status(), StatusCode::SERVICE_UNAVAILABLE);

    let _ = fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn workload_admission_enforces_non_root_cosign_and_digest_pinning() {
    let app = build_router(AppState::new(test_config(PathBuf::from("."), None)));

    let insecure_root = json!({
        "name": "payment-api",
        "namespace": "zero-trust-apps",
        "image_digest": "ghcr.io/at1uri/azure-zero-trust-api@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        "run_as_user": 0,
        "cosign_verified": true
    });
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/workloads")
                .header("content-type", "application/json")
                .body(Body::from(insecure_root.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    let mutable_tag = json!({
        "name": "payment-api",
        "namespace": "zero-trust-apps",
        "image_digest": "ghcr.io/at1uri/azure-zero-trust-api:latest",
        "run_as_user": 65532,
        "cosign_verified": true
    });
    let res_tag = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/workloads")
                .header("content-type", "application/json")
                .body(Body::from(mutable_tag.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_tag.status(), StatusCode::BAD_REQUEST);

    let valid = json!({
        "name": "payment-api",
        "namespace": "zero-trust-apps",
        "image_digest": "ghcr.io/at1uri/azure-zero-trust-api@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        "run_as_user": 65532,
        "cosign_verified": true
    });
    let created = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/workloads")
                .header("content-type", "application/json")
                .body(Body::from(valid.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(created.status(), StatusCode::CREATED);

    let body = created.into_body().collect().await.unwrap().to_bytes();
    let parsed: Value = serde_json::from_slice(&body).unwrap();
    let id = parsed["id"].as_str().unwrap();

    let fetched = app
        .clone()
        .oneshot(
            Request::get(format!("/api/v1/workloads/{id}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(fetched.status(), StatusCode::OK);

    let deleted = app
        .oneshot(
            Request::builder()
                .method(Method::DELETE)
                .uri(format!("/api/v1/workloads/{id}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(deleted.status(), StatusCode::NO_CONTENT);
}
