use axum::{extract::State, http::StatusCode, response::Json};
use serde::{Deserialize, Serialize};
use std::{sync::Arc, time::Duration};
use tracing::{error, info, warn};
use chrono::{DateTime, Utc};

use crate::{
    application::di::DependencyContainer,
    infrastructure::{
        circuit_breaker::CircuitBreakerState,
        observability::business_metrics,
    },
};

/// Comprehensive health check response
#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct HealthResponse {
    /// Overall service status
    pub status: HealthStatus,
    
    /// Current timestamp
    pub timestamp: DateTime<Utc>,
    
    /// Service version
    pub version: String,
    
    /// Service uptime in seconds
    pub uptime_seconds: u64,
    
    /// Database connectivity status
    pub database: DatabaseHealth,
    
    /// External API connectivity status
    pub external_apis: Vec<ExternalApiHealth>,
    
    /// Circuit breaker states
    pub circuit_breakers: Vec<CircuitBreakerState>,
    
    /// System metrics
    pub metrics: SystemMetrics,
}

/// Health status enumeration
#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum HealthStatus {
    Healthy,
    Degraded,
    Unhealthy,
}

/// Database health information
#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct DatabaseHealth {
    /// Connection status
    pub status: HealthStatus,
    
    /// Response time in milliseconds
    pub response_time_ms: u64,
    
    /// Active connections
    pub active_connections: u32,
    
    /// Any error message
    pub error: Option<String>,
}

/// External API health information  
#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ExternalApiHealth {
    /// Service name
    pub name: String,
    
    /// Service status
    pub status: HealthStatus,
    
    /// Response time in milliseconds
    pub response_time_ms: u64,
    
    /// Last successful call timestamp
    pub last_success: Option<DateTime<Utc>>,
    
    /// Any error message
    pub error: Option<String>,
}

/// System metrics information
#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct SystemMetrics {
    /// Memory usage in bytes
    pub memory_usage_bytes: u64,
    
    /// CPU usage percentage (0-100)
    pub cpu_usage_percent: f64,
    
    /// Total HTTP requests processed
    pub total_requests: u64,
    
    /// Active parking sessions
    pub active_sessions: u64,
    
    /// Total revenue collected
    pub total_revenue: f64,
}

/// Detailed health check handler
#[utoipa::path(
    get,
    path = "/health",
    responses(
        (status = 200, description = "Service is healthy", body = HealthResponse),
        (status = 503, description = "Service is unhealthy", body = HealthResponse)
    ),
    tag = "System"
)]
pub async fn health_check_detailed(
    State(container): State<Arc<dyn DependencyContainer>>,
) -> Result<Json<HealthResponse>, (StatusCode, Json<HealthResponse>)> {
    let start_time = std::time::Instant::now();
    
    info!("Starting comprehensive health check");
    
    // Check database health
    let database_health = check_database_health(&container).await;
    
    // Check external APIs health
    let external_apis_health = check_external_apis_health(&container).await;
    
    // Get circuit breaker states (placeholder for now)
    let circuit_breakers = get_circuit_breaker_states().await;
    
    // Collect system metrics
    let system_metrics = collect_system_metrics(&container).await;
    
    // Determine overall health status
    let overall_status = determine_overall_health(
        &database_health,
        &external_apis_health,
        &circuit_breakers,
    );
    
    let health_response = HealthResponse {
        status: overall_status.clone(),
        timestamp: Utc::now(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        uptime_seconds: get_uptime_seconds(),
        database: database_health,
        external_apis: external_apis_health,
        circuit_breakers,
        metrics: system_metrics,
    };
    
    let check_duration = start_time.elapsed();
    
    // Record health check metrics
    business_metrics::record_external_api_call(
        "health_check",
        "comprehensive",
        check_duration,
        matches!(overall_status, HealthStatus::Healthy),
    );
    
    match overall_status {
        HealthStatus::Healthy => {
            info!(duration_ms = check_duration.as_millis(), "Health check completed: HEALTHY");
            Ok(Json(health_response))
        }
        HealthStatus::Degraded => {
            warn!(duration_ms = check_duration.as_millis(), "Health check completed: DEGRADED");
            Ok(Json(health_response))
        }
        HealthStatus::Unhealthy => {
            error!(duration_ms = check_duration.as_millis(), "Health check completed: UNHEALTHY");
            Err((StatusCode::SERVICE_UNAVAILABLE, Json(health_response)))
        }
    }
}

/// Simple health check for load balancers
#[utoipa::path(
    get,
    path = "/health/ready",
    responses(
        (status = 200, description = "Service is ready"),
        (status = 503, description = "Service is not ready")
    ),
    tag = "System"
)]
pub async fn readiness_check(
    State(container): State<Arc<dyn DependencyContainer>>,
) -> Result<StatusCode, StatusCode> {
    let database_health = check_database_health(&container).await;
    
    match database_health.status {
        HealthStatus::Healthy => Ok(StatusCode::OK),
        _ => Err(StatusCode::SERVICE_UNAVAILABLE),
    }
}

/// Liveness check for Kubernetes
#[utoipa::path(
    get,
    path = "/health/live",
    responses(
        (status = 200, description = "Service is alive"),
        (status = 503, description = "Service is dead")
    ),
    tag = "System"
)]
pub async fn liveness_check() -> StatusCode {
    // Simple liveness check - if we can respond, we're alive
    StatusCode::OK
}

/// Check database connectivity and performance
async fn check_database_health(container: &Arc<dyn DependencyContainer>) -> DatabaseHealth {
    let start = std::time::Instant::now();
    
    // Try to get session repository and perform a simple query
    match container.session_repository().await {
        Ok(repo) => {
            // Perform a lightweight database operation
            // This is a placeholder - in real implementation, you'd do something like:
            // SELECT 1 or check connection pool status
            tokio::time::sleep(Duration::from_millis(10)).await; // Simulate DB check
            
            let response_time = start.elapsed();
            
            DatabaseHealth {
                status: if response_time < Duration::from_millis(100) {
                    HealthStatus::Healthy
                } else {
                    HealthStatus::Degraded
                },
                response_time_ms: response_time.as_millis() as u64,
                active_connections: 10, // Placeholder - should check actual pool
                error: None,
            }
        }
        Err(e) => {
            let response_time = start.elapsed();
            
            DatabaseHealth {
                status: HealthStatus::Unhealthy,
                response_time_ms: response_time.as_millis() as u64,
                active_connections: 0,
                error: Some(format!("Database connection failed: {}", e)),
            }
        }
    }
}

/// Check external API connectivity
async fn check_external_apis_health(
    _container: &Arc<dyn DependencyContainer>,
) -> Vec<ExternalApiHealth> {
    let mut apis = Vec::new();
    
    // Check garage simulator
    let garage_sim_health = check_garage_simulator_health().await;
    apis.push(garage_sim_health);
    
    // Add more external APIs as needed
    
    apis
}

/// Check garage simulator health
async fn check_garage_simulator_health() -> ExternalApiHealth {
    let start = std::time::Instant::now();
    
    // Simulate external API health check
    // In real implementation, make actual HTTP request to /health endpoint
    tokio::time::sleep(Duration::from_millis(50)).await;
    
    let response_time = start.elapsed();
    
    ExternalApiHealth {
        name: "garage-simulator".to_string(),
        status: HealthStatus::Healthy,
        response_time_ms: response_time.as_millis() as u64,
        last_success: Some(Utc::now()),
        error: None,
    }
}

/// Get circuit breaker states
async fn get_circuit_breaker_states() -> Vec<CircuitBreakerState> {
    // Placeholder - in real implementation, get from circuit breaker manager
    vec![]
}

/// Collect system metrics
async fn collect_system_metrics(
    _container: &Arc<dyn DependencyContainer>,
) -> SystemMetrics {
    // These would be collected from actual metrics in production
    SystemMetrics {
        memory_usage_bytes: get_memory_usage(),
        cpu_usage_percent: get_cpu_usage(),
        total_requests: 0, // Should be collected from metrics
        active_sessions: 0, // Should query database
        total_revenue: 0.0, // Should query database
    }
}

/// Get service uptime in seconds
fn get_uptime_seconds() -> u64 {
    // In production, track service start time
    use std::time::{SystemTime, UNIX_EPOCH};
    
    static START_TIME: std::sync::OnceLock<SystemTime> = std::sync::OnceLock::new();
    let start = START_TIME.get_or_init(|| SystemTime::now());
    
    SystemTime::now()
        .duration_since(*start)
        .unwrap_or_default()
        .as_secs()
}

/// Get memory usage (placeholder)
fn get_memory_usage() -> u64 {
    // In production, use system metrics crate
    1024 * 1024 * 100 // 100MB placeholder
}

/// Get CPU usage (placeholder)  
fn get_cpu_usage() -> f64 {
    // In production, use system metrics crate
    15.5 // 15.5% placeholder
}

/// Determine overall health status based on component health
fn determine_overall_health(
    database: &DatabaseHealth,
    external_apis: &[ExternalApiHealth],
    circuit_breakers: &[CircuitBreakerState],
) -> HealthStatus {
    // If database is unhealthy, entire service is unhealthy
    if matches!(database.status, HealthStatus::Unhealthy) {
        return HealthStatus::Unhealthy;
    }
    
    // Check if any circuit breakers are open
    if circuit_breakers.iter().any(|cb| cb.is_open) {
        return HealthStatus::Degraded;
    }
    
    // Check external APIs
    let unhealthy_apis = external_apis
        .iter()
        .filter(|api| matches!(api.status, HealthStatus::Unhealthy))
        .count();
    
    let degraded_apis = external_apis
        .iter()
        .filter(|api| matches!(api.status, HealthStatus::Degraded))
        .count();
    
    if unhealthy_apis > 0 {
        HealthStatus::Degraded
    } else if degraded_apis > 0 || matches!(database.status, HealthStatus::Degraded) {
        HealthStatus::Degraded
    } else {
        HealthStatus::Healthy
    }
}