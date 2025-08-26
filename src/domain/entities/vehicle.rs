use crate::domain::value_objects::{VehicleId, LicensePlate};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Vehicle {
    pub id: VehicleId,
    pub license_plate: LicensePlate,
    pub vehicle_type: VehicleType,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum VehicleType {
    Car,
    Motorcycle,
    Truck,
    Bus,
}

impl Vehicle {
    pub fn new(license_plate: LicensePlate, vehicle_type: VehicleType) -> Self {
        Self {
            id: VehicleId::new(),
            license_plate,
            vehicle_type,
        }
    }

    pub fn size_factor(&self) -> f64 {
        match self.vehicle_type {
            VehicleType::Motorcycle => 0.5,
            VehicleType::Car => 1.0,
            VehicleType::Truck => 2.0,
            VehicleType::Bus => 3.0,
        }
    }
}