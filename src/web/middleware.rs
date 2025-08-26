use axum::{
    body::Body,
    extract::{Request, State},
    http::{header, HeaderMap, StatusCode},
    middleware::Next,
    response::Response,
    Json,
};
use std::time::Instant;
use tower::ServiceBuilder;
use tower_http::{
    cors::{Any, CorsLayer},
    trace::TraceLayer,
    request_id::{MakeRequestId, PropagateRequestIdLayer, RequestId, SetRequestIdLayer},
    timeout::TimeoutLayer,
};
use tower_governor::{
    governor::GovernorConfigBuilder,
    key_extractor::{SmartIpKeyExtractor, KeyExtractor},
    GovernorLayer,
};
use tracing::{info, warn, error, info_span, Span};
use uuid::Uuid;
use std::sync::Arc;
use std::time::Duration;

use crate::web::{dto::ErrorResponse, error::WebError};
use crate::application::di::DependencyContainer;

/// Custom request ID generator
#[derive(Clone)]
pub struct UuidMakeRequestId;

impl MakeRequestId for UuidMakeRequestId {
    fn make_request_id<B>(&mut self, _request: &http::Request<B>) -> Option<RequestId> {
        let request_id = Uuid::new_v4().to_string().parse().ok()?;
        Some(RequestId::new(request_id))
    }
}

/// Request logging middleware
pub async fn logging_middleware(
    request: Request,
    next: Next,
) -> Response {
    let start = Instant::now();
    let method = request.method().clone();
    let uri = request.uri().clone();
    let version = request.version();
    
    // Get request ID from headers
    let request_id = request
        .headers()
        .get("x-request-id")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("unknown");

    info!(
        request_id = request_id,
        method = %method,
        uri = %uri,
        version = ?version,
        "Processing request"
    );

    let response = next.run(request).await;
    
    let duration = start.elapsed();
    let status = response.status();
    
    if status.is_success() {
        info!(
            request_id = request_id,
            method = %method,
            uri = %uri,
            status = %status,
            duration_ms = duration.as_millis(),
            "Request completed successfully"
        );
    } else if status.is_client_error() {
        warn!(
            request_id = request_id,
            method = %method,
            uri = %uri,
            status = %status,
            duration_ms = duration.as_millis(),
            "Request completed with client error"
        );
    } else {
        error!(
            request_id = request_id,
            method = %method,
            uri = %uri,
            status = %status,
            duration_ms = duration.as_millis(),
            "Request completed with server error"
        );
    }

    response
}

/// CORS configuration
pub fn cors_layer() -> CorsLayer {
    CorsLayer::new()
        .allow_origin(Any)
        .allow_methods([
            axum::http::Method::GET,
            axum::http::Method::POST,
            axum::http::Method::PUT,
            axum::http::Method::DELETE,
            axum::http::Method::OPTIONS,
        ])
        .allow_headers([
            header::AUTHORIZATION,
            header::CONTENT_TYPE,
            header::ACCEPT,
            header::USER_AGENT,
            "x-request-id".parse().unwrap(),
        ])
        .expose_headers([
            "x-request-id".parse().unwrap(),
            "x-response-time".parse().unwrap(),
        ])
        .max_age(Duration::from_secs(3600))
}

/// Rate limiting configuration for webhooks
pub fn webhook_rate_limiter() -> GovernorLayer<SmartIpKeyExtractor, Body> {
    let config = Box::new(
        GovernorConfigBuilder::default()
            .per_second(10) // 10 requests per second
            .burst_size(50) // Allow bursts up to 50 requests
            .finish()
            .expect("Failed to create webhook rate limiter config")
    );

    GovernorLayer {
        config,
        key_extractor: SmartIpKeyExtractor,
    }
}

/// Rate limiting configuration for general API
pub fn api_rate_limiter() -> GovernorLayer<SmartIpKeyExtractor, Body> {
    let config = Box::new(
        GovernorConfigBuilder::default()
            .per_second(100) // 100 requests per second
            .burst_size(200) // Allow bursts up to 200 requests
            .finish()
            .expect("Failed to create API rate limiter config")
    );

    GovernorLayer {
        config,
        key_extractor: SmartIpKeyExtractor,
    }
}

/// Error handling middleware
pub async fn error_handler_middleware(
    request: Request,
    next: Next,
) -> Response {
    let response = next.run(request).await;
    
    // If the response is already an error, just return it
    if response.status().is_client_error() || response.status().is_server_error() {
        return response;
    }

    response
}

/// Request timeout middleware
pub fn timeout_layer() -> TimeoutLayer {
    TimeoutLayer::new(Duration::from_secs(30))
}

/// Security headers middleware
pub async fn security_headers_middleware(
    request: Request,
    next: Next,
) -> Response {
    let mut response = next.run(request).await;
    
    let headers = response.headers_mut();
    
    // Security headers
    headers.insert("X-Content-Type-Options", "nosniff".parse().unwrap());
    headers.insert("X-Frame-Options", "DENY".parse().unwrap());
    headers.insert("X-XSS-Protection", "1; mode=block".parse().unwrap());
    headers.insert("Referrer-Policy", "strict-origin-when-cross-origin".parse().unwrap());
    headers.insert(
        "Content-Security-Policy",
        "default-src 'self'; script-src 'self' 'unsafe-inline' 'unsafe-eval'; style-src 'self' 'unsafe-inline'"
            .parse()
            .unwrap(),
    );
    
    response
}

/// Request validation middleware
pub async fn validation_middleware(
    request: Request,
    next: Next,
) -> Response {
    // Validate Content-Type for POST requests
    if request.method() == axum::http::Method::POST {
        let content_type = request
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok());
            
        if let Some(ct) = content_type {
            if !ct.starts_with("application/json") && !ct.starts_with("multipart/form-data") {
                let error = ErrorResponse::new(
                    415,
                    "Unsupported Media Type",
                    "Content-Type must be application/json",
                    request.uri().path(),
                );
                return (StatusCode::UNSUPPORTED_MEDIA_TYPE, Json(error)).into_response();
            }
        } else if request.uri().path().contains("/webhook") {
            // Webhook endpoints require Content-Type
            let error = ErrorResponse::new(
                400,
                "Missing Content-Type",
                "Content-Type header is required for webhook requests",
                request.uri().path(),
            );
            return (StatusCode::BAD_REQUEST, Json(error)).into_response();
        }
    }

    next.run(request).await
}

/// Response time header middleware
pub async fn response_time_middleware(
    request: Request,
    next: Next,
) -> Response {
    let start = Instant::now();
    let mut response = next.run(request).await;
    let duration = start.elapsed();
    
    response.headers_mut().insert(
        "x-response-time",
        format!("{}ms", duration.as_millis())
            .parse()
            .unwrap(),
    );
    
    response
}

/// Build the complete middleware stack
pub fn build_middleware_stack() -> ServiceBuilder<
    tower::ServiceBuilder<
        tower::ServiceBuilder<
            tower::ServiceBuilder<
                tower::ServiceBuilder<
                    tower::ServiceBuilder<
                        tower::ServiceBuilder<
                            tower::ServiceBuilder<
                                tower::ServiceBuilder<
                                    tower::ServiceBuilder<tower::identity::Identity>
                                >
                            >
                        >
                    >
                >
            >
        >
    >
> {
    ServiceBuilder::new()
        .layer(SetRequestIdLayer::x_request_id(UuidMakeRequestId))
        .layer(PropagateRequestIdLayer::x_request_id())
        .layer(TraceLayer::new_for_http().make_span_with(
            |request: &Request<Body>| {
                info_span!(
                    "http_request",
                    method = %request.method(),
                    uri = %request.uri(),
                    version = ?request.version(),
                    request_id = request
                        .headers()
                        .get("x-request-id")
                        .and_then(|value| value.to_str().ok())
                        .unwrap_or("unknown"),
                )
            }
        ))
        .layer(cors_layer())
        .layer(timeout_layer())
        .layer(axum::middleware::from_fn(security_headers_middleware))
        .layer(axum::middleware::from_fn(response_time_middleware))
        .layer(axum::middleware::from_fn(validation_middleware))
        .layer(axum::middleware::from_fn(logging_middleware))
        .layer(axum::middleware::from_fn(error_handler_middleware))
}

/// Webhook-specific middleware stack with rate limiting
pub fn build_webhook_middleware_stack() -> ServiceBuilder<
    tower::ServiceBuilder<
        tower::ServiceBuilder<
            tower::ServiceBuilder<
                tower::ServiceBuilder<
                    tower::ServiceBuilder<
                        tower::ServiceBuilder<
                            tower::ServiceBuilder<
                                tower::ServiceBuilder<
                                    tower::ServiceBuilder<
                                        tower::ServiceBuilder<tower::identity::Identity>
                                    >
                                >
                            >
                        >
                    >
                >
            >
        >
    >
> {
    ServiceBuilder::new()
        .layer(SetRequestIdLayer::x_request_id(UuidMakeRequestId))
        .layer(PropagateRequestIdLayer::x_request_id())
        .layer(TraceLayer::new_for_http())
        .layer(cors_layer())
        .layer(timeout_layer())
        .layer(webhook_rate_limiter()) // Stricter rate limiting for webhooks
        .layer(axum::middleware::from_fn(security_headers_middleware))
        .layer(axum::middleware::from_fn(response_time_middleware))
        .layer(axum::middleware::from_fn(validation_middleware))
        .layer(axum::middleware::from_fn(logging_middleware))
        .layer(axum::middleware::from_fn(error_handler_middleware))
}

/// API-specific middleware stack with rate limiting
pub fn build_api_middleware_stack() -> ServiceBuilder<
    tower::ServiceBuilder<
        tower::ServiceBuilder<
            tower::ServiceBuilder<
                tower::ServiceBuilder<
                    tower::ServiceBuilder<
                        tower::ServiceBuilder<
                            tower::ServiceBuilder<
                                tower::ServiceBuilder<
                                    tower::ServiceBuilder<
                                        tower::ServiceBuilder<tower::identity::Identity>
                                    >
                                >
                            >
                        >
                    >
                >
            >
        >
    >
> {
    ServiceBuilder::new()
        .layer(SetRequestIdLayer::x_request_id(UuidMakeRequestId))
        .layer(PropagateRequestIdLayer::x_request_id())
        .layer(TraceLayer::new_for_http())
        .layer(cors_layer())
        .layer(timeout_layer())
        .layer(api_rate_limiter()) // General API rate limiting
        .layer(axum::middleware::from_fn(security_headers_middleware))
        .layer(axum::middleware::from_fn(response_time_middleware))
        .layer(axum::middleware::from_fn(validation_middleware))
        .layer(axum::middleware::from_fn(logging_middleware))
        .layer(axum::middleware::from_fn(error_handler_middleware))
}