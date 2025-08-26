use axum::{
    routing::{get, post},
    Router,
};
use std::sync::Arc;

use crate::web::handlers::{
    get_plate_status, get_revenue, get_spot_status, webhook_handler, AppState,
};

/// Create the application router with simple endpoints
pub fn create_app_router(app_state: Arc<AppState>) -> Router {
    Router::new()
        // API endpoints (without /api/v1 prefix as per specification)
        .route("/plate-status", get(get_plate_status))
        .route("/spot-status", get(get_spot_status))
        .route("/revenue", get(get_revenue))
        // Webhook endpoint
        .route("/webhook", post(webhook_handler))
        .with_state(app_state)
}
