use serde::Serialize;

/// Единый формат сообщения, который уходит в оверлей
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type")]
pub enum OverlayMessage {
    FlightData(FlightData),
    Status(StatusMessage),
}

/// Телеметрия полёта — то, что читаем из сима
#[derive(Debug, Clone, Serialize, Default)]
pub struct FlightData {
    pub airspeed_kts: Option<f32>,
    pub altitude_ft: Option<f32>,
    pub groundspeed_kts: Option<f32>,
    pub heading_deg: Option<f32>,
}

/// Служебные сообщения (подключение, ошибки)
#[derive(Debug, Clone, Serialize)]
pub struct StatusMessage {
    pub connected: bool,
    pub message: String,
}