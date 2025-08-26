use std::sync::Arc;
use tokio::net::TcpListener;
use tracing::{error, info};

mod domain;
mod web;

use domain::entities::garage::GarageConfig;
use web::handlers::AppState;
use web::routes::create_app_router;

/// Fetch garage configuration from simulator
async fn fetch_garage_config() -> Result<GarageConfig, Box<dyn std::error::Error>> {
    let client = reqwest::Client::new();
    let response = client.get("http://localhost:3000/garage").send().await?;

    if !response.status().is_success() {
        return Err(format!("Failed to fetch garage config: {}", response.status()).into());
    }

    let config: GarageConfig = response.json().await?;
    info!(
        "Fetched garage configuration: {} sectors, {} spots",
        config.garage.len(),
        config.spots.len()
    );

    Ok(config)
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize logging
    tracing_subscriber::fmt::init();

    info!("Starting Parking System...");

    // Fetch garage configuration from simulator
    let garage_config = match fetch_garage_config().await {
        Ok(config) => config,
        Err(e) => {
            error!("Failed to fetch garage configuration: {}", e);
            error!("Make sure the simulator is running: docker run -d --network=\"host\" cfontes0estapar/garage-sim:1.0.0");
            std::process::exit(1);
        }
    };

    // Create application state
    let app_state = Arc::new(AppState::new(garage_config));

    // Create router
    let app = create_app_router(app_state);

    // Start server on port 3003 (as specified)
    let listener = TcpListener::bind("0.0.0.0:3003").await?;
    info!("Server running on http://0.0.0.0:3003");
    info!("Webhook endpoint: http://localhost:3003/webhook");
    info!("API endpoints:");
    info!("  GET /plate-status?license_plate=<plate>");
    info!("  GET /spot-status?spot_id=<id>");
    info!("  GET /revenue?sector=<sector>&date_from=<date>&date_to=<date>");

    axum::serve(listener, app).await?;

    Ok(())
}
