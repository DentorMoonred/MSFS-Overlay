use overlay_core::FlightPlanInfo;
use once_cell::sync::Lazy;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::time::Duration;

static HTTP_CLIENT: Lazy<Client> = Lazy::new(|| {
    Client::builder()
        .user_agent("MSFS-Overlay/1.0")
        .timeout(Duration::from_secs(15))
        .connect_timeout(Duration::from_secs(5))
        .pool_idle_timeout(Duration::from_secs(30))
        .build()
        .expect("failed to build HTTP client")
});

#[derive(Debug, Deserialize)]
struct SimBriefNavlog {
    #[serde(default)]
    fix: Vec<SimBriefWaypoint>,
}

#[derive(Debug, Deserialize)]
struct SimBriefWaypoint {
    ident: Option<String>,
    #[serde(default, deserialize_with = "deserialize_optional_f64_from_string")]
    pos_lat: Option<f64>,
    #[serde(default, deserialize_with = "deserialize_optional_f64_from_string")]
    pos_long: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct SimBriefResponse {
    origin: SimBriefAirport,
    destination: SimBriefAirport,
    aircraft: SimBriefAircraft,
    general: SimBriefGeneral,
    atc: Option<SimBriefAtc>,
    navlog: Option<SimBriefNavlog>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SimBriefAtis {
    #[serde(default, deserialize_with = "deserialize_optional_string_lenient")]
    pub letter: Option<String>,
    #[serde(default, deserialize_with = "deserialize_optional_string_lenient")]
    pub message: Option<String>,
    #[serde(default, rename = "type", deserialize_with = "deserialize_optional_string_lenient")]
    pub type_: Option<String>,
}

#[derive(Debug, Deserialize)]
struct SimBriefAirport {
    #[serde(default, deserialize_with = "deserialize_optional_string_lenient")]
    icao_code: Option<String>,
    #[serde(default, deserialize_with = "deserialize_optional_f64_from_string")]
    pos_lat: Option<f64>,
    #[serde(default, deserialize_with = "deserialize_optional_f64_from_string")]
    pos_long: Option<f64>,
    #[serde(default, deserialize_with = "deserialize_optional_string_lenient")]
    metar: Option<String>,
    #[serde(default, deserialize_with = "deserialize_optional_string_lenient")]
    taf: Option<String>,
    #[serde(default, deserialize_with = "deserialize_optional_string_lenient")]
    metar_category: Option<String>,
    atis: Option<SimBriefAtis>,
}

#[derive(Debug, Deserialize)]
struct SimBriefAircraft {
    #[serde(default, deserialize_with = "deserialize_optional_string_lenient")]
    reg: Option<String>,
    #[serde(default, deserialize_with = "deserialize_optional_string_lenient")]
    icao_code: Option<String>,
}

#[derive(Debug, Deserialize)]
struct SimBriefGeneral {
    #[serde(default, deserialize_with = "deserialize_optional_f64_from_string")]
    initial_altitude: Option<f64>,
    #[serde(default, deserialize_with = "deserialize_optional_string_lenient")]
    route: Option<String>,
    #[serde(default, deserialize_with = "deserialize_optional_string_lenient")]
    route_distance: Option<String>,
    #[serde(default, deserialize_with = "deserialize_optional_string_lenient")]
    est_time_enroute: Option<String>,
    #[serde(default, deserialize_with = "deserialize_optional_string_lenient")]
    flight_number: Option<String>,
}

#[derive(Debug, Deserialize)]
struct SimBriefAtc {
    #[serde(default, deserialize_with = "deserialize_optional_string_lenient")]
    callsign: Option<String>,
}

/// Accepts a string, a number, a bool, or an empty object `{}` (SimBrief uses
/// `{}` for missing string fields). Returns `None` for anything that isn't a
/// scalar.
fn deserialize_optional_string_lenient<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let opt = Option::<serde_json::Value>::deserialize(deserializer)?;
    match opt {
        Some(serde_json::Value::String(s)) => Ok(Some(s)),
        Some(serde_json::Value::Number(n)) => Ok(Some(n.to_string())),
        Some(serde_json::Value::Bool(b)) => Ok(Some(b.to_string())),
        _ => Ok(None), // map, array, null → None
    }
}

fn deserialize_optional_f64_from_string<'de, D>(deserializer: D) -> Result<Option<f64>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let opt = Option::<serde_json::Value>::deserialize(deserializer)?;
    match opt {
        Some(serde_json::Value::Number(n)) => Ok(n.as_f64()),
        Some(serde_json::Value::String(s)) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                return Ok(None);
            }
            trimmed
                .parse::<f64>()
                .map(Some)
                .map_err(serde::de::Error::custom)
        }
        _ => Ok(None),
    }
}

/// Formats the ATIS into a single string like "[M] KAZAN INTL ARPT, INFO MIKE...".
fn format_atis(atis: Option<&SimBriefAtis>) -> Option<String> {
    let a = atis?;
    let letter = a
        .letter
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let msg = a
        .message
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    match (letter, msg) {
        (Some(l), Some(m)) => Some(format!("[{l}] {m}")),
        (None, Some(m)) => Some(m.to_string()),
        (Some(l), None) => Some(format!("[{l}]")),
        (None, None) => None,
    }
}

/// Fetches the last flight plan for the given SimBrief Pilot ID.
pub async fn fetch_plan(pilot_id: &str) -> Result<FlightPlanInfo, String> {
    let url = format!(
        "https://www.simbrief.com/api/xml.fetcher.php?userid={}&json=1",
        pilot_id
    );

    let resp = HTTP_CLIENT
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Request failed: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("SimBrief returned HTTP {}", resp.status()));
    }

    let raw: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("JSON parse error: {e}"))?;

    if let Some(status) = raw.get("status").and_then(|v| v.as_str()) {
        if status.eq_ignore_ascii_case("error") {
            let msg = raw
                .get("message")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown error");
            return Err(format!("SimBrief error: {msg}"));
        }
    }

    let parsed: SimBriefResponse =
        serde_json::from_value(raw).map_err(|e| format!("Unexpected SimBrief response: {e}"))?;

    let est_time_enroute_sec = parsed
        .general
        .est_time_enroute
        .as_deref()
        .and_then(|s| {
            let mut parts = s.split(':');
            let h: f64 = parts.next()?.parse().ok()?;
            let m: f64 = parts.next()?.parse().ok()?;
            Some(h * 3600.0 + m * 60.0)
        });

    Ok(FlightPlanInfo {
        origin_icao: parsed.origin.icao_code,
        destination_icao: parsed.destination.icao_code,
        callsign: parsed.atc.as_ref().and_then(|a| a.callsign.clone()),
        flight_number: parsed.general.flight_number,
        registration: parsed.aircraft.reg,
        aircraft_icao: parsed.aircraft.icao_code,
        cruise_altitude_ft: parsed.general.initial_altitude.map(|f| f as u32),
        route: parsed.general.route,
        distance_nm: parsed.general.route_distance.and_then(|s| s.parse().ok()),
        est_time_enroute_sec,
        origin_lat: parsed.origin.pos_lat,
        origin_lon: parsed.origin.pos_long,
        destination_lat: parsed.destination.pos_lat,
        destination_lon: parsed.destination.pos_long,
        origin_metar: parsed.origin.metar,
        origin_taf: parsed.origin.taf,
        origin_metar_category: parsed.origin.metar_category,
        origin_atis: format_atis(parsed.origin.atis.as_ref()),
        destination_metar: parsed.destination.metar,
        destination_taf: parsed.destination.taf,
        destination_metar_category: parsed.destination.metar_category,
        destination_atis: format_atis(parsed.destination.atis.as_ref()),
        waypoints: parsed.navlog
            .map(|n| n.fix)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|w| {
                let ident = w.ident.unwrap_or_default();
                let lat = w.pos_lat?;
                let lon = w.pos_long?;
                if ident.is_empty() { return None; }
                Some(overlay_core::Waypoint {
                    ident,
                    lat,
                    lon,
                    kind: None,
                })
            })
            .collect(),
        })
}