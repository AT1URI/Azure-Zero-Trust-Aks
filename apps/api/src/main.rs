use azure_zero_trust_api::config::AppConfig;
use azure_zero_trust_api::routes::build_router;
use azure_zero_trust_api::state::AppState;
use std::net::SocketAddr;
use std::time::Duration;
use tokio::net::TcpListener;
use tracing::info;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .json()
        .with_env_filter(EnvFilter::from_default_env())
        .init();

    let config = AppConfig::from_env();
    let addr = SocketAddr::from(([0, 0, 0, 0], config.port));
    let state = AppState::new(config.clone());
    let app = build_router(state.clone());

    let listener = TcpListener::bind(addr)
        .await
        .expect("failed to bind TCP listener");
    info!(address = %addr, "azure-zero-trust-api listening");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal(state, config.shutdown_drain_ms))
        .await
        .expect("server exited with error");
}

async fn shutdown_signal(state: AppState, drain_ms: u64) {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        let mut sigterm = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("failed to install SIGTERM handler");
        sigterm.recv().await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {}
        _ = terminate => {}
    }

    info!(
        drain_ms = drain_ms,
        "shutdown signal received, flipping /readyz to 503 and draining traffic"
    );
    state.start_draining();
    tokio::time::sleep(Duration::from_millis(drain_ms)).await;
}
