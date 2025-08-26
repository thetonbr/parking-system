use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Garage sector configuration from simulator
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GarageSector {
    pub sector: String,
    pub base_price: f64,
    pub max_capacity: u32,
}

/// Parking spot from simulator
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ParkingSpot {
    pub id: u32,
    pub sector: String,
    pub lat: f64,
    pub lng: f64,
    pub occupied: bool,
}

impl ParkingSpot {
    pub fn occupy(&mut self) {
        self.occupied = true;
    }

    pub fn free(&mut self) {
        self.occupied = false;
    }
}

/// Complete garage configuration from simulator
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GarageConfig {
    pub garage: Vec<GarageSector>,
    pub spots: Vec<ParkingSpot>,
}

/// Parking session
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParkingSession {
    pub license_plate: String,
    pub spot_id: u32,
    pub sector: String,
    pub entry_time: DateTime<Utc>,
    pub parked_time: Option<DateTime<Utc>>,
    pub exit_time: Option<DateTime<Utc>>,
    pub final_price: Option<f64>,
    pub entry_price: f64,
}

impl GarageConfig {
    /// Calculate occupancy percentage for a sector
    pub fn sector_occupancy_percentage(&self, sector: &str) -> f64 {
        let spots_in_sector: Vec<_> = self.spots.iter().filter(|s| s.sector == sector).collect();
        if spots_in_sector.is_empty() {
            return 0.0;
        }

        let occupied_spots = spots_in_sector.iter().filter(|s| s.occupied).count();
        (occupied_spots as f64 / spots_in_sector.len() as f64) * 100.0
    }

    /// Check if sector is at full capacity
    pub fn is_sector_full(&self, sector: &str) -> bool {
        self.sector_occupancy_percentage(sector) >= 100.0
    }

    /// Get base price for a sector
    pub fn get_base_price(&self, sector: &str) -> f64 {
        self.garage
            .iter()
            .find(|g| g.sector == sector)
            .map(|g| g.base_price)
            .unwrap_or(10.0)
    }

    /// Get dynamic price based on occupancy (applied at entry)
    pub fn get_dynamic_price(&self, sector: &str) -> f64 {
        let base_price = self.get_base_price(sector);
        let occupancy = self.sector_occupancy_percentage(sector);

        match occupancy {
            x if x < 25.0 => base_price * 0.9,  // 10% discount
            x if x <= 50.0 => base_price,       // 0% change
            x if x <= 75.0 => base_price * 1.1, // 10% increase
            _ => base_price * 1.25,             // 25% increase
        }
    }

    /// Find available spot in sector
    #[allow(dead_code)]
    pub fn find_available_spot(&mut self, sector: &str) -> Option<&mut ParkingSpot> {
        self.spots
            .iter_mut()
            .find(|spot| spot.sector == sector && !spot.occupied)
    }

    /// Find spot by coordinates (for PARKED events)
    pub fn find_spot_by_coordinates(&mut self, lat: f64, lng: f64) -> Option<&mut ParkingSpot> {
        // Find the closest spot (within a reasonable distance)
        self.spots.iter_mut().find(|spot| {
            let distance = ((spot.lat - lat).powi(2) + (spot.lng - lng).powi(2)).sqrt();
            distance < 0.001 // Very small distance tolerance
        })
    }

    /// Get sector by spot id
    #[allow(dead_code)]
    pub fn get_sector_by_spot(&self, spot_id: u32) -> Option<String> {
        self.spots
            .iter()
            .find(|spot| spot.id == spot_id)
            .map(|spot| spot.sector.clone())
    }

    /// Free spot by id
    pub fn free_spot(&mut self, spot_id: u32) -> bool {
        if let Some(spot) = self.spots.iter_mut().find(|s| s.id == spot_id) {
            spot.free();
            true
        } else {
            false
        }
    }
}

impl ParkingSession {
    #[allow(dead_code)]
    pub fn new(license_plate: String, spot_id: u32, sector: String, entry_price: f64) -> Self {
        Self {
            license_plate,
            spot_id,
            sector,
            entry_time: Utc::now(),
            parked_time: None,
            exit_time: None,
            final_price: None,
            entry_price,
        }
    }

    /// Calculate final price based on parking duration
    /// First 30 minutes are free, then charge per hour (rounded up)
    pub fn calculate_final_price(&self) -> f64 {
        let Some(exit_time) = self.exit_time else {
            return 0.0;
        };

        let duration = exit_time.signed_duration_since(self.entry_time);
        let minutes = duration.num_minutes();

        if minutes <= 30 {
            return 0.0; // First 30 minutes are free
        }

        // Calculate hours (rounded up)
        let hours = ((minutes - 30) as f64 / 60.0).ceil() as u32;
        hours as f64 * self.entry_price
    }

    #[allow(dead_code)]
    pub fn park(&mut self, parked_time: DateTime<Utc>) {
        self.parked_time = Some(parked_time);
    }

    pub fn exit(&mut self, exit_time: DateTime<Utc>) -> f64 {
        self.exit_time = Some(exit_time);
        let price = self.calculate_final_price();
        self.final_price = Some(price);
        price
    }
}
