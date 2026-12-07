//! SigmaOS sensor-manager — hardware sensor monitoring.
//!
//! Tracks hardware sensors (temperatures, fan speeds, voltages, power)
//! with thresholds, alerting, and history.

#![forbid(unsafe_code)]

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use thiserror::Error;

/// Errors that can occur in sensor operations.
#[derive(Debug, Error)]
pub enum SensorError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
    #[error("Sensor not found: {0}")]
    SensorNotFound(String),
    #[error("Invalid sensor: {0}")]
    InvalidSensor(String),
}

/// Type of hardware sensor.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum SensorType {
    /// Temperature in millidegrees Celsius.
    Temperature,
    /// Fan speed in RPM.
    Fan,
    /// Voltage in millivolts.
    Voltage,
    /// Power draw in microwatts.
    Power,
    /// Current in milliamps.
    Current,
    /// Humidity percentage.
    Humidity,
    /// Custom sensor type.
    Custom(String),
}

impl SensorType {
    /// Returns the sensor type name.
    pub fn as_str(&self) -> &str {
        match self {
            SensorType::Temperature => "temperature",
            SensorType::Fan => "fan",
            SensorType::Voltage => "voltage",
            SensorType::Power => "power",
            SensorType::Current => "current",
            SensorType::Humidity => "humidity",
            SensorType::Custom(s) => s.as_str(),
        }
    }
}

/// Alert severity for threshold violations.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, PartialOrd)]
pub enum AlertLevel {
    /// Informational.
    Info,
    /// Warning.
    Warning,
    /// Critical.
    Critical,
}

/// A hardware sensor.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Sensor {
    /// Unique sensor ID (e.g. `coretemp.0/temp1_input`).
    pub id: String,
    /// Human-readable label.
    pub label: String,
    /// Sensor type.
    pub sensor_type: SensorType,
    /// Current reading (unit depends on type).
    pub value: i64,
    /// Minimum threshold (alert if below).
    pub min_threshold: Option<i64>,
    /// Maximum threshold (alert if above).
    pub max_threshold: Option<i64>,
    /// Critical minimum threshold.
    pub critical_min: Option<i64>,
    /// Critical maximum threshold.
    pub critical_max: Option<i64>,
    /// Whether the sensor is enabled.
    pub enabled: bool,
    /// When the sensor was last updated.
    pub last_update: DateTime<Utc>,
    /// Number of threshold violations recorded.
    pub violation_count: u64,
}

impl Sensor {
    /// Creates a new sensor.
    pub fn new(id: String, label: String, sensor_type: SensorType) -> Result<Self, SensorError> {
        if id.is_empty() || label.is_empty() {
            return Err(SensorError::InvalidSensor("id and label required".into()));
        }
        Ok(Self {
            id,
            label,
            sensor_type,
            value: 0,
            min_threshold: None,
            max_threshold: None,
            critical_min: None,
            critical_max: None,
            enabled: true,
            last_update: Utc::now(),
            violation_count: 0,
        })
    }

    /// Updates the sensor reading and returns the alert level if any.
    pub fn update(&mut self, value: i64) -> Option<AlertLevel> {
        self.value = value;
        self.last_update = Utc::now();
        self.check_thresholds()
    }

    /// Checks current value against thresholds.
    pub fn check_thresholds(&self) -> Option<AlertLevel> {
        if !self.enabled {
            return None;
        }
        // Critical checks first
        if let Some(max) = self.critical_max {
            if self.value > max {
                return Some(AlertLevel::Critical);
            }
        }
        if let Some(min) = self.critical_min {
            if self.value < min {
                return Some(AlertLevel::Critical);
            }
        }
        // Warning checks
        if let Some(max) = self.max_threshold {
            if self.value > max {
                return Some(AlertLevel::Warning);
            }
        }
        if let Some(min) = self.min_threshold {
            if self.value < min {
                return Some(AlertLevel::Warning);
            }
        }
        None
    }

    /// Records a threshold violation.
    pub fn record_violation(&mut self) {
        self.violation_count += 1;
    }

    /// Returns the value in human-readable units.
    pub fn human_value(&self) -> String {
        match self.sensor_type {
            SensorType::Temperature => format!("{:.1}°C", self.value as f64 / 1000.0),
            SensorType::Fan => format!("{} RPM", self.value),
            SensorType::Voltage => format!("{:.2}V", self.value as f64 / 1000.0),
            SensorType::Power => format!("{:.2}W", self.value as f64 / 1_000_000.0),
            SensorType::Current => format!("{:.2}A", self.value as f64 / 1000.0),
            SensorType::Humidity => format!("{:.1}%", self.value as f64 / 10.0),
            SensorType::Custom(_) => self.value.to_string(),
        }
    }
}

/// A recorded sensor reading.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SensorReading {
    /// Sensor ID.
    pub sensor_id: String,
    /// Reading value.
    pub value: i64,
    /// When the reading was taken.
    pub at: DateTime<Utc>,
}

/// Sensor manager state.
pub struct SensorManager {
    /// Sensors keyed by ID.
    pub sensors: HashMap<String, Sensor>,
    /// Recent readings history per sensor (bounded).
    pub history: HashMap<String, Vec<SensorReading>>,
    /// Whether the manager is enabled.
    pub enabled: bool,
    /// State file path.
    pub state_path: PathBuf,
}

const MAX_HISTORY_PER_SENSOR: usize = 100;

impl SensorManager {
    /// Creates a new manager, loading state if present.
    pub fn new(state_path: PathBuf) -> Result<Self, SensorError> {
        let mut sensors = HashMap::new();
        let mut history = HashMap::new();
        let mut enabled = true;

        if state_path.exists() {
            #[derive(Deserialize)]
            struct Persist {
                sensors: Vec<Sensor>,
                history: HashMap<String, Vec<SensorReading>>,
                enabled: bool,
            }
            let content = fs::read_to_string(&state_path)?;
            if let Ok(p) = serde_json::from_str::<Persist>(&content) {
                for s in p.sensors {
                    sensors.insert(s.id.clone(), s);
                }
                history = p.history;
                enabled = p.enabled;
            }
        }

        Ok(Self {
            sensors,
            history,
            enabled,
            state_path,
        })
    }

    /// Persists state to disk.
    pub fn save(&self) -> Result<(), SensorError> {
        #[derive(Serialize)]
        struct Persist<'a> {
            sensors: Vec<&'a Sensor>,
            history: &'a HashMap<String, Vec<SensorReading>>,
            enabled: bool,
        }
        if let Some(parent) = self.state_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let p = Persist {
            sensors: self.sensors.values().collect(),
            history: &self.history,
            enabled: self.enabled,
        };
        fs::write(&self.state_path, serde_json::to_string_pretty(&p)?)?;
        Ok(())
    }

    /// Adds a sensor.
    pub fn add_sensor(&mut self, sensor: Sensor) -> Result<(), SensorError> {
        self.sensors.insert(sensor.id.clone(), sensor);
        Ok(())
    }

    /// Removes a sensor.
    pub fn remove_sensor(&mut self, id: &str) -> bool {
        self.sensors.remove(id).is_some()
    }

    /// Gets a sensor.
    pub fn get_sensor(&self, id: &str) -> Option<&Sensor> {
        self.sensors.get(id)
    }

    /// Lists all sensors.
    pub fn list_sensors(&self) -> Vec<&Sensor> {
        self.sensors.values().collect()
    }

    /// Lists sensors by type.
    pub fn sensors_by_type(&self, sensor_type: &SensorType) -> Vec<&Sensor> {
        self.sensors
            .values()
            .filter(|s| &s.sensor_type == sensor_type)
            .collect()
    }

    /// Updates a sensor reading, records history, returns alert level.
    pub fn update_sensor(
        &mut self,
        id: &str,
        value: i64,
    ) -> Result<Option<AlertLevel>, SensorError> {
        let sensor = self
            .sensors
            .get_mut(id)
            .ok_or_else(|| SensorError::SensorNotFound(id.to_string()))?;

        let alert = sensor.update(value);
        if alert.is_some() {
            sensor.record_violation();
        }

        // Record history
        let readings = self.history.entry(id.to_string()).or_default();
        readings.push(SensorReading {
            sensor_id: id.to_string(),
            value,
            at: Utc::now(),
        });
        if readings.len() > MAX_HISTORY_PER_SENSOR {
            let drop = readings.len() - MAX_HISTORY_PER_SENSOR;
            readings.drain(0..drop);
        }

        Ok(alert)
    }

    /// Gets recent readings for a sensor.
    pub fn get_history(&self, id: &str) -> Vec<&SensorReading> {
        self.history
            .get(id)
            .map(|v| v.iter().collect())
            .unwrap_or_default()
    }

    /// Finds sensors currently in alert state.
    pub fn alerting_sensors(&self) -> Vec<(&Sensor, AlertLevel)> {
        self.sensors
            .values()
            .filter_map(|s| s.check_thresholds().map(|level| (s, level)))
            .collect()
    }

    /// Returns average value for a sensor type.
    pub fn average_by_type(&self, sensor_type: &SensorType) -> Option<f64> {
        let values: Vec<i64> = self
            .sensors
            .values()
            .filter(|s| &s.sensor_type == sensor_type && s.enabled)
            .map(|s| s.value)
            .collect();
        if values.is_empty() {
            return None;
        }
        Some(values.iter().sum::<i64>() as f64 / values.len() as f64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn sensor(id: &str) -> Sensor {
        Sensor::new(
            id.to_string(),
            format!("Sensor {}", id),
            SensorType::Temperature,
        )
        .unwrap()
    }

    #[test]
    fn test_sensor_creation() {
        let s = sensor("temp1");
        assert_eq!(s.id, "temp1");
        assert_eq!(s.sensor_type, SensorType::Temperature);
        assert!(s.enabled);
    }

    #[test]
    fn test_sensor_validation() {
        assert!(Sensor::new("".to_string(), "l".to_string(), SensorType::Temperature).is_err());
        assert!(Sensor::new("id".to_string(), "".to_string(), SensorType::Temperature).is_err());
    }

    #[test]
    fn test_threshold_warning() {
        let mut s = sensor("temp1");
        s.max_threshold = Some(80000); // 80°C
        s.update(85000);
        assert_eq!(s.check_thresholds(), Some(AlertLevel::Warning));
    }

    #[test]
    fn test_threshold_critical() {
        let mut s = sensor("temp1");
        s.critical_max = Some(100000); // 100°C
        s.max_threshold = Some(80000);
        s.update(105000);
        assert_eq!(s.check_thresholds(), Some(AlertLevel::Critical));
    }

    #[test]
    fn test_min_threshold() {
        let mut s = sensor("fan1");
        s.sensor_type = SensorType::Fan;
        s.min_threshold = Some(500);
        s.update(300);
        assert_eq!(s.check_thresholds(), Some(AlertLevel::Warning));
    }

    #[test]
    fn test_disabled_sensor_no_alert() {
        let mut s = sensor("temp1");
        s.enabled = false;
        s.max_threshold = Some(100);
        s.update(200);
        assert_eq!(s.check_thresholds(), None);
    }

    #[test]
    fn test_human_value() {
        let mut s = sensor("temp1");
        s.update(45000);
        assert_eq!(s.human_value(), "45.0°C");

        s.sensor_type = SensorType::Fan;
        s.update(2500);
        assert_eq!(s.human_value(), "2500 RPM");
    }

    #[test]
    fn test_manager_add_update() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().join("sensors.json");
        let mut mgr = SensorManager::new(path).unwrap();
        mgr.add_sensor(sensor("temp1")).unwrap();
        mgr.add_sensor(sensor("temp2")).unwrap();

        let alert = mgr.update_sensor("temp1", 50000).unwrap();
        assert_eq!(alert, None);
        assert_eq!(mgr.get_sensor("temp1").unwrap().value, 50000);
    }

    #[test]
    fn test_history_recording() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().join("sensors.json");
        let mut mgr = SensorManager::new(path).unwrap();
        mgr.add_sensor(sensor("temp1")).unwrap();

        for i in 0..5 {
            mgr.update_sensor("temp1", i * 1000).unwrap();
        }
        assert_eq!(mgr.get_history("temp1").len(), 5);
    }

    #[test]
    fn test_alerting_sensors() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().join("sensors.json");
        let mut mgr = SensorManager::new(path).unwrap();
        let mut s = sensor("hot");
        s.max_threshold = Some(50000);
        mgr.add_sensor(s).unwrap();
        mgr.update_sensor("hot", 60000).unwrap();

        let alerting = mgr.alerting_sensors();
        assert_eq!(alerting.len(), 1);
        assert_eq!(alerting[0].1, AlertLevel::Warning);
    }

    #[test]
    fn test_average_by_type() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().join("sensors.json");
        let mut mgr = SensorManager::new(path).unwrap();
        let mut s1 = sensor("t1");
        s1.update(40000);
        let mut s2 = sensor("t2");
        s2.update(60000);
        mgr.add_sensor(s1).unwrap();
        mgr.add_sensor(s2).unwrap();

        assert_eq!(mgr.average_by_type(&SensorType::Temperature), Some(50000.0));
    }

    #[test]
    fn test_violation_count() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().join("sensors.json");
        let mut mgr = SensorManager::new(path).unwrap();
        let mut s = sensor("temp1");
        s.max_threshold = Some(50000);
        mgr.add_sensor(s).unwrap();

        mgr.update_sensor("temp1", 60000).unwrap(); // violation
        mgr.update_sensor("temp1", 70000).unwrap(); // violation
        assert_eq!(mgr.get_sensor("temp1").unwrap().violation_count, 2);
    }

    #[test]
    fn test_persistence() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().join("sensors.json");
        let mut mgr = SensorManager::new(path.clone()).unwrap();
        mgr.add_sensor(sensor("temp1")).unwrap();
        mgr.update_sensor("temp1", 42000).unwrap();
        mgr.save().unwrap();

        let loaded = SensorManager::new(path).unwrap();
        assert_eq!(loaded.sensors.len(), 1);
        assert_eq!(loaded.get_sensor("temp1").unwrap().value, 42000);
        assert_eq!(loaded.history.get("temp1").unwrap().len(), 1);
    }
}
