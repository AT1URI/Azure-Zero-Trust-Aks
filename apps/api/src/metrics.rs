use prometheus_client::encoding::EncodeLabelSet;
use prometheus_client::encoding::text::encode;
use prometheus_client::metrics::counter::Counter;
use prometheus_client::metrics::family::Family;
use prometheus_client::metrics::gauge::Gauge;
use prometheus_client::metrics::histogram::{Histogram, exponential_buckets};
use prometheus_client::registry::Registry;
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug, Hash, PartialEq, Eq, EncodeLabelSet)]
pub struct HttpRequestLabels {
    pub method: String,
    pub path: String,
    pub status: u16,
}

#[derive(Clone, Debug, Hash, PartialEq, Eq, EncodeLabelSet)]
pub struct HttpLatencyLabels {
    pub method: String,
    pub path: String,
}

#[derive(Clone, Debug, Hash, PartialEq, Eq, EncodeLabelSet)]
pub struct OutcomeLabel {
    pub outcome: String,
}

#[derive(Clone)]
pub struct AppMetrics {
    registry: Arc<Mutex<Registry>>,
    pub http_requests_total: Family<HttpRequestLabels, Counter>,
    pub http_request_duration_seconds: Family<HttpLatencyLabels, Histogram>,
    pub workload_registrations_total: Family<OutcomeLabel, Counter>,
    pub vault_secret_checks_total: Family<OutcomeLabel, Counter>,
    pub service_draining: Gauge,
}

impl Default for AppMetrics {
    fn default() -> Self {
        Self::new()
    }
}

impl AppMetrics {
    pub fn new() -> Self {
        let mut registry = Registry::default();

        let http_requests_total = Family::<HttpRequestLabels, Counter>::default();
        registry.register(
            "http_requests",
            "Total HTTP requests served",
            http_requests_total.clone(),
        );

        let http_request_duration_seconds =
            Family::<HttpLatencyLabels, Histogram>::new_with_constructor(|| {
                Histogram::new(exponential_buckets(0.001, 2.0, 12))
            });
        registry.register(
            "http_request_duration_seconds",
            "HTTP request latency in seconds",
            http_request_duration_seconds.clone(),
        );

        let workload_registrations_total = Family::<OutcomeLabel, Counter>::default();
        registry.register(
            "workload_registrations",
            "Workload policy admission registration outcomes",
            workload_registrations_total.clone(),
        );

        let vault_secret_checks_total = Family::<OutcomeLabel, Counter>::default();
        registry.register(
            "vault_secret_checks",
            "Azure Key Vault CSI secret readiness checks",
            vault_secret_checks_total.clone(),
        );

        let service_draining = Gauge::default();
        registry.register(
            "service_draining",
            "1 when the service is draining before shutdown, 0 when accepting traffic",
            service_draining.clone(),
        );

        Self {
            registry: Arc::new(Mutex::new(registry)),
            http_requests_total,
            http_request_duration_seconds,
            workload_registrations_total,
            vault_secret_checks_total,
            service_draining,
        }
    }

    pub fn render_openmetrics(&self) -> Result<String, String> {
        let mut buffer = String::new();
        let guard = self
            .registry
            .lock()
            .map_err(|_| "metrics registry lock poisoned".to_string())?;
        encode(&mut buffer, &guard).map_err(|err| err.to_string())?;
        Ok(buffer)
    }
}
