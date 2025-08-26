use axum::{
    extract::{Query, State},
    http::StatusCode,
    response::Json,
};
use chrono::Utc;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{error, info, warn};

use crate::domain::entities::garage::{GarageConfig, ParkingSession};
use crate::web::dto::*;

// Application state
pub struct AppState {
    pub garage_config: Arc<RwLock<GarageConfig>>,
    pub sessions: Arc<RwLock<HashMap<String, ParkingSession>>>,
}

impl AppState {
    pub fn new(garage_config: GarageConfig) -> Self {
        Self {
            garage_config: Arc::new(RwLock::new(garage_config)),
            sessions: Arc::new(RwLock::new(HashMap::new())),
        }
    }
}

/// GET /plate-status - Check if a license plate is currently parked
pub async fn get_plate_status(
    State(state): State<Arc<AppState>>,
    Query(params): Query<PlateStatusQuery>,
) -> Result<Json<PlateStatusResponse>, StatusCode> {
    let sessions = state.sessions.read().await;

    if let Some(session) = sessions.get(&params.license_plate) {
        // Vehicle is in the system
        let is_parked = session.exit_time.is_none();
        let parking_duration = if is_parked {
            Some(
                Utc::now()
                    .signed_duration_since(session.entry_time)
                    .num_minutes(),
            )
        } else {
            None
        };

        Ok(Json(PlateStatusResponse {
            license_plate: params.license_plate,
            is_parked,
            spot_id: Some(session.spot_id),
            sector: Some(session.sector.clone()),
            entry_time: Some(session.entry_time),
            parking_duration_minutes: parking_duration,
        }))
    } else {
        // Vehicle not found
        Ok(Json(PlateStatusResponse {
            license_plate: params.license_plate,
            is_parked: false,
            spot_id: None,
            sector: None,
            entry_time: None,
            parking_duration_minutes: None,
        }))
    }
}

/// GET /spot-status - Check status of a specific parking spot
pub async fn get_spot_status(
    State(state): State<Arc<AppState>>,
    Query(params): Query<SpotStatusQuery>,
) -> Result<Json<SpotStatusResponse>, StatusCode> {
    let garage_config = state.garage_config.read().await;

    if let Some(spot) = garage_config.spots.iter().find(|s| s.id == params.spot_id) {
        let occupant = if spot.occupied {
            let sessions = state.sessions.read().await;
            sessions
                .values()
                .find(|session| session.spot_id == params.spot_id && session.exit_time.is_none())
                .map(|session| session.license_plate.clone())
        } else {
            None
        };

        Ok(Json(SpotStatusResponse {
            spot_id: params.spot_id,
            sector: spot.sector.clone(),
            is_occupied: spot.occupied,
            occupant_license_plate: occupant,
        }))
    } else {
        Err(StatusCode::NOT_FOUND)
    }
}

/// GET /revenue - Calculate revenue by sector and date range
pub async fn get_revenue(
    State(state): State<Arc<AppState>>,
    Query(params): Query<RevenueQuery>,
) -> Result<Json<Vec<RevenueResponse>>, StatusCode> {
    let sessions = state.sessions.read().await;
    let garage_config = state.garage_config.read().await;

    let date_from = params.date_from.unwrap_or_else(|| "2025-01-01".to_string());
    let date_to = params.date_to.unwrap_or_else(|| "2025-12-31".to_string());

    let mut revenue_by_sector: HashMap<String, (f64, u32)> = HashMap::new();

    for session in sessions.values() {
        // Filter by sector if specified
        if let Some(ref filter_sector) = params.sector {
            if &session.sector != filter_sector {
                continue;
            }
        }

        // Include completed sessions (with exit_time and final_price)
        if let Some(final_price) = session.final_price {
            let entry = revenue_by_sector
                .entry(session.sector.clone())
                .or_insert((0.0, 0));
            entry.0 += final_price;
            entry.1 += 1;
        }
    }

    let mut responses = Vec::new();
    for (sector, (total_revenue, session_count)) in revenue_by_sector {
        responses.push(RevenueResponse {
            sector,
            total_revenue,
            session_count,
            date_from: date_from.clone(),
            date_to: date_to.clone(),
        });
    }

    // If no sessions found, return empty result for all sectors
    if responses.is_empty() && params.sector.is_none() {
        for sector_config in &garage_config.garage {
            responses.push(RevenueResponse {
                sector: sector_config.sector.clone(),
                total_revenue: 0.0,
                session_count: 0,
                date_from: date_from.clone(),
                date_to: date_to.clone(),
            });
        }
    }

    Ok(Json(responses))
}

/// POST /webhook - Handle parking events from simulator
pub async fn webhook_handler(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<serde_json::Value>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let event_type = payload
        .get("event_type")
        .and_then(|v| v.as_str())
        .ok_or(StatusCode::BAD_REQUEST)?;

    match event_type {
        "ENTRY" => handle_entry_event(state, payload).await,
        "PARKED" => handle_parked_event(state, payload).await,
        "EXIT" => handle_exit_event(state, payload).await,
        _ => {
            warn!("Unknown event type: {}", event_type);
            Err(StatusCode::BAD_REQUEST)
        }
    }
}

async fn handle_entry_event(
    state: Arc<AppState>,
    payload: serde_json::Value,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let entry_event: EntryEvent =
        serde_json::from_value(payload).map_err(|_| StatusCode::BAD_REQUEST)?;

    info!(
        "Processing ENTRY event for vehicle: {}",
        entry_event.license_plate
    );

    let garage_config = state.garage_config.read().await;
    let mut sessions = state.sessions.write().await;

    // Check if vehicle already has an active session
    if sessions.contains_key(&entry_event.license_plate) {
        warn!(
            "Vehicle {} already has an active session",
            entry_event.license_plate
        );
        return Err(StatusCode::CONFLICT);
    }

    // Find any available spot (we'll assign specific spot in PARKED event)
    // For now, just use the first sector
    let first_sector = garage_config
        .garage
        .first()
        .ok_or(StatusCode::INTERNAL_SERVER_ERROR)?
        .sector
        .clone();

    // Check if sector is full
    if garage_config.is_sector_full(&first_sector) {
        warn!("Sector {} is full, rejecting entry", first_sector);
        return Err(StatusCode::SERVICE_UNAVAILABLE);
    }

    // Get dynamic price at entry time
    let entry_price = garage_config.get_dynamic_price(&first_sector);

    // Create temporary session (spot will be assigned in PARKED event)
    let session = ParkingSession {
        license_plate: entry_event.license_plate.clone(),
        spot_id: 0, // Will be assigned in PARKED event
        sector: first_sector,
        entry_time: entry_event.entry_time,
        parked_time: None,
        exit_time: None,
        final_price: None,
        entry_price,
    };

    sessions.insert(entry_event.license_plate, session);

    info!("Entry processed successfully with price: {}", entry_price);

    Ok(Json(serde_json::json!({
        "status": "success",
        "message": "Entry processed",
        "entry_price": entry_price
    })))
}

async fn handle_parked_event(
    state: Arc<AppState>,
    payload: serde_json::Value,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let parked_event: ParkedEvent =
        serde_json::from_value(payload).map_err(|_| StatusCode::BAD_REQUEST)?;

    info!(
        "Processing PARKED event for vehicle: {}",
        parked_event.license_plate
    );

    let mut garage_config = state.garage_config.write().await;
    let mut sessions = state.sessions.write().await;

    // Find the session
    let session = sessions
        .get_mut(&parked_event.license_plate)
        .ok_or(StatusCode::NOT_FOUND)?;

    // Find the closest parking spot
    if let Some(spot) = garage_config.find_spot_by_coordinates(parked_event.lat, parked_event.lng) {
        spot.occupy();
        session.spot_id = spot.id;
        session.parked_time = Some(Utc::now());

        info!(
            "Vehicle {} parked at spot {}",
            parked_event.license_plate, spot.id
        );

        Ok(Json(serde_json::json!({
            "status": "success",
            "message": "Vehicle parked",
            "spot_id": spot.id
        })))
    } else {
        error!(
            "No available spot found at coordinates ({}, {})",
            parked_event.lat, parked_event.lng
        );
        Err(StatusCode::NOT_FOUND)
    }
}

async fn handle_exit_event(
    state: Arc<AppState>,
    payload: serde_json::Value,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let exit_event: ExitEvent =
        serde_json::from_value(payload).map_err(|_| StatusCode::BAD_REQUEST)?;

    info!(
        "Processing EXIT event for vehicle: {}",
        exit_event.license_plate
    );

    let mut garage_config = state.garage_config.write().await;
    let mut sessions = state.sessions.write().await;

    // Find and update the session
    if let Some(session) = sessions.get_mut(&exit_event.license_plate) {
        let final_price = session.exit(exit_event.exit_time);

        // Free the parking spot
        garage_config.free_spot(session.spot_id);

        info!(
            "Vehicle {} exited with final price: {}",
            exit_event.license_plate, final_price
        );

        Ok(Json(serde_json::json!({
            "status": "success",
            "message": "Exit processed",
            "final_price": final_price
        })))
    } else {
        warn!(
            "No active session found for vehicle: {}",
            exit_event.license_plate
        );
        Err(StatusCode::NOT_FOUND)
    }
}
