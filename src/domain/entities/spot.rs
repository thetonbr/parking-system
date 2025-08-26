use crate::domain::value_objects::{SpotId, SectorName, LicensePlate, Coordinates, SessionId};
use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Spot {
    pub id: SpotId,
    pub sector: SectorName,
    pub coordinates: Option<Coordinates>,
    pub status: SpotStatus,
    pub occupied_by: Option<LicensePlate>,
    pub occupied_since: Option<DateTime<Utc>>,
    pub current_session_id: Option<SessionId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SpotStatus {
    Available,
    Occupied,
    Reserved,
    Maintenance,
}

impl Spot {
    pub fn new(id: SpotId, sector: SectorName, coordinates: Option<Coordinates>) -> Self {
        Self {
            id,
            sector,
            coordinates,
            status: SpotStatus::Available,
            occupied_by: None,
            occupied_since: None,
            current_session_id: None,
        }
    }

    pub fn occupy(&mut self, license_plate: LicensePlate) -> Result<(), String> {
        if self.is_occupied() {
            return Err("Spot is already occupied".to_string());
        }
        if self.status == SpotStatus::Maintenance {
            return Err("Spot is under maintenance".to_string());
        }

        self.status = SpotStatus::Occupied;
        self.occupied_by = Some(license_plate);
        Ok(())
    }

    pub fn release(&mut self) -> Result<Option<LicensePlate>, String> {
        if !self.is_occupied() {
            return Err("Spot is not occupied".to_string());
        }

        self.status = SpotStatus::Available;
        let previous_occupant = self.occupied_by.take();
        Ok(previous_occupant)
    }

    pub fn is_occupied(&self) -> bool {
        matches!(self.status, SpotStatus::Occupied)
    }

    pub fn is_available(&self) -> bool {
        matches!(self.status, SpotStatus::Available)
    }
}