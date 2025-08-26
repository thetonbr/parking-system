use axum::{
    http::{Method, StatusCode, HeaderMap, header},
    Router,
};
use axum_test::TestServer;
use serde_json::Value;
use std::sync::Arc;
use std::time::Duration;
use tower::ServiceBuilder;

use crate::application::{
    di::MockDIContainer,
    tests::mocks::{
        MockSessionRepository, MockGarageRepository, MockRevenueRepository, MockExternalApiClient,
    },
};
use crate::web::{
    middleware::build_middleware_stack,
    routes::create_test_router,
};

async fn create_test_container() -> Arc<MockDIContainer> {
    let session_repo = Arc::new(MockSessionRepository::new());
    let garage_repo = Arc::new(MockGarageRepository::new());
    let revenue_repo = Arc::new(MockRevenueRepository::new());
    let api_client = Arc::new(MockExternalApiClient::new());

    Arc::new(MockDIContainer::new()
        .with_session_repository(session_repo)
        .with_garage_repository(garage_repo)
        .with_revenue_repository(revenue_repo)
        .with_external_api_client(api_client))
}

#[tokio::test]
async fn test_request_id_middleware() {
    // Arrange
    let container = create_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Act
    let response = server
        .get("/health")
        .await;

    // Assert
    assert_eq!(response.status_code(), StatusCode::OK);
    assert!(response.headers().contains_key("x-request-id"));
    
    let request_id = response.headers().get("x-request-id").unwrap().to_str().unwrap();
    assert!(!request_id.is_empty());
    // Basic UUID format check (36 characters with hyphens)
    assert_eq!(request_id.len(), 36);
    assert_eq!(request_id.chars().filter(|c| *c == '-').count(), 4);
}

#[tokio::test]
async fn test_request_id_propagation() {
    // Arrange
    let container = create_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    let custom_request_id = "test-request-12345";

    // Act
    let response = server
        .get("/health")
        .add_header("x-request-id", custom_request_id)
        .await;

    // Assert
    assert_eq!(response.status_code(), StatusCode::OK);
    let response_request_id = response.headers().get("x-request-id").unwrap().to_str().unwrap();
    assert_eq!(response_request_id, custom_request_id);
}

#[tokio::test]
async fn test_response_time_middleware() {
    // Arrange
    let container = create_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Act
    let response = server
        .get("/health")
        .await;

    // Assert
    assert_eq!(response.status_code(), StatusCode::OK);
    assert!(response.headers().contains_key("x-response-time"));
    
    let response_time = response.headers().get("x-response-time").unwrap().to_str().unwrap();
    assert!(response_time.ends_with("ms"));
    
    // Parse and check that it's a valid number
    let time_value = response_time.trim_end_matches("ms").parse::<f64>();
    assert!(time_value.is_ok());
    assert!(time_value.unwrap() >= 0.0);
}

#[tokio::test]
async fn test_security_headers_middleware() {
    // Arrange
    let container = create_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Act
    let response = server
        .get("/health")
        .await;

    // Assert
    assert_eq!(response.status_code(), StatusCode::OK);
    let headers = response.headers();
    
    // Security headers should be present
    assert!(headers.contains_key("x-content-type-options"));
    assert_eq!(headers.get("x-content-type-options").unwrap(), "nosniff");
    
    assert!(headers.contains_key("x-frame-options"));
    assert_eq!(headers.get("x-frame-options").unwrap(), "DENY");
    
    assert!(headers.contains_key("x-xss-protection"));
    assert_eq!(headers.get("x-xss-protection").unwrap(), "1; mode=block");
    
    assert!(headers.contains_key("referrer-policy"));
    assert_eq!(headers.get("referrer-policy").unwrap(), "strict-origin-when-cross-origin");
    
    assert!(headers.contains_key("content-security-policy"));
    let csp = headers.get("content-security-policy").unwrap().to_str().unwrap();
    assert!(csp.contains("default-src 'self'"));
    assert!(csp.contains("script-src 'self' 'unsafe-inline'"));
}

#[tokio::test]
async fn test_cors_middleware_simple_request() {
    // Arrange
    let container = create_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Act - Simple CORS request
    let response = server
        .get("/health")
        .add_header("Origin", "https://example.com")
        .await;

    // Assert
    assert_eq!(response.status_code(), StatusCode::OK);
    let headers = response.headers();
    
    assert!(headers.contains_key("access-control-allow-origin"));
    // Should allow all origins for now
    let allow_origin = headers.get("access-control-allow-origin").unwrap().to_str().unwrap();
    assert!(allow_origin == "*" || allow_origin == "https://example.com");
}

#[tokio::test]
async fn test_cors_middleware_preflight() {
    // Arrange
    let container = create_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Act - Preflight request
    let response = server
        .method(Method::OPTIONS)
        .path("/api/v1/plate-status")
        .add_header("Origin", "https://example.com")
        .add_header("Access-Control-Request-Method", "GET")
        .add_header("Access-Control-Request-Headers", "Content-Type")
        .await;

    // Assert
    assert!(response.status_code() == StatusCode::OK || response.status_code() == StatusCode::NO_CONTENT);
    let headers = response.headers();
    
    assert!(headers.contains_key("access-control-allow-origin"));
    assert!(headers.contains_key("access-control-allow-methods"));
    assert!(headers.contains_key("access-control-allow-headers"));
    assert!(headers.contains_key("access-control-max-age"));
}

#[tokio::test]
async fn test_timeout_middleware() {
    // Arrange
    let container = create_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Act - Normal request should complete within timeout
    let start = std::time::Instant::now();
    let response = server
        .get("/health")
        .await;
    let duration = start.elapsed();

    // Assert
    assert_eq!(response.status_code(), StatusCode::OK);
    // Should complete well under the timeout (usually 30 seconds)
    assert!(duration < Duration::from_secs(5));
}

#[tokio::test]
async fn test_compression_middleware() {
    // Arrange
    let container = create_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Act - Request with Accept-Encoding
    let response = server
        .get("/health")
        .add_header("Accept-Encoding", "gzip, deflate")
        .await;

    // Assert
    assert_eq!(response.status_code(), StatusCode::OK);
    // Response might be compressed depending on middleware configuration
    let headers = response.headers();
    if headers.contains_key("content-encoding") {
        let encoding = headers.get("content-encoding").unwrap().to_str().unwrap();
        assert!(encoding == "gzip" || encoding == "deflate" || encoding == "br");
    }
}

#[tokio::test]
async fn test_webhook_rate_limiting() {
    // Arrange
    let container = create_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Act - Send multiple webhook requests rapidly
    let mut responses = Vec::new();
    for i in 0..15 { // Exceed the rate limit
        let payload = serde_json::json!({
            "event_id": format!("evt_rate_test_{}", i),
            "event_type": "vehicle_entry",
            "timestamp": "2025-01-15T10:30:00Z",
            "data": {
                "license_plate": format!("TEST{:03}", i),
                "garage_id": "test-garage",
                "sector_name": "A"
            },
            "source": "gate_system"
        });

        let response = server
            .post("/webhook")
            .json(&payload)
            .await;
        responses.push(response);
        
        // Small delay to avoid overwhelming the server
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    // Assert - Some requests should be rate limited
    let success_count = responses.iter()
        .filter(|r| r.status_code() == StatusCode::OK)
        .count();
    let rate_limited_count = responses.iter()
        .filter(|r| r.status_code() == StatusCode::TOO_MANY_REQUESTS)
        .count();

    // Should have some successful requests and some rate limited
    assert!(success_count > 0);
    assert!(rate_limited_count > 0 || success_count < responses.len());
    
    // Check rate limit headers on rate limited responses
    for response in &responses {
        if response.status_code() == StatusCode::TOO_MANY_REQUESTS {
            let headers = response.headers();
            assert!(headers.contains_key("x-ratelimit-limit") || headers.contains_key("retry-after"));
        }
    }
}

#[tokio::test]
async fn test_api_rate_limiting_separate_from_webhook() {
    // Arrange
    let container = create_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Act - Send multiple API requests (should have different limits than webhook)
    let mut responses = Vec::new();
    for _ in 0..20 {
        let response = server
            .get("/health")
            .await;
        responses.push(response);
        
        tokio::time::sleep(Duration::from_millis(10)).await;
    }

    // Assert - API endpoints should have more lenient rate limiting
    let success_count = responses.iter()
        .filter(|r| r.status_code() == StatusCode::OK)
        .count();

    // Most or all requests should succeed for regular API endpoints
    assert!(success_count > 15);
}

#[tokio::test]
async fn test_content_type_validation_middleware() {
    // Arrange
    let container = create_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Act - Send webhook with wrong content type
    let response = server
        .post("/webhook")
        .add_header("Content-Type", "text/plain")
        .bytes("not json")
        .await;

    // Assert
    assert_eq!(response.status_code(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_large_payload_middleware() {
    // Arrange
    let container = create_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Create a large payload (within reasonable limits)
    let large_metadata = "x".repeat(5000);
    let payload = serde_json::json!({
        "event_id": "evt_large_test",
        "event_type": "vehicle_entry",
        "timestamp": "2025-01-15T10:30:00Z",
        "data": {
            "license_plate": "LARGE123",
            "garage_id": "test-garage",
            "sector_name": "A",
            "metadata": large_metadata
        },
        "source": "gate_system"
    });

    // Act
    let response = server
        .post("/webhook")
        .json(&payload)
        .await;

    // Assert - Should handle reasonable large payloads
    assert!(response.status_code() == StatusCode::OK || response.status_code() == StatusCode::PAYLOAD_TOO_LARGE);
}

#[tokio::test]
async fn test_middleware_error_handling() {
    // Arrange - Create container with failing repositories
    let container = create_test_container().await;
    
    // Simulate middleware-level errors by sending malformed requests
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Act - Send request with invalid method to valid endpoint
    let response = server
        .method(Method::PATCH)
        .path("/api/v1/plate-status")
        .await;

    // Assert
    assert_eq!(response.status_code(), StatusCode::METHOD_NOT_ALLOWED);
    
    // Should still have proper headers even in error cases
    assert!(response.headers().contains_key("x-request-id"));
}

#[tokio::test]
async fn test_trace_middleware_logging() {
    // Arrange
    let container = create_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Act - Make request to generate trace logs
    let response = server
        .get("/health")
        .await;

    // Assert
    assert_eq!(response.status_code(), StatusCode::OK);
    
    // Trace middleware should add span information
    // This is mainly for ensuring the middleware doesn't crash
    // Actual log verification would require log capture setup
    assert!(response.headers().contains_key("x-request-id"));
}

#[tokio::test]
async fn test_middleware_stack_order() {
    // Arrange
    let container = create_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Act - Make request and check that all middlewares worked together
    let response = server
        .get("/health")
        .add_header("Origin", "https://test.com")
        .await;

    // Assert - All middleware features should be present
    assert_eq!(response.status_code(), StatusCode::OK);
    let headers = response.headers();
    
    // Request ID middleware
    assert!(headers.contains_key("x-request-id"));
    
    // Response time middleware
    assert!(headers.contains_key("x-response-time"));
    
    // Security headers middleware
    assert!(headers.contains_key("x-content-type-options"));
    assert!(headers.contains_key("x-frame-options"));
    
    // CORS middleware
    assert!(headers.contains_key("access-control-allow-origin"));
    
    // Content should be valid JSON (from handlers)
    let body: Value = response.json();
    assert!(body["status"].is_string());
}