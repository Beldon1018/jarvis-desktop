//! 天气服务协议。位置确认和缓存策略仍由领域层负责。

use crate::PlatformError;

#[derive(Clone, Debug, PartialEq)]
pub struct WeatherLocation {
    pub id: String,
    pub name: String,
    pub latitude: f64,
    pub longitude: f64,
    pub timezone: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WeatherSnapshot {
    pub location: WeatherLocation,
    pub temperature_c: f64,
    pub condition: String,
    pub updated_at_ms: u64,
}

pub trait WeatherProvider: Send + Sync {
    fn current(&self, location: &WeatherLocation) -> Result<WeatherSnapshot, PlatformError>;
}
