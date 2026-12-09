use overlay_core::{FlightData, OverlayMessage};
use simconnect_sdk::{Notification, SimConnect, SimConnectObject};
use tokio::sync::broadcast;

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
            gps_distance_remaining_nm: None,
            gps_ete_seconds: None,
            gps_next_id: None,
        }
    }
}

pub fn spawn_simconnect(tx: broadcast::Sender<OverlayMessage>) {
    std::thread::spawn(move || {
        loop {
            let mut client = match SimConnect::new("MSFS Overlay Bridge") {
                Ok(c) => {
                    println!("[SimConnect] Клиент создан, ждём подключения...");
                    c
                }
                Err(e) => {
                    eprintln!("[SimConnect] Сим недоступен ({e:?}), повтор через 5 сек...");
                    std::thread::sleep(std::time::Duration::from_secs(5));
                    continue;
                }
            };

            loop {
                match client.get_next_dispatch() {
                    Ok(Some(Notification::Open)) => {
                        println!("[SimConnect] Соединение открыто.");
                        if let Err(e) = client.register_object::<SimData>() {
                            eprintln!("[SimConnect] Ошибка регистрации: {e:?}");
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
                        eprintln!("[SimConnect] Dispatch error: {e:?}, переподключение...");
                        break;
                    }
                }
            }

            std::thread::sleep(std::time::Duration::from_secs(5));
        }
    });
}