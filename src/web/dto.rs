use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

// Webhook event DTOs - matching specification exactly

#[derive(Debug, Deserialize, Serialize)]
pub struct EntryEvent {
    pub license_plate: String,
    pub entry_time: DateTime<Utc>,
    pub event_type: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct ParkedEvent {
    pub license_plate: String,
    pub lat: f64,
    pub lng: f64,
    pub event_type: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct ExitEvent {
    pub license_plate: String,
    pub exit_time: DateTime<Utc>,
    pub event_type: String,
}

// API Response DTOs

#[derive(Debug, Serialize)]
pub struct PlateStatusResponse {
    pub license_plate: String,
    pub is_parked: bool,
    pub spot_id: Option<u32>,
    pub sector: Option<String>,
    pub entry_time: Option<DateTime<Utc>>,
    pub parking_duration_minutes: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct SpotStatusResponse {
    pub spot_id: u32,
    pub sector: String,
    pub is_occupied: bool,
    pub occupant_license_plate: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct RevenueResponse {
    pub sector: String,
    pub total_revenue: f64,
    pub session_count: u32,
    pub date_from: String,
    pub date_to: String,
}

// Query parameters

#[derive(Debug, Deserialize)]
pub struct PlateStatusQuery {
    pub license_plate: String,
}

#[derive(Debug, Deserialize)]
pub struct SpotStatusQuery {
    pub spot_id: u32,
}

#[derive(Debug, Deserialize)]
pub struct RevenueQuery {
    pub sector: Option<String>,
    pub date_from: Option<String>,
    pub date_to: Option<String>,
}
