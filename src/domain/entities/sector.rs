use crate::domain::value_objects::{SectorName, Money};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sector {
    pub name: SectorName,
    pub base_price: Money,
    pub max_capacity: u32,
}

impl Sector {
    pub fn new(name: SectorName, base_price: Money, max_capacity: u32) -> Self {
        Self {
            name,
            base_price,
            max_capacity,
        }
    }

    pub fn calculate_dynamic_price(&self, occupancy_rate: f64) -> Money {
        let discount_rate = match occupancy_rate {
            rate if rate < 0.25 => -10.0, // 10% desconto
            rate if rate < 0.50 => 0.0,   // Sem alteração
            rate if rate < 0.75 => 10.0,  // 10% aumento
            _ => 25.0,                     // 25% aumento
        };

        self.base_price.apply_percentage(discount_rate)
    }
}