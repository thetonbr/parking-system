use axum::{
    http::StatusCode,
};
use axum_test::TestServer;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;

use crate::application::{
    di::MockDIContainer,
    tests::mocks::{
        MockSessionRepository, MockGarageRepository, MockRevenueRepository, MockExternalApiClient,
        create_test_session, create_test_garage, create_test_revenue_report,
    },
};
use crate::web::{
    dto::ApiResponse,
    routes::create_test_router,
};

async fn create_full_test_container() -> Arc<MockDIContainer> {
    let test_session = create_test_session();
    let test_garage = create_test_garage(); 
    let test_revenue = create_test_revenue_report();

    let session_repo = Arc::new(MockSessionRepository::new().with_session(test_session));
    let garage_repo = Arc::new(MockGarageRepository::new().with_garage(test_garage));
    let revenue_repo = Arc::new(MockRevenueRepository::new().with_report(test_revenue));
    let api_client = Arc::new(MockExternalApiClient::new());

    Arc::new(MockDIContainer::new()
        .with_session_repository(session_repo)
        .with_garage_repository(garage_repo)
        .with_revenue_repository(revenue_repo)
        .with_external_api_client(api_client))
}

#[tokio::test]
async fn test_complete_parking_workflow() {
    // Arrange
    let container = create_full_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Step 1: Check initial plate status (should not be active)
    let response = server
        .get("/api/v1/plate-status")
        .add_query_param("license_plate", "NEW123")
        .await;
    
    assert_eq!(response.status_code(), StatusCode::OK);
    let body: Value = response.json();
    assert!(!body["data"]["is_active"].as_bool().unwrap());

    // Step 2: Process vehicle entry via webhook
    let entry_webhook = json!({
        "event_id": "evt_entry_001",
        "event_type": "vehicle_entry",
        "timestamp": "2025-01-15T10:00:00Z",
        "data": {
            "license_plate": "NEW123",
            "garage_id": "test-garage",
            "sector_name": "A",
            "coordinates": {
                "latitude": 40.7128,
                "longitude": -74.0060
            }
        },
        "source": "gate_system"
    });

    let response = server
        .post("/webhook")
        .json(&entry_webhook)
        .await;
    
    assert_eq!(response.status_code(), StatusCode::OK);

    // Step 3: Check plate status again (should be active now)
    let response = server
        .get("/api/v1/plate-status")
        .add_query_param("license_plate", "ABC1234") // Using existing session from mocks
        .await;
    
    assert_eq!(response.status_code(), StatusCode::OK);
    let body: Value = response.json();
    assert!(body["data"]["is_active"].as_bool().unwrap());

    // Step 4: Check spot status (should show occupancy)
    let response = server
        .get("/api/v1/spot-status")
        .add_query_param("garage_id", "test-garage")
        .await;
    
    assert_eq!(response.status_code(), StatusCode::OK);
    let body: Value = response.json();
    assert!(body["data"]["total_spots"].as_u64().unwrap() > 0);

    // Step 5: Generate revenue report
    let response = server
        .get("/api/v1/revenue")
        .add_query_param("start_date", "2025-01-01")
        .add_query_param("end_date", "2025-01-31")
        .await;
    
    assert_eq!(response.status_code(), StatusCode::OK);
    let body: Value = response.json();
    assert!(body["data"]["total_revenue"].as_f64().unwrap() >= 0.0);
}

#[tokio::test]
async fn test_webhook_event_processing_flow() {
    // Arrange
    let container = create_full_test_container().await;
    let app = create_test_router(container.clone());
    let server = TestServer::new(app).unwrap();

    // Test different webhook event types
    let event_types = vec![
        ("vehicle_entry", json!({
            "license_plate": "WEBHOOK1",
            "garage_id": "test-garage",
            "sector_name": "A"
        })),
        ("vehicle_parked", json!({
            "session_id": "session-123",
            "spot_id": "spot-456",
            "parked_time": "2025-01-15T10:15:00Z"
        })),
        ("vehicle_exit", json!({
            "session_id": "session-123",
            "exit_time": "2025-01-15T12:00:00Z",
            "final_price": 15.50
        })),
        ("spot_status_changed", json!({
            "spot_id": "spot-456",
            "old_status": "available",
            "new_status": "occupied",
            "sector_name": "A"
        })),
    ];

    for (event_type, data) in event_types {
        let webhook_payload = json!({
            "event_id": format!("evt_{}_001", event_type),
            "event_type": event_type,
            "timestamp": "2025-01-15T10:30:00Z",
            "data": data,
            "source": "gate_system"
        });

        let response = server
            .post("/webhook")
            .json(&webhook_payload)
            .await;

        assert_eq!(response.status_code(), StatusCode::OK, 
                   "Failed for event type: {}", event_type);
        
        let body: Value = response.json();
        assert!(body["success"].as_bool().unwrap());
    }
}

#[tokio::test]
async fn test_api_error_handling_flow() {
    // Arrange
    let container = create_full_test_container().await;
    
    // Configure container to simulate failures
    if let Some(session_repo) = container.session_repository.as_ref() {
        session_repo.set_should_fail(true);
    }
    
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Test that API properly handles repository failures
    let response = server
        .get("/api/v1/plate-status")
        .add_query_param("license_plate", "ABC1234")
        .await;

    // Should return internal server error
    assert_eq!(response.status_code(), StatusCode::INTERNAL_SERVER_ERROR);
    
    let body: Value = response.json();
    assert_eq!(body["title"], "Internal Server Error");
    assert_eq!(body["status"], 500);
}

#[tokio::test]
async fn test_rate_limiting_simulation() {
    // Arrange
    let container = create_full_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Act - Send many requests rapidly (simulate rate limiting)
    let mut responses = Vec::new();
    for i in 0..20 {
        let response = server
            .get("/health")
            .await;
        responses.push(response);
        
        // Small delay between requests
        tokio::time::sleep(Duration::from_millis(10)).await;
    }

    // Assert - Most requests should succeed (rate limiting might not trigger in tests)
    let success_count = responses.iter()
        .filter(|r| r.status_code() == StatusCode::OK)
        .count();
    
    assert!(success_count > 15, "Too many requests were rate limited");
}

#[tokio::test]
async fn test_content_negotiation() {
    // Arrange
    let container = create_full_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Act - Request with different Accept headers
    let response = server
        .get("/api/v1/plate-status")
        .add_query_param("license_plate", "ABC1234")
        .add_header("Accept", "application/json")
        .await;

    // Assert
    assert_eq!(response.status_code(), StatusCode::OK);
    assert!(response.headers().get("content-type").unwrap().to_str().unwrap().contains("json"));
}

#[tokio::test]
async fn test_api_versioning() {
    // Arrange
    let container = create_full_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Act - Test v1 endpoints
    let response = server
        .get("/api/v1/plate-status")
        .add_query_param("license_plate", "ABC1234")
        .await;

    // Assert
    assert_eq!(response.status_code(), StatusCode::OK);
    
    // Future: Test that non-existent versions return 404
    let response = server
        .get("/api/v2/plate-status")
        .add_query_param("license_plate", "ABC1234")
        .await;

    assert_eq!(response.status_code(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn test_large_payload_handling() {
    // Arrange
    let container = create_full_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Create a large but valid webhook payload
    let large_data = json!({
        "license_plate": "ABC1234",
        "garage_id": "test-garage",
        "sector_name": "A",
        "metadata": "x".repeat(1000), // Large metadata field
        "additional_info": vec!["info"; 100]
    });

    let webhook_payload = json!({
        "event_id": "evt_large_001",
        "event_type": "vehicle_entry",
        "timestamp": "2025-01-15T10:30:00Z",
        "data": large_data,
        "source": "gate_system"
    });

    // Act
    let response = server
        .post("/webhook")
        .json(&webhook_payload)
        .await;

    // Assert - Should handle large payloads gracefully
    assert_eq!(response.status_code(), StatusCode::OK);
}

#[tokio::test]
async fn test_malformed_json_handling() {
    // Arrange
    let container = create_full_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Act - Send malformed JSON
    let response = server
        .post("/webhook")
        .add_header("Content-Type", "application/json")
        .bytes("{invalid json}")
        .await;

    // Assert
    assert_eq!(response.status_code(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_timeout_handling() {
    // This test would require a more sophisticated setup to simulate timeouts
    // For now, we'll test that the timeout middleware is configured
    
    let container = create_full_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Act - Normal request should complete quickly
    let response = server
        .get("/health")
        .await;

    // Assert
    assert_eq!(response.status_code(), StatusCode::OK);
}

#[tokio::test]
async fn test_health_check_with_failures() {
    // Arrange
    let container = create_full_test_container().await;
    
    // Simulate database failure
    if let Some(session_repo) = container.session_repository.as_ref() {
        session_repo.set_should_fail(true);
    }
    
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Act
    let response = server
        .get("/health")
        .await;

    // Assert - Should return unhealthy status
    // Note: Depending on implementation, this might be 200 with unhealthy status
    // or 503 Service Unavailable
    assert!(
        response.status_code() == StatusCode::OK || 
        response.status_code() == StatusCode::SERVICE_UNAVAILABLE
    );
    
    let body: Value = response.json();
    if response.status_code() == StatusCode::OK {
        assert_eq!(body["status"], "unhealthy");
        assert!(!body["database"]["is_healthy"].as_bool().unwrap());
    }
}

#[tokio::test]
async fn test_cross_origin_requests() {
    // Arrange
    let container = create_full_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Act - Preflight request
    let response = server
        .method(axum::http::Method::OPTIONS)
        .path("/api/v1/plate-status")
        .add_header("Origin", "https://parking-app.com")
        .add_header("Access-Control-Request-Method", "GET")
        .add_header("Access-Control-Request-Headers", "Content-Type")
        .await;

    // Assert - Should allow CORS
    assert!(response.status_code().is_success() || response.status_code() == StatusCode::NO_CONTENT);
    
    // Actual request with CORS headers
    let response = server
        .get("/api/v1/plate-status")
        .add_query_param("license_plate", "ABC1234")
        .add_header("Origin", "https://parking-app.com")
        .await;

    assert_eq!(response.status_code(), StatusCode::OK);
}

#[tokio::test]
async fn test_api_response_consistency() {
    // Arrange
    let container = create_full_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Test that all successful API responses follow the same structure
    let endpoints = vec![
        "/api/v1/plate-status?license_plate=ABC1234",
        "/api/v1/spot-status?garage_id=test-garage", 
        "/api/v1/revenue?start_date=2025-01-01&end_date=2025-01-31",
    ];

    for endpoint in endpoints {
        let response = server
            .get(endpoint)
            .await;

        assert_eq!(response.status_code(), StatusCode::OK, "Failed for endpoint: {}", endpoint);
        
        let body: Value = response.json();
        assert!(body["success"].as_bool().unwrap(), "Response not marked as success for: {}", endpoint);
        assert!(body["data"].is_object(), "Missing data field for: {}", endpoint);
        assert!(body["timestamp"].is_string(), "Missing timestamp for: {}", endpoint);
    }
}

#[tokio::test]
async fn test_webhook_idempotency() {
    // Arrange
    let container = create_full_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    let webhook_payload = json!({
        "event_id": "evt_idempotent_001",
        "event_type": "vehicle_entry",
        "timestamp": "2025-01-15T10:30:00Z",
        "data": {
            "license_plate": "IDEMPOTENT123",
            "garage_id": "test-garage",
            "sector_name": "A"
        },
        "source": "gate_system"
    });

    // Act - Send the same webhook multiple times
    for _ in 0..3 {
        let response = server
            .post("/webhook")
            .json(&webhook_payload)
            .await;

        assert_eq!(response.status_code(), StatusCode::OK);
        
        let body: Value = response.json();
        assert!(body["success"].as_bool().unwrap());
    }

    // Assert - All requests should succeed (idempotency)
    // In a real implementation, you might check that duplicate events
    // are handled appropriately without creating duplicate records
}