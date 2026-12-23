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

    // GPS waypoint-based
    pub gps_distance_remaining_nm: Option<f64>,
    pub gps_flightplan_total_nm: Option<f64>,
    pub gps_wp_distance_nm: Option<f64>,
    pub gps_next_id: Option<String>,
    pub gps_ete_seconds: Option<f64>,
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
    pub origin_metar: Option<String>,
    // TAF METAR ATIS
    pub origin_taf: Option<String>,
    pub origin_metar_category: Option<String>,
    pub origin_atis: Option<String>,
    pub destination_metar: Option<String>,
    pub destination_taf: Option<String>,
    pub destination_metar_category: Option<String>,
    pub destination_atis: Option<String>,
    pub waypoints: Vec<Waypoint>,
}

/// A segment of a chat message — plain text or an inline smile/emote image.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum TextSegment {
    Text {
        text: String,
    },
    Smile {
        url: String,
        name: String,
        #[serde(default)]
        animated: bool,
    },
}

/// Chat Message from a chat source (VK / Twitch / YouTube)
#[derive(Debug, Clone, Serialize, Default)]
pub struct ChatMessage {
    pub author: String,
    /// Plain-text fallback (smiles rendered as `:name:` placeholders).
    pub text: String,
    /// Structured content: text chunks and inline smile images.
    /// If empty, frontend falls back to plain `text`.
    pub segments: Vec<TextSegment>,
    pub is_superchat: bool,
    pub amount: Option<String>,
    pub is_member: bool,
    pub avatar_url: Option<String>,
    pub badges: Vec<BadgeInfo>,
    pub superchat_color: Option<String>,
    pub author_color: Option<String>,
    pub platform: Option<String>,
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

/// Status message for overlay from WebSocket
#[derive(Debug, Clone, Serialize)]
pub struct StatusMessage {
    pub source: String,
    pub ok: bool,
    pub message: String,
}

/// Badge information for chat messages
#[derive(Debug, Clone, Serialize, Default)]
pub struct BadgeInfo {
    pub label: String,            // "MODERATOR", "OWNER"
    pub icon_url: Option<String>, // icon URL if exists
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct Waypoint {
    pub ident: String,
    pub lat: f64,
    pub lon: f64,
    pub kind: Option<String>, // "wpt", "apt", "ltlg" (TOC/TOD)
}