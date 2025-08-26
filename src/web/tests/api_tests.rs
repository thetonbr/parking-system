use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use axum_test::TestServer;
use serde_json::{json, Value};
use std::sync::Arc;

use crate::application::{
    di::MockDIContainer,
    tests::mocks::{
        MockSessionRepository, MockGarageRepository, MockRevenueRepository, MockExternalApiClient,
        create_test_session, create_test_garage, create_test_revenue_report,
    },
};
use crate::web::{
    dto::{ApiResponse, PlateStatusResponse, SpotStatusResponse, RevenueResponse},
    routes::create_test_router,
};

async fn create_test_container() -> Arc<MockDIContainer> {
    let session_repo = Arc::new(MockSessionRepository::new());
    let garage_repo = Arc::new(MockGarageRepository::new());
    let revenue_repo = Arc::new(MockRevenueRepository::new());
    let api_client = Arc::new(MockExternalApiClient::new());

    // Add test data
    let test_session = create_test_session();
    let test_garage = create_test_garage();
    let test_revenue = create_test_revenue_report();

    let session_repo = Arc::new(MockSessionRepository::new().with_session(test_session));
    let garage_repo = Arc::new(MockGarageRepository::new().with_garage(test_garage));
    let revenue_repo = Arc::new(MockRevenueRepository::new().with_report(test_revenue));

    Arc::new(MockDIContainer::new()
        .with_session_repository(session_repo)
        .with_garage_repository(garage_repo)
        .with_revenue_repository(revenue_repo)
        .with_external_api_client(api_client))
}

#[tokio::test]
async fn test_get_plate_status_success() {
    // Arrange
    let container = create_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Act
    let response = server
        .get("/api/v1/plate-status")
        .add_query_param("license_plate", "ABC1234")
        .await;

    // Assert
    assert_eq!(response.status_code(), StatusCode::OK);
    
    let body: ApiResponse<PlateStatusResponse> = response.json();
    assert!(body.success);
    assert!(body.data.is_some());
    
    let plate_status = body.data.unwrap();
    assert_eq!(plate_status.license_plate, "ABC1234");
    assert!(plate_status.is_active);
}

#[tokio::test]
async fn test_get_plate_status_validation_error() {
    // Arrange
    let container = create_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Act - Empty license plate
    let response = server
        .get("/api/v1/plate-status")
        .add_query_param("license_plate", "")
        .await;

    // Assert
    assert_eq!(response.status_code(), StatusCode::BAD_REQUEST);
    
    let body: Value = response.json();
    assert_eq!(body["title"], "Validation Error");
    assert!(body["errors"].is_object());
}

#[tokio::test]
async fn test_get_plate_status_invalid_characters() {
    // Arrange
    let container = create_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Act - Invalid characters in license plate
    let response = server
        .get("/api/v1/plate-status")
        .add_query_param("license_plate", "ABC-123@")
        .await;

    // Assert
    assert_eq!(response.status_code(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_get_spot_status_success() {
    // Arrange
    let container = create_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Act
    let response = server
        .get("/api/v1/spot-status")
        .add_query_param("garage_id", "test-garage")
        .await;

    // Assert
    assert_eq!(response.status_code(), StatusCode::OK);
    
    let body: ApiResponse<SpotStatusResponse> = response.json();
    assert!(body.success);
    assert!(body.data.is_some());
    
    let spot_status = body.data.unwrap();
    assert_eq!(spot_status.garage_id, "test-garage");
    assert!(spot_status.total_spots > 0);
}

#[tokio::test]
async fn test_get_spot_status_with_sector_filter() {
    // Arrange
    let container = create_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Act
    let response = server
        .get("/api/v1/spot-status")
        .add_query_param("garage_id", "test-garage")
        .add_query_param("sector_name", "A")
        .await;

    // Assert
    assert_eq!(response.status_code(), StatusCode::OK);
    
    let body: ApiResponse<SpotStatusResponse> = response.json();
    assert!(body.success);
    assert!(body.data.is_some());
}

#[tokio::test]
async fn test_get_spot_status_missing_garage_id() {
    // Arrange
    let container = create_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Act - Missing garage_id parameter
    let response = server
        .get("/api/v1/spot-status")
        .await;

    // Assert
    assert_eq!(response.status_code(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_get_revenue_success() {
    // Arrange
    let container = create_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Act
    let response = server
        .get("/api/v1/revenue")
        .add_query_param("start_date", "2025-01-01")
        .add_query_param("end_date", "2025-01-31")
        .await;

    // Assert
    assert_eq!(response.status_code(), StatusCode::OK);
    
    let body: ApiResponse<RevenueResponse> = response.json();
    assert!(body.success);
    assert!(body.data.is_some());
    
    let revenue = body.data.unwrap();
    assert!(revenue.total_revenue >= 0.0);
    assert!(revenue.total_sessions >= 0);
}

#[tokio::test]
async fn test_get_revenue_with_sector_filter() {
    // Arrange
    let container = create_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Act
    let response = server
        .get("/api/v1/revenue")
        .add_query_param("sector", "A")
        .add_query_param("start_date", "2025-01-01")
        .add_query_param("end_date", "2025-01-31")
        .await;

    // Assert
    assert_eq!(response.status_code(), StatusCode::OK);
}

#[tokio::test]
async fn test_get_revenue_default_dates() {
    // Arrange
    let container = create_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Act - No date parameters (should use defaults)
    let response = server
        .get("/api/v1/revenue")
        .await;

    // Assert
    assert_eq!(response.status_code(), StatusCode::OK);
}

#[tokio::test]
async fn test_get_revenue_invalid_date_format() {
    // Arrange
    let container = create_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Act - Invalid date format
    let response = server
        .get("/api/v1/revenue")
        .add_query_param("start_date", "2025-13-01") // Invalid month
        .await;

    // Assert
    assert_eq!(response.status_code(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_get_revenue_end_before_start() {
    // Arrange
    let container = create_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Act - End date before start date
    let response = server
        .get("/api/v1/revenue")
        .add_query_param("start_date", "2025-01-31")
        .add_query_param("end_date", "2025-01-01")
        .await;

    // Assert
    assert_eq!(response.status_code(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_webhook_handler_success() {
    // Arrange
    let container = create_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    let webhook_payload = json!({
        "event_id": "evt_123456",
        "event_type": "vehicle_entry",
        "timestamp": "2025-01-15T10:30:00Z",
        "data": {
            "license_plate": "ABC1234",
            "garage_id": "test-garage",
            "sector_name": "A"
        },
        "source": "gate_system"
    });

    // Act
    let response = server
        .post("/webhook")
        .json(&webhook_payload)
        .await;

    // Assert
    assert_eq!(response.status_code(), StatusCode::OK);
    
    let body: Value = response.json();
    assert!(body["success"].as_bool().unwrap());
}

#[tokio::test]
async fn test_webhook_handler_validation_error() {
    // Arrange
    let container = create_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    let invalid_payload = json!({
        "event_id": "", // Empty event ID
        "event_type": "invalid_type", // Invalid event type
        "timestamp": "2025-01-15T10:30:00Z",
        "data": {},
        "source": ""
    });

    // Act
    let response = server
        .post("/webhook")
        .json(&invalid_payload)
        .await;

    // Assert
    assert_eq!(response.status_code(), StatusCode::BAD_REQUEST);
    
    let body: Value = response.json();
    assert_eq!(body["title"], "Validation Error");
    assert!(body["errors"].is_object());
}

#[tokio::test]
async fn test_webhook_handler_missing_content_type() {
    // Arrange
    let container = create_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Act - Send request without Content-Type header
    let response = server
        .post("/webhook")
        .bytes("invalid json")
        .await;

    // Assert
    assert_eq!(response.status_code(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_health_check_success() {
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
    
    let body: Value = response.json();
    assert_eq!(body["status"], "healthy");
    assert!(body["timestamp"].is_string());
    assert!(body["version"].is_string());
    assert!(body["database"].is_object());
    assert!(body["external_api"].is_object());
}

#[tokio::test]
async fn test_cors_headers() {
    // Arrange
    let container = create_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Act - OPTIONS request to check CORS
    let response = server
        .method(axum::http::Method::OPTIONS)
        .path("/api/v1/plate-status")
        .add_header("Origin", "https://example.com")
        .add_header("Access-Control-Request-Method", "GET")
        .await;

    // Assert
    assert!(response.status_code().is_success() || response.status_code() == StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn test_request_id_header() {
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
}

#[tokio::test]
async fn test_response_time_header() {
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
}

#[tokio::test]
async fn test_security_headers() {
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
    
    assert!(headers.contains_key("x-content-type-options"));
    assert!(headers.contains_key("x-frame-options"));
    assert!(headers.contains_key("x-xss-protection"));
    assert!(headers.contains_key("referrer-policy"));
    assert!(headers.contains_key("content-security-policy"));
}

#[tokio::test]
async fn test_concurrent_requests() {
    // Arrange
    let container = create_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Act - Send multiple concurrent requests
    let mut handles = Vec::new();
    for i in 0..10 {
        let server = server.clone();
        let handle = tokio::spawn(async move {
            server
                .get("/health")
                .await
        });
        handles.push(handle);
    }

    // Wait for all requests to complete
    let results = futures::future::join_all(handles).await;

    // Assert - All requests should succeed
    for result in results {
        let response = result.unwrap();
        assert_eq!(response.status_code(), StatusCode::OK);
    }
}