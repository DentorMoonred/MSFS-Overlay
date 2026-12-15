use overlay_core::{FlightData, OverlayMessage};
use simconnect_sdk::{Notification, SimConnect, SimConnectObject};
use tokio::sync::broadcast;

/// Meters per nautical mile — used to convert GPS SimVars to nm.
const M_PER_NM: f64 = 1852.0;

/// Structure populated directly by SimConnect.
#[derive(Debug, Clone, SimConnectObject)]
#[simconnect(period = "second")]
#[allow(dead_code)]
struct SimData {
    #[simconnect(name = "AIRSPEED INDICATED", unit = "knots")]
    airspeed: f64,
    #[simconnect(name = "GPS GROUND SPEED", unit = "knots")]
    groundspeed: f64,
    #[simconnect(name = "PLANE HEADING DEGREES MAGNETIC", unit = "degrees")]
    heading: f64,
    #[simconnect(name = "PLANE ALTITUDE", unit = "feet")]
    altitude: f64,
    #[simconnect(name = "VERTICAL SPEED", unit = "feet per minute")]
    vertical_speed: f64,
    #[simconnect(name = "SIM ON GROUND")]
    on_ground: bool,
    #[simconnect(name = "PLANE LATITUDE", unit = "degrees")]
    latitude: f64,
    #[simconnect(name = "PLANE LONGITUDE", unit = "degrees")]
    longitude: f64,
    #[simconnect(name = "ATC ID")]
    atc_id: String,
    #[simconnect(name = "ATC MODEL")]
    atc_model: String,
    #[simconnect(name = "TITLE")]
    title: String,

    // Waypoint-based GPS data. These SimVars are exposed in meters by the
    // SimConnect SDK, so we convert to nautical miles in From<SimData>.
    #[simconnect(name = "GPS FLIGHTPLAN TOTAL DISTANCE", unit = "meters")]
    gps_flightplan_total_m: f64,
    #[simconnect(name = "GPS TARGET DISTANCE", unit = "meters")]
    gps_target_distance_m: f64,
    #[simconnect(name = "GPS WP DISTANCE", unit = "meters")]
    gps_wp_distance_m: f64,
    #[simconnect(name = "GPS WP NEXT ID")]
    gps_wp_next_id: String,
    // #[simconnect(name = "GPS WP INDEX")]
    // gps_wp_index: i32,
}

impl From<SimData> for FlightData {
    fn from(d: SimData) -> Self {
        FlightData {
            airspeed_kts: Some(d.airspeed),
            groundspeed_kts: Some(d.groundspeed),
            heading_deg: Some(d.heading),
            altitude_ft: Some(d.altitude),
            vertical_speed_fpm: Some(d.vertical_speed),
            on_ground: Some(d.on_ground),
            latitude: Some(d.latitude),
            longitude: Some(d.longitude),
            atc_id: Some(d.atc_id),
            atc_model: Some(d.atc_model),
            title: Some(d.title),

            // GPS waypoint-based data, converted to nautical miles.
            gps_distance_remaining_nm: Some(d.gps_target_distance_m / M_PER_NM),
            gps_flightplan_total_nm: Some(d.gps_flightplan_total_m / M_PER_NM),
            gps_wp_distance_nm: Some(d.gps_wp_distance_m / M_PER_NM),
            gps_next_id: Some(d.gps_wp_next_id),
            // gps_wp_index: Some(d.gps_wp_index.max(0) as u32),
            gps_ete_seconds: None,
        }
    }
}

pub fn spawn_simconnect(tx: broadcast::Sender<OverlayMessage>) {
    std::thread::spawn(move || {
        loop {
            let mut client = match SimConnect::new("MSFS Overlay Bridge") {
                Ok(c) => {
                    println!("[SimConnect] Client created, waiting for connection...");
                    c
                }
                Err(e) => {
                    // E_FAIL almost always means the sim isn't running. That's fine.
                    eprintln!("[SimConnect] Sim unavailable ({e:?}), retrying in 5s...");
                    std::thread::sleep(std::time::Duration::from_secs(5));
                    continue;
                }
            };

            loop {
                match client.get_next_dispatch() {
                    Ok(Some(Notification::Open)) => {
                        println!("[SimConnect] Connection opened.");
                        if let Err(e) = client.register_object::<SimData>() {
                            eprintln!("[SimConnect] Registration error: {e:?}");
                            break;
                        }
                    }
                    Ok(Some(Notification::Object(data))) => {
                        if let Ok(sim) = SimData::try_from(&data) {
                            let flight: FlightData = sim.into();
                            let _ = tx.send(OverlayMessage::FlightData(flight));
                        }
                    }
                    Ok(Some(_)) => {}
                    Ok(None) => std::thread::sleep(std::time::Duration::from_millis(16)),
                    Err(e) => {
                        eprintln!("[SimConnect] Dispatch error: {e:?}, reconnecting...");
                        break;
                    }
                }
            }

            // Give the sim time to release stale handles before reconnecting.
            std::thread::sleep(std::time::Duration::from_secs(5));
        }
    });
}