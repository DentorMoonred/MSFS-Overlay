use serde::Serialize;

/// Flight Data from SimConnect
#[derive(Debug, Clone, Serialize, Default)]
pub struct FlightData {
    pub airspeed_kts: Option<f64>,
    pub groundspeed_kts: Option<f64>,
    pub heading_deg: Option<f64>,
    pub altitude_ft: Option<f64>,
    pub vertical_speed_fpm: Option<f64>,
    pub on_ground: Option<bool>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub atc_id: Option<String>,
    pub atc_model: Option<String>,
    pub title: Option<String>,
    pub gps_distance_remaining_nm: Option<f64>,
    pub gps_ete_seconds: Option<f64>,
    pub gps_next_id: Option<String>,
}

/// Flight Plan Information // EFB or SimBrief
#[derive(Debug, Clone, Serialize, Default)]
pub struct FlightPlanInfo {
    pub origin_icao: Option<String>,
    pub destination_icao: Option<String>,
    pub callsign: Option<String>,
    pub flight_number: Option<String>,
    pub registration: Option<String>,
    pub aircraft_icao: Option<String>,
    pub cruise_altitude_ft: Option<u32>,
    pub route: Option<String>,
    pub distance_nm: Option<f64>,
    pub est_time_enroute_sec: Option<f64>,
    // Airplane Coordinates
    pub origin_lat: Option<f64>,
    pub origin_lon: Option<f64>,
    pub destination_lat: Option<f64>,
    pub destination_lon: Option<f64>,
}

/// Chat Message from YouTube Live Chat
#[derive(Debug, Clone, Serialize, Default)]
pub struct ChatMessage {
    pub author: String,
    pub text: String,
    pub is_superchat: bool,
    pub amount: Option<String>, // текст суммы, если это суперчат
    pub is_member: bool,
}

/// Message plan for overlay from WebSocket
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", content = "payload")]
pub enum OverlayMessage {
    FlightData(FlightData),
    FlightPlan(FlightPlanInfo),
    Chat(ChatMessage),
    Status(StatusMessage),
}
/// Satus message for overlay from WebSocket
#[derive(Debug, Clone, Serialize)]
pub struct StatusMessage {
    pub source: String,
    pub ok: bool,
    pub message: String,
}