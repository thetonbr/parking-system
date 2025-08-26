use crate::domain::value_objects::{SessionId, LicensePlate, SpotId, SectorName, Money};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParkingSession {
    pub id: SessionId,
    pub license_plate: LicensePlate,
    pub spot_id: Option<SpotId>,
    pub sector: SectorName,
    pub entry_time: DateTime<Utc>,
    pub parked_time: Option<DateTime<Utc>>,
    pub exit_time: Option<DateTime<Utc>>,
    pub base_price: Money,
    pub final_price: Option<Money>,
    pub status: SessionStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SessionStatus {
    Entered,
    Parked,
    Exited,
    Cancelled,
}

impl ParkingSession {
    pub fn new(
        license_plate: LicensePlate,
        sector: SectorName,
        entry_time: DateTime<Utc>,
        base_price: Money,
    ) -> Self {
        Self {
            id: SessionId::new(),
            license_plate,
            spot_id: None,
            sector,
            entry_time,
            parked_time: None,
            exit_time: None,
            base_price,
            final_price: None,
            status: SessionStatus::Entered,
        }
    }

    pub fn park(&mut self, spot_id: SpotId, parked_time: DateTime<Utc>) -> Result<(), String> {
        if self.status != SessionStatus::Entered {
            return Err("Vehicle must be in Entered status to park".to_string());
        }

        self.spot_id = Some(spot_id);
        self.parked_time = Some(parked_time);
        self.status = SessionStatus::Parked;
        Ok(())
    }

    pub fn exit(&mut self, exit_time: DateTime<Utc>, final_price: Money) -> Result<(), String> {
        if !matches!(self.status, SessionStatus::Entered | SessionStatus::Parked) {
            return Err("Vehicle must be in Entered or Parked status to exit".to_string());
        }

        self.exit_time = Some(exit_time);
        self.final_price = Some(final_price);
        self.status = SessionStatus::Exited;
        Ok(())
    }

    pub fn duration_minutes(&self) -> Option<i64> {
        let exit_time = self.exit_time?;
        Some((exit_time - self.entry_time).num_minutes())
    }

    pub fn is_active(&self) -> bool {
        matches!(self.status, SessionStatus::Entered | SessionStatus::Parked)
    }

    pub fn can_exit(&self) -> bool {
        matches!(self.status, SessionStatus::Entered | SessionStatus::Parked)
    }

    pub fn can_park(&self) -> bool {
        matches!(self.status, SessionStatus::Entered)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::value_objects::{LicensePlate, SectorName, Money, SpotId};
    use chrono::{Duration, Utc};

    #[test]
    fn test_new_parking_session() {
        let license_plate = LicensePlate::new("ABC1234").unwrap();
        let sector = SectorName::new("A").unwrap();
        let entry_time = Utc::now();
        let base_price = Money::from_f64(10.0).unwrap();

        let session = ParkingSession::new(license_plate.clone(), sector.clone(), entry_time, base_price);

        assert_eq!(session.license_plate, license_plate);
        assert_eq!(session.sector, sector);
        assert_eq!(session.entry_time, entry_time);
        assert_eq!(session.base_price, base_price);
        assert_eq!(session.status, SessionStatus::Entered);
        assert!(session.spot_id.is_none());
        assert!(session.parked_time.is_none());
        assert!(session.exit_time.is_none());
        assert!(session.final_price.is_none());
    }

    #[test]
    fn test_park_success() {
        let mut session = create_test_session();
        let spot_id = SpotId::new();
        let parked_time = Utc::now();

        let result = session.park(spot_id, parked_time);

        assert!(result.is_ok());
        assert_eq!(session.spot_id, Some(spot_id));
        assert_eq!(session.parked_time, Some(parked_time));
        assert_eq!(session.status, SessionStatus::Parked);
    }

    #[test]
    fn test_park_invalid_status() {
        let mut session = create_test_session();
        session.status = SessionStatus::Exited;

        let result = session.park(SpotId::new(), Utc::now());
        assert!(result.is_err());
    }

    #[test]
    fn test_exit_success() {
        let mut session = create_test_session();
        let exit_time = Utc::now();
        let final_price = Money::from_f64(15.0).unwrap();

        let result = session.exit(exit_time, final_price);

        assert!(result.is_ok());
        assert_eq!(session.exit_time, Some(exit_time));
        assert_eq!(session.final_price, Some(final_price));
        assert_eq!(session.status, SessionStatus::Exited);
    }

    #[test]
    fn test_exit_from_parked_status() {
        let mut session = create_test_session();
        session.park(SpotId::new(), Utc::now()).unwrap();

        let exit_time = Utc::now();
        let final_price = Money::from_f64(15.0).unwrap();
        let result = session.exit(exit_time, final_price);

        assert!(result.is_ok());
        assert_eq!(session.status, SessionStatus::Exited);
    }

    #[test]
    fn test_exit_invalid_status() {
        let mut session = create_test_session();
        session.status = SessionStatus::Exited;

        let result = session.exit(Utc::now(), Money::from_f64(15.0).unwrap());
        assert!(result.is_err());
    }

    #[test]
    fn test_duration_calculation() {
        let entry_time = Utc::now();
        let exit_time = entry_time + Duration::minutes(90);
        
        let mut session = ParkingSession::new(
            LicensePlate::new("ABC1234").unwrap(),
            SectorName::new("A").unwrap(),
            entry_time,
            Money::from_f64(10.0).unwrap(),
        );
        session.exit_time = Some(exit_time);

        assert_eq!(session.duration_minutes(), Some(90));
    }

    #[test]
    fn test_is_active() {
        let session = create_test_session();
        assert!(session.is_active());

        let mut parked_session = create_test_session();
        parked_session.status = SessionStatus::Parked;
        assert!(parked_session.is_active());

        let mut exited_session = create_test_session();
        exited_session.status = SessionStatus::Exited;
        assert!(!exited_session.is_active());
    }

    fn create_test_session() -> ParkingSession {
        ParkingSession::new(
            LicensePlate::new("ABC1234").unwrap(),
            SectorName::new("A").unwrap(),
            Utc::now(),
            Money::from_f64(10.0).unwrap(),
        )
    }
}