use axum::{
    http::StatusCode,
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
    routes::create_test_router,
};

async fn create_test_container() -> Arc<MockDIContainer> {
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
async fn test_plate_status_license_plate_validation() {
    // Arrange
    let container = create_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Test cases for license plate validation
    let test_cases = vec![
        ("", StatusCode::BAD_REQUEST, "empty license plate"),
        ("A", StatusCode::OK, "minimum length license plate"),
        ("AB", StatusCode::OK, "short license plate"),
        ("ABCD123456", StatusCode::OK, "maximum length license plate"),
        ("ABCD1234567", StatusCode::BAD_REQUEST, "too long license plate"),
        ("ABC-123", StatusCode::BAD_REQUEST, "license plate with hyphen"),
        ("ABC@123", StatusCode::BAD_REQUEST, "license plate with @ symbol"),
        ("ABC 123", StatusCode::BAD_REQUEST, "license plate with space"),
        ("ABC.123", StatusCode::BAD_REQUEST, "license plate with dot"),
        ("ABC123", StatusCode::OK, "valid alphanumeric license plate"),
        ("123ABC", StatusCode::OK, "valid numeric-alpha license plate"),
        ("ABC123DEF", StatusCode::OK, "valid mixed alphanumeric license plate"),
        ("ÃBÇD123", StatusCode::BAD_REQUEST, "license plate with accented characters"),
    ];

    for (license_plate, expected_status, description) in test_cases {
        // Act
        let response = server
            .get("/api/v1/plate-status")
            .add_query_param("license_plate", license_plate)
            .await;

        // Assert
        assert_eq!(
            response.status_code(), 
            expected_status,
            "Failed for {}: license_plate='{}'", 
            description, 
            license_plate
        );

        if expected_status == StatusCode::BAD_REQUEST {
            let body: Value = response.json();
            assert_eq!(body["title"], "Validation Error");
            assert!(body["errors"].is_object());
            assert!(body["errors"]["license_plate"].is_array());
        }
    }
}

#[tokio::test]
async fn test_spot_status_garage_id_validation() {
    // Arrange
    let container = create_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Test cases for garage_id validation
    let test_cases = vec![
        (None, StatusCode::BAD_REQUEST, "missing garage_id"),
        (Some(""), StatusCode::BAD_REQUEST, "empty garage_id"),
        (Some("test-garage"), StatusCode::OK, "valid garage_id"),
        (Some("garage_123"), StatusCode::OK, "garage_id with underscore"),
        (Some("garage-123"), StatusCode::OK, "garage_id with hyphen"),
        (Some("garage.123"), StatusCode::BAD_REQUEST, "garage_id with dot"),
        (Some("garage@123"), StatusCode::BAD_REQUEST, "garage_id with @ symbol"),
        (Some("garage 123"), StatusCode::BAD_REQUEST, "garage_id with space"),
    ];

    for (garage_id, expected_status, description) in test_cases {
        // Act
        let mut request = server.get("/api/v1/spot-status");
        if let Some(id) = garage_id {
            request = request.add_query_param("garage_id", id);
        }
        let response = request.await;

        // Assert
        assert_eq!(
            response.status_code(), 
            expected_status,
            "Failed for {}: garage_id={:?}", 
            description, 
            garage_id
        );

        if expected_status == StatusCode::BAD_REQUEST {
            let body: Value = response.json();
            assert_eq!(body["title"], "Validation Error");
        }
    }
}

#[tokio::test]
async fn test_spot_status_sector_name_validation() {
    // Arrange
    let container = create_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Test cases for optional sector_name validation
    let test_cases = vec![
        (Some("A"), StatusCode::OK, "single letter sector"),
        (Some("AB"), StatusCode::OK, "two letter sector"),
        (Some("A1"), StatusCode::OK, "alphanumeric sector"),
        (Some("SECTOR-A"), StatusCode::OK, "sector with hyphen"),
        (Some(""), StatusCode::BAD_REQUEST, "empty sector name"),
        (Some("A@"), StatusCode::BAD_REQUEST, "sector with @ symbol"),
        (Some("A B"), StatusCode::BAD_REQUEST, "sector with space"),
        (Some("VERY_LONG_SECTOR_NAME_THAT_EXCEEDS_REASONABLE_LIMITS"), StatusCode::BAD_REQUEST, "very long sector name"),
    ];

    for (sector_name, expected_status, description) in test_cases {
        // Act
        let mut request = server
            .get("/api/v1/spot-status")
            .add_query_param("garage_id", "test-garage");
        
        if let Some(sector) = sector_name {
            request = request.add_query_param("sector_name", sector);
        }
        
        let response = request.await;

        // Assert
        assert_eq!(
            response.status_code(), 
            expected_status,
            "Failed for {}: sector_name={:?}", 
            description, 
            sector_name
        );

        if expected_status == StatusCode::BAD_REQUEST && sector_name.is_some() {
            let body: Value = response.json();
            assert_eq!(body["title"], "Validation Error");
        }
    }
}

#[tokio::test]
async fn test_revenue_date_validation() {
    // Arrange
    let container = create_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Test cases for date validation
    let test_cases = vec![
        ("2025-01-01", "2025-01-31", StatusCode::OK, "valid date range"),
        ("2025-01-31", "2025-01-01", StatusCode::BAD_REQUEST, "end date before start date"),
        ("2025-13-01", "2025-01-31", StatusCode::BAD_REQUEST, "invalid month in start date"),
        ("2025-01-01", "2025-13-31", StatusCode::BAD_REQUEST, "invalid month in end date"),
        ("2025-01-32", "2025-01-31", StatusCode::BAD_REQUEST, "invalid day in start date"),
        ("2025-01-01", "2025-01-32", StatusCode::BAD_REQUEST, "invalid day in end date"),
        ("2024-02-29", "2024-03-01", StatusCode::OK, "leap year date"),
        ("2025-02-29", "2025-03-01", StatusCode::BAD_REQUEST, "non-leap year invalid date"),
        ("25-01-01", "2025-01-31", StatusCode::BAD_REQUEST, "invalid year format"),
        ("2025/01/01", "2025-01-31", StatusCode::BAD_REQUEST, "wrong date format with slashes"),
        ("01-01-2025", "2025-01-31", StatusCode::BAD_REQUEST, "wrong date format DD-MM-YYYY"),
        ("not-a-date", "2025-01-31", StatusCode::BAD_REQUEST, "completely invalid start date"),
        ("2025-01-01", "not-a-date", StatusCode::BAD_REQUEST, "completely invalid end date"),
    ];

    for (start_date, end_date, expected_status, description) in test_cases {
        // Act
        let response = server
            .get("/api/v1/revenue")
            .add_query_param("start_date", start_date)
            .add_query_param("end_date", end_date)
            .await;

        // Assert
        assert_eq!(
            response.status_code(), 
            expected_status,
            "Failed for {}: start_date='{}', end_date='{}'", 
            description, 
            start_date,
            end_date
        );

        if expected_status == StatusCode::BAD_REQUEST {
            let body: Value = response.json();
            assert_eq!(body["title"], "Validation Error");
        }
    }
}

#[tokio::test]
async fn test_revenue_sector_validation() {
    // Arrange
    let container = create_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Test cases for optional sector validation
    let test_cases = vec![
        (Some("A"), StatusCode::OK, "valid single letter sector"),
        (Some("AB"), StatusCode::OK, "valid two letter sector"),
        (Some("A1"), StatusCode::OK, "valid alphanumeric sector"),
        (Some("SECTOR-A"), StatusCode::OK, "valid sector with hyphen"),
        (Some(""), StatusCode::BAD_REQUEST, "empty sector"),
        (Some("A@B"), StatusCode::BAD_REQUEST, "sector with @ symbol"),
        (Some("A B"), StatusCode::BAD_REQUEST, "sector with space"),
        (None, StatusCode::OK, "no sector parameter"),
    ];

    for (sector, expected_status, description) in test_cases {
        // Act
        let mut request = server
            .get("/api/v1/revenue")
            .add_query_param("start_date", "2025-01-01")
            .add_query_param("end_date", "2025-01-31");
        
        if let Some(s) = sector {
            request = request.add_query_param("sector", s);
        }
        
        let response = request.await;

        // Assert
        assert_eq!(
            response.status_code(), 
            expected_status,
            "Failed for {}: sector={:?}", 
            description, 
            sector
        );

        if expected_status == StatusCode::BAD_REQUEST && sector.is_some() {
            let body: Value = response.json();
            assert_eq!(body["title"], "Validation Error");
        }
    }
}

#[tokio::test]
async fn test_webhook_payload_validation() {
    // Arrange
    let container = create_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Test cases for webhook payload validation
    let test_cases = vec![
        (
            json!({
                "event_id": "evt_123",
                "event_type": "vehicle_entry",
                "timestamp": "2025-01-15T10:30:00Z",
                "data": {
                    "license_plate": "ABC123",
                    "garage_id": "test-garage",
                    "sector_name": "A"
                },
                "source": "gate_system"
            }),
            StatusCode::OK,
            "valid webhook payload"
        ),
        (
            json!({
                "event_id": "",
                "event_type": "vehicle_entry",
                "timestamp": "2025-01-15T10:30:00Z",
                "data": {},
                "source": "gate_system"
            }),
            StatusCode::BAD_REQUEST,
            "empty event_id"
        ),
        (
            json!({
                "event_id": "evt_123",
                "event_type": "invalid_type",
                "timestamp": "2025-01-15T10:30:00Z",
                "data": {},
                "source": "gate_system"
            }),
            StatusCode::BAD_REQUEST,
            "invalid event_type"
        ),
        (
            json!({
                "event_id": "evt_123",
                "event_type": "vehicle_entry",
                "timestamp": "invalid-timestamp",
                "data": {},
                "source": "gate_system"
            }),
            StatusCode::BAD_REQUEST,
            "invalid timestamp format"
        ),
        (
            json!({
                "event_id": "evt_123",
                "event_type": "vehicle_entry",
                "timestamp": "2025-01-15T10:30:00Z",
                "data": {},
                "source": ""
            }),
            StatusCode::BAD_REQUEST,
            "empty source"
        ),
        (
            json!({}),
            StatusCode::BAD_REQUEST,
            "empty payload"
        ),
        (
            json!({
                "event_type": "vehicle_entry",
                "timestamp": "2025-01-15T10:30:00Z",
                "data": {},
                "source": "gate_system"
            }),
            StatusCode::BAD_REQUEST,
            "missing event_id"
        ),
    ];

    for (payload, expected_status, description) in test_cases {
        // Act
        let response = server
            .post("/webhook")
            .json(&payload)
            .await;

        // Assert
        assert_eq!(
            response.status_code(), 
            expected_status,
            "Failed for {}", 
            description
        );

        if expected_status == StatusCode::BAD_REQUEST {
            let body: Value = response.json();
            assert_eq!(body["title"], "Validation Error");
            assert!(body["errors"].is_object());
        }
    }
}

#[tokio::test]
async fn test_webhook_event_type_validation() {
    // Arrange
    let container = create_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Test valid event types
    let valid_event_types = vec![
        "vehicle_entry",
        "vehicle_parked", 
        "vehicle_exit",
        "spot_status_changed",
    ];

    for event_type in valid_event_types {
        let payload = json!({
            "event_id": format!("evt_{}_test", event_type),
            "event_type": event_type,
            "timestamp": "2025-01-15T10:30:00Z",
            "data": {
                "license_plate": "TEST123",
                "garage_id": "test-garage"
            },
            "source": "gate_system"
        });

        // Act
        let response = server
            .post("/webhook")
            .json(&payload)
            .await;

        // Assert
        assert_eq!(
            response.status_code(), 
            StatusCode::OK,
            "Valid event type '{}' should be accepted", 
            event_type
        );
    }

    // Test invalid event types
    let invalid_event_types = vec![
        "",
        "invalid_event",
        "vehicle_entrance", // close but not exact
        "VEHICLE_ENTRY", // wrong case
        "vehicle entry", // with space
    ];

    for event_type in invalid_event_types {
        let payload = json!({
            "event_id": "evt_invalid_test",
            "event_type": event_type,
            "timestamp": "2025-01-15T10:30:00Z",
            "data": {},
            "source": "gate_system"
        });

        // Act
        let response = server
            .post("/webhook")
            .json(&payload)
            .await;

        // Assert
        assert_eq!(
            response.status_code(), 
            StatusCode::BAD_REQUEST,
            "Invalid event type '{}' should be rejected", 
            event_type
        );
    }
}

#[tokio::test]
async fn test_nested_validation_error_details() {
    // Arrange
    let container = create_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Test complex validation scenario with multiple errors
    let payload = json!({
        "event_id": "", // invalid: empty
        "event_type": "invalid_type", // invalid: not in enum
        "timestamp": "not-a-timestamp", // invalid: wrong format
        "data": {},
        "source": "" // invalid: empty
    });

    // Act
    let response = server
        .post("/webhook")
        .json(&payload)
        .await;

    // Assert
    assert_eq!(response.status_code(), StatusCode::BAD_REQUEST);
    
    let body: Value = response.json();
    assert_eq!(body["title"], "Validation Error");
    assert_eq!(body["status"], 400);
    assert!(body["errors"].is_object());
    
    let errors = &body["errors"];
    // Should have errors for multiple fields
    assert!(errors["event_id"].is_array() || errors["event_type"].is_array() || 
            errors["timestamp"].is_array() || errors["source"].is_array());
}

#[tokio::test]
async fn test_query_parameter_validation_edge_cases() {
    // Arrange
    let container = create_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Test URL encoding and special characters
    let test_cases = vec![
        ("ABC%20123", StatusCode::BAD_REQUEST, "URL encoded space in license plate"),
        ("ABC%2B123", StatusCode::BAD_REQUEST, "URL encoded plus in license plate"),
        ("ABC+123", StatusCode::BAD_REQUEST, "plus sign in license plate"),
        ("ABC%40123", StatusCode::BAD_REQUEST, "URL encoded @ in license plate"),
        ("ABC123%", StatusCode::BAD_REQUEST, "percent sign in license plate"),
    ];

    for (license_plate, expected_status, description) in test_cases {
        // Act
        let response = server
            .get("/api/v1/plate-status")
            .add_query_param("license_plate", license_plate)
            .await;

        // Assert
        assert_eq!(
            response.status_code(), 
            expected_status,
            "Failed for {}: license_plate='{}'", 
            description, 
            license_plate
        );
    }
}

#[tokio::test]
async fn test_unicode_validation() {
    // Arrange
    let container = create_test_container().await;
    let app = create_test_router(container);
    let server = TestServer::new(app).unwrap();

    // Test Unicode characters in license plates (should be rejected)
    let unicode_test_cases = vec![
        ("ABCΔ123", "Greek letter delta"),
        ("ABC中123", "Chinese character"),
        ("ABC🚗123", "Car emoji"),
        ("ABCñ123", "Spanish ñ"),
        ("ABCé123", "French é"),
    ];

    for (license_plate, description) in unicode_test_cases {
        // Act
        let response = server
            .get("/api/v1/plate-status")
            .add_query_param("license_plate", license_plate)
            .await;

        // Assert
        assert_eq!(
            response.status_code(), 
            StatusCode::BAD_REQUEST,
            "Unicode characters should be rejected: {} ({})", 
            license_plate,
            description
        );

        let body: Value = response.json();
        assert_eq!(body["title"], "Validation Error");
    }
}