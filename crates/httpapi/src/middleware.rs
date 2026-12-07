use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::middleware::Next;
use axum::response::Response;
use metrics_exporter_prometheus::{PrometheusBuilder, PrometheusHandle};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::sync::OnceLock;
use std::time::{Duration, Instant, SystemTime};
use tower_http::cors::{Any, CorsLayer};
use tower_http::timeout::TimeoutLayer;

static PROMETHEUS_HANDLE: OnceLock<PrometheusHandle> = OnceLock::new();

/// Shared timestamp (unix millis) of the last UI activity. Used by the
/// UI watchdog to shut the server down when the browser tab closes.
#[derive(Clone)]
pub struct ActivityCounter(pub Option<Arc<AtomicU64>>);

impl Default for ActivityCounter {
    fn default() -> Self {
        Self(Some(Arc::new(AtomicU64::new(0))))
    }
}

impl ActivityCounter {
    pub fn now() -> u64 {
        SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0)
    }

    pub fn touch(&self) {
        if let Some(counter) = &self.0 {
            counter.store(Self::now(), Ordering::Relaxed);
        }
    }
}

/// Create CORS layer allowing standard origins and methods.
pub fn cors_layer() -> CorsLayer {
    CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any)
}

/// 30-second request timeout layer.
pub fn timeout_layer() -> TimeoutLayer {
    TimeoutLayer::with_status_code(StatusCode::REQUEST_TIMEOUT, Duration::from_secs(30))
}

/// Record a request counter and latency observation for the Prometheus endpoint.
pub async fn record_request(request: Request, next: Next) -> Response {
    let method = request.method().to_string();
    let path = request.uri().path().to_string();
    let started = Instant::now();
    let response = next.run(request).await;
    let status = response.status().as_u16().to_string();

    metrics::counter!(
        "nib_http_requests_total",
        "method" => method.clone(),
        "path" => path.clone(),
        "status" => status.clone()
    )
    .increment(1);
    metrics::histogram!(
        "nib_http_request_duration_seconds",
        "method" => method,
        "path" => path,
        "status" => status
    )
    .record(started.elapsed().as_secs_f64());

    response
}

/// Stamp the shared activity timestamp on every incoming request so the UI
/// watchdog can detect a closed browser tab.
pub async fn record_activity(
    State(activity): State<ActivityCounter>,
    request: Request,
    next: Next,
) -> Response {
    activity.touch();
    next.run(request).await
}

/// Initialize or retrieve the global Prometheus metrics handle.
pub fn get_metrics_handle() -> &'static PrometheusHandle {
    PROMETHEUS_HANDLE.get_or_init(|| {
        PrometheusBuilder::new()
            .install_recorder()
            .unwrap_or_else(|_| {
                let recorder = PrometheusBuilder::new().build_recorder();
                recorder.handle()
            })
    })
}
