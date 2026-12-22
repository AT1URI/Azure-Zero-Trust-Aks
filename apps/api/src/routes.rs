use crate::metrics::{HttpLatencyLabels, HttpRequestLabels, OutcomeLabel};
use crate::state::{AppState, SecretMountStatus, WorkloadRecord};
use axum::extract::{Path, Request, State};
use axum::http::header::CONTENT_TYPE;
use axum::http::{HeaderValue, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use std::time::Instant;
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer};
use tracing::{info, warn};
use uuid::Uuid;

#[derive(Deserialize)]
pub struct RegisterWorkloadRequest {
    pub name: String,
    pub namespace: String,
    pub image_digest: String,
    pub run_as_user: u32,
    #[serde(default)]
    pub cosign_verified: bool,
}

#[derive(Serialize)]
struct ErrorBody {
    error: String,
}

pub fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/", get(root_info))
        .route("/healthz", get(healthz))
        .route("/readyz", get(readyz))
        .route("/metrics", get(metrics))
        .route(
            "/api/v1/workloads",
            get(list_workloads).post(register_workload),
        )
        .route(
            "/api/v1/workloads/{id}",
            get(get_workload).delete(delete_workload),
        )
        .route("/api/v1/policies/verify", post(verify_policy_payload))
        .layer(RequestBodyLimitLayer::new(64 * 1024))
        .layer(PropagateRequestIdLayer::x_request_id())
        .layer(SetRequestIdLayer::x_request_id(MakeRequestUuid))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            metrics_middleware,
        ))
        .with_state(state)
}

async fn metrics_middleware(State(state): State<AppState>, req: Request, next: Next) -> Response {
    let method = req.method().as_str().to_string();
    let path = req.uri().path().to_string();
    let start = Instant::now();

    let response = next.run(req).await;
    let status = response.status().as_u16();
    let elapsed = start.elapsed().as_secs_f64();

    if path != "/metrics" && path != "/healthz" {
        state
            .metrics
            .http_requests_total
            .get_or_create(&HttpRequestLabels {
                method: method.clone(),
                path: path.clone(),
                status,
            })
            .inc();
        state
            .metrics
            .http_request_duration_seconds
            .get_or_create(&HttpLatencyLabels { method, path })
            .observe(elapsed);
    }

    response
}

async fn root_info(State(state): State<AppState>) -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "service": "azure-zero-trust-api",
        "version": env!("CARGO_PKG_VERSION"),
        "uptime_seconds": state.started_at.elapsed().as_secs(),
        "draining": state.is_draining(),
    }))
}

async fn healthz() -> (StatusCode, Json<serde_json::Value>) {
    (StatusCode::OK, Json(serde_json::json!({ "status": "ok" })))
}

async fn readyz(State(state): State<AppState>) -> (StatusCode, Json<serde_json::Value>) {
    if state.is_draining() {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(serde_json::json!({ "status": "draining" })),
        );
    }

    match state.check_secret_mount() {
        SecretMountStatus::Verified { bytes } => {
            state
                .metrics
                .vault_secret_checks_total
                .get_or_create(&OutcomeLabel {
                    outcome: "verified".to_string(),
                })
                .inc();
            (
                StatusCode::OK,
                Json(serde_json::json!({
                    "status": "ready",
                    "key_vault_csi": "verified",
                    "secret_bytes": bytes,
                })),
            )
        }
        SecretMountStatus::NotConfigured => {
            state
                .metrics
                .vault_secret_checks_total
                .get_or_create(&OutcomeLabel {
                    outcome: "not_configured".to_string(),
                })
                .inc();
            (
                StatusCode::OK,
                Json(serde_json::json!({
                    "status": "ready",
                    "key_vault_csi": "not_configured",
                })),
            )
        }
        SecretMountStatus::MissingOrEmpty(reason) => {
            state
                .metrics
                .vault_secret_checks_total
                .get_or_create(&OutcomeLabel {
                    outcome: "failed".to_string(),
                })
                .inc();
            warn!(reason = %reason, "readiness check failed on secret mount");
            (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({
                    "status": "not_ready",
                    "key_vault_csi": "unavailable",
                })),
            )
        }
    }
}

async fn metrics(State(state): State<AppState>) -> Response {
    match state.metrics.render_openmetrics() {
        Ok(body) => {
            let mut resp = (StatusCode::OK, body).into_response();
            resp.headers_mut().insert(
                CONTENT_TYPE,
                HeaderValue::from_static(
                    "application/openmetrics-text; version=1.0.0; charset=utf-8",
                ),
            );
            resp
        }
        Err(err) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorBody { error: err }),
        )
            .into_response(),
    }
}

fn validate_k8s_label(value: &str) -> bool {
    let len = value.len();
    (2..=63).contains(&len)
        && value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !value.starts_with('-')
        && !value.ends_with('-')
}

fn validate_digest_ref(image_ref: &str) -> Option<String> {
    let trimmed = image_ref.trim();
    if trimmed.ends_with(":latest") || !trimmed.contains("@sha256:") {
        return None;
    }
    let (_, hex) = trimmed.split_once("@sha256:")?;
    if hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(trimmed.to_string())
    } else {
        None
    }
}

fn validate_zero_trust_workload(req: &RegisterWorkloadRequest) -> Result<String, String> {
    if !validate_k8s_label(req.name.trim()) {
        return Err("name must be lowercase alphanumeric/hyphen (2-63 chars)".to_string());
    }
    if !validate_k8s_label(req.namespace.trim()) {
        return Err("namespace must be lowercase alphanumeric/hyphen (2-63 chars)".to_string());
    }
    if req.run_as_user < 1000 {
        return Err("zero-trust policy violation: run_as_user must be >= 1000".to_string());
    }
    let Some(digest_ref) = validate_digest_ref(&req.image_digest) else {
        return Err(
            "zero-trust policy violation: image_digest must pin an immutable @sha256:<64-hex>"
                .to_string(),
        );
    };
    if !req.cosign_verified {
        return Err("zero-trust policy violation: cosign_verified must be true".to_string());
    }
    Ok(digest_ref)
}

async fn list_workloads(State(state): State<AppState>) -> Json<Vec<WorkloadRecord>> {
    let guard = state.workloads.read().await;
    let mut items: Vec<WorkloadRecord> = guard.values().cloned().collect();
    items.sort_by(|a, b| a.name.cmp(&b.name));
    Json(items)
}

async fn register_workload(
    State(state): State<AppState>,
    Json(payload): Json<RegisterWorkloadRequest>,
) -> Response {
    let digest_ref = match validate_zero_trust_workload(&payload) {
        Ok(d) => d,
        Err(reason) => {
            state
                .metrics
                .workload_registrations_total
                .get_or_create(&OutcomeLabel {
                    outcome: "rejected".to_string(),
                })
                .inc();
            return (StatusCode::BAD_REQUEST, Json(ErrorBody { error: reason })).into_response();
        }
    };

    let mut guard = state.workloads.write().await;
    if guard.len() >= state.config.max_workloads {
        state
            .metrics
            .workload_registrations_total
            .get_or_create(&OutcomeLabel {
                outcome: "capacity_exceeded".to_string(),
            })
            .inc();
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(ErrorBody {
                error: "workload registry capacity exceeded".to_string(),
            }),
        )
            .into_response();
    }

    let duplicate = guard
        .values()
        .any(|w| w.name == payload.name.trim() && w.namespace == payload.namespace.trim());
    if duplicate {
        state
            .metrics
            .workload_registrations_total
            .get_or_create(&OutcomeLabel {
                outcome: "conflict".to_string(),
            })
            .inc();
        return (
            StatusCode::CONFLICT,
            Json(ErrorBody {
                error: "workload already registered in namespace".to_string(),
            }),
        )
            .into_response();
    }

    let record = WorkloadRecord {
        id: Uuid::new_v4().to_string(),
        name: payload.name.trim().to_string(),
        namespace: payload.namespace.trim().to_string(),
        image_digest: digest_ref,
        run_as_user: payload.run_as_user,
        cosign_verified: payload.cosign_verified,
    };
    guard.insert(record.id.clone(), record.clone());

    state
        .metrics
        .workload_registrations_total
        .get_or_create(&OutcomeLabel {
            outcome: "admitted".to_string(),
        })
        .inc();
    info!(id = %record.id, name = %record.name, namespace = %record.namespace, "workload admitted");

    (StatusCode::CREATED, Json(record)).into_response()
}

async fn verify_policy_payload(Json(payload): Json<RegisterWorkloadRequest>) -> Response {
    match validate_zero_trust_workload(&payload) {
        Ok(_) => (
            StatusCode::OK,
            Json(serde_json::json!({ "admitted": true })),
        )
            .into_response(),
        Err(reason) => (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(serde_json::json!({ "admitted": false, "reason": reason })),
        )
            .into_response(),
    }
}

async fn get_workload(State(state): State<AppState>, Path(id): Path<String>) -> Response {
    let guard = state.workloads.read().await;
    match guard.get(&id) {
        Some(item) => (StatusCode::OK, Json(item.clone())).into_response(),
        None => (
            StatusCode::NOT_FOUND,
            Json(ErrorBody {
                error: "workload not found".to_string(),
            }),
        )
            .into_response(),
    }
}

async fn delete_workload(State(state): State<AppState>, Path(id): Path<String>) -> Response {
    let mut guard = state.workloads.write().await;
    match guard.remove(&id) {
        Some(_) => StatusCode::NO_CONTENT.into_response(),
        None => (
            StatusCode::NOT_FOUND,
            Json(ErrorBody {
                error: "workload not found".to_string(),
            }),
        )
            .into_response(),
    }
}
