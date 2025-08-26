use axum_test::TestServer;
use serde_json::json;
use std::sync::Arc;

use parking_system::domain::entities::garage::{GarageConfig, GarageSector, ParkingSpot};
use parking_system::web::handlers::AppState;
use parking_system::web::routes::create_app_router;

/// Create a test garage configuration
fn create_test_garage_config() -> GarageConfig {
    GarageConfig {
        garage: vec![GarageSector {
            sector: "A".to_string(),
            base_price: 10.0,
            max_capacity: 100,
        }],
        spots: vec![
            ParkingSpot {
                id: 1,
                sector: "A".to_string(),
                lat: -23.561684,
                lng: -46.655981,
                is_occupied: false,
            },
            ParkingSpot {
                id: 2,
                sector: "A".to_string(),
                lat: -23.561685,
                lng: -46.655982,
                is_occupied: false,
            },
        ],
    }
}

/// Create test server with sample garage config
async fn create_test_server() -> TestServer {
    let garage_config = create_test_garage_config();
    let app_state = Arc::new(AppState::new(garage_config));
    let app = create_app_router(app_state);
    TestServer::new(app).unwrap()
}

#[tokio::test]
async fn test_plate_status_not_found() {
    let server = create_test_server().await;

    let response = server
        .get("/plate-status")
        .add_query_param("license_plate", "ABC1234")
        .await;

    assert_eq!(response.status_code(), 200);
    let body: serde_json::Value = response.json();
    assert_eq!(body["license_plate"], "ABC1234");
    assert_eq!(body["is_parked"], false);
    assert!(body["spot_id"].is_null());
}

#[tokio::test]
async fn test_spot_status() {
    let server = create_test_server().await;

    let response = server
        .get("/spot-status")
        .add_query_param("spot_id", "1")
        .await;

    assert_eq!(response.status_code(), 200);
    let body: serde_json::Value = response.json();
    assert_eq!(body["spot_id"], 1);
    assert_eq!(body["sector"], "A");
    assert_eq!(body["is_occupied"], false);
    assert!(body["occupant_license_plate"].is_null());
}

#[tokio::test]
async fn test_spot_status_not_found() {
    let server = create_test_server().await;

    let response = server
        .get("/spot-status")
        .add_query_param("spot_id", "999")
        .await;

    assert_eq!(response.status_code(), 404);
}

#[tokio::test]
async fn test_revenue_empty() {
    let server = create_test_server().await;

    let response = server.get("/revenue").await;

    assert_eq!(response.status_code(), 200);
    let body: serde_json::Value = response.json();
    assert!(body.is_array());
    let revenues = body.as_array().unwrap();
    assert_eq!(revenues.len(), 1); // One sector
    assert_eq!(revenues[0]["sector"], "A");
    assert_eq!(revenues[0]["total_revenue"], 0.0);
    assert_eq!(revenues[0]["session_count"], 0);
}

#[tokio::test]
async fn test_webhook_entry_event() {
    let server = create_test_server().await;

    let entry_payload = json!({
        "license_plate": "ZUL0001",
        "entry_time": "2025-01-01T12:00:00.000Z",
        "event_type": "ENTRY"
    });

    let response = server.post("/webhook").json(&entry_payload).await;

    assert_eq!(response.status_code(), 200);
    let body: serde_json::Value = response.json();
    assert_eq!(body["status"], "success");
    assert_eq!(body["message"], "Entry processed");
    assert!(body["entry_price"].is_number());
}

#[tokio::test]
async fn test_webhook_parked_event() {
    let server = create_test_server().await;

    // First, send ENTRY event
    let entry_payload = json!({
        "license_plate": "ZUL0001",
        "entry_time": "2025-01-01T12:00:00.000Z",
        "event_type": "ENTRY"
    });

    server.post("/webhook").json(&entry_payload).await;

    // Then, send PARKED event
    let parked_payload = json!({
        "license_plate": "ZUL0001",
        "lat": -23.561684,
        "lng": -46.655981,
        "event_type": "PARKED"
    });

    let response = server.post("/webhook").json(&parked_payload).await;

    assert_eq!(response.status_code(), 200);
    let body: serde_json::Value = response.json();
    assert_eq!(body["status"], "success");
    assert_eq!(body["message"], "Vehicle parked");
    assert!(body["spot_id"].is_number());
}

#[tokio::test]
async fn test_webhook_exit_event() {
    let server = create_test_server().await;

    // First, send ENTRY event
    let entry_payload = json!({
        "license_plate": "ZUL0001",
        "entry_time": "2025-01-01T12:00:00.000Z",
        "event_type": "ENTRY"
    });

    server.post("/webhook").json(&entry_payload).await;

    // Then, send PARKED event
    let parked_payload = json!({
        "license_plate": "ZUL0001",
        "lat": -23.561684,
        "lng": -46.655981,
        "event_type": "PARKED"
    });

    server.post("/webhook").json(&parked_payload).await;

    // Finally, send EXIT event
    let exit_payload = json!({
        "license_plate": "ZUL0001",
        "exit_time": "2025-01-01T12:30:00.000Z", // 30 minutes later (should be free)
        "event_type": "EXIT"
    });

    let response = server.post("/webhook").json(&exit_payload).await;

    assert_eq!(response.status_code(), 200);
    let body: serde_json::Value = response.json();
    assert_eq!(body["status"], "success");
    assert_eq!(body["message"], "Exit processed");
    assert_eq!(body["final_price"], 0.0); // First 30 minutes free
}

#[tokio::test]
async fn test_complete_parking_workflow() {
    let server = create_test_server().await;

    // Step 1: ENTRY
    let entry_payload = json!({
        "license_plate": "ZUL0001",
        "entry_time": "2025-01-01T12:00:00.000Z",
        "event_type": "ENTRY"
    });

    let response = server.post("/webhook").json(&entry_payload).await;
    assert_eq!(response.status_code(), 200);

    // Step 2: Check plate status after entry
    let response = server
        .get("/plate-status")
        .add_query_param("license_plate", "ZUL0001")
        .await;

    assert_eq!(response.status_code(), 200);
    let body: serde_json::Value = response.json();
    assert_eq!(body["is_parked"], true);
    assert_eq!(body["spot_id"], 0); // Not yet assigned

    // Step 3: PARKED
    let parked_payload = json!({
        "license_plate": "ZUL0001",
        "lat": -23.561684,
        "lng": -46.655981,
        "event_type": "PARKED"
    });

    let response = server.post("/webhook").json(&parked_payload).await;
    assert_eq!(response.status_code(), 200);

    // Step 4: Check spot status
    let response = server
        .get("/spot-status")
        .add_query_param("spot_id", "1")
        .await;

    assert_eq!(response.status_code(), 200);
    let body: serde_json::Value = response.json();
    assert_eq!(body["is_occupied"], true);
    assert_eq!(body["occupant_license_plate"], "ZUL0001");

    // Step 5: EXIT after 1 hour (should charge)
    let exit_payload = json!({
        "license_plate": "ZUL0001",
        "exit_time": "2025-01-01T13:30:00.000Z", // 1.5 hours later
        "event_type": "EXIT"
    });

    let response = server.post("/webhook").json(&exit_payload).await;
    assert_eq!(response.status_code(), 200);
    let body: serde_json::Value = response.json();
    assert_eq!(body["status"], "success");
    // Should charge for 1 hour (first 30 min free, then 1 hour at base price)
    assert!(body["final_price"].as_f64().unwrap() > 0.0);

    // Step 6: Check revenue
    let response = server.get("/revenue").await;
    assert_eq!(response.status_code(), 200);
    let body: serde_json::Value = response.json();
    let revenues = body.as_array().unwrap();
    assert_eq!(revenues[0]["session_count"], 1);
    assert!(revenues[0]["total_revenue"].as_f64().unwrap() > 0.0);
}

#[tokio::test]
async fn test_dynamic_pricing() {
    // This test would need a more complex setup to test different occupancy levels
    // For now, test that pricing calculation works
    let garage_config = create_test_garage_config();

    // Test empty garage (< 25% occupancy) - should get discount
    let price = garage_config.get_dynamic_price("A");
    assert_eq!(price, 9.0); // 10.0 * 0.9 (10% discount)
}

#[tokio::test]
async fn test_invalid_webhook_event_type() {
    let server = create_test_server().await;

    let invalid_payload = json!({
        "license_plate": "ZUL0001",
        "entry_time": "2025-01-01T12:00:00.000Z",
        "event_type": "INVALID"
    });

    let response = server.post("/webhook").json(&invalid_payload).await;

    assert_eq!(response.status_code(), 400);
}

#[tokio::test]
async fn test_malformed_webhook_payload() {
    let server = create_test_server().await;

    let malformed_payload = json!({
        "invalid": "payload"
    });

    let response = server.post("/webhook").json(&malformed_payload).await;

    assert_eq!(response.status_code(), 400);
}
