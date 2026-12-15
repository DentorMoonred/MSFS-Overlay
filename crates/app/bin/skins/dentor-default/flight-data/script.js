const $ = (id) => document.getElementById(id);
const fmt = (v, d = 0) => (v == null) ? '---' : Number(v).toFixed(d);

// --- Compass rotation ---
let _prevHdg = null;
let _unwrappedHdg = 0;

function updateCompass(hdg) {
    if (hdg == null) return;
    const el = $('compass-arrow');
    if (!el) return;

    if (_prevHdg === null) {
        _unwrappedHdg = hdg;
        _prevHdg = hdg;
        el.style.transition = 'none';
        el.style.transform = `rotate(${_unwrappedHdg}deg)`;
        requestAnimationFrame(() => {
            el.style.transition = '';
        });
        return;
    }

    let delta = hdg - _prevHdg;
    if (delta > 180) delta -= 360;
    if (delta < -180) delta += 360;
    _unwrappedHdg += delta;
    _prevHdg = hdg;

    el.style.transform = `rotate(${_unwrappedHdg}deg)`;
}

// --- Last state from sim and SimBrief ---
let lastData = {}; // FlightData
let lastPlan = {}; // FlightPlanInfo

// --- Priority point of render ---
function renderAll() {
    const d = lastData;
    const p = lastPlan;

    $('ias').textContent = fmt(d.airspeed_kts);
    $('gs').textContent = fmt(d.groundspeed_kts);
    $('alt').textContent = fmt(d.altitude_ft);
    $('hdg').textContent = fmt(d.heading_deg);
    updateCompass(d.heading_deg);
    $('vs').textContent = fmt(d.vertical_speed_fpm);

    const prog = getRouteProgress(d, p);
    $('dist').textContent = prog ? fmt(prog.remain, 0) : '---';
    $('ete').textContent = formatETE(getETE(d, p));

    const callsign = p.callsign || d.atc_id;
    if (callsign) $('callsign').textContent = callsign;

    const aircraft = p.aircraft_icao || d.atc_model;
    if (aircraft) $('aircraft').textContent = aircraft;

    if (p.registration) $('reg').textContent = p.registration;

    if (p.origin_icao) $('origin').textContent = p.origin_icao;
    if (p.destination_icao) $('destination').textContent = p.destination_icao;

    updatePhase(d, p);
    updateProgress(d, p);
}

// --- Phase state machine ---
let currentPhase = null;
let pendingPhase = null;
let pendingSince = 0;
const PHASE_HOLD_MS = 2000;

const PHASE_LABEL = {
    BOARDING: 'BRD',
    TAXI_OUT: 'TXI',
    TAKEOFF: 'TO',
    CLIMB: 'CLB',
    CRUISE: 'CRZ',
    DESCENT: 'DSC',
    APPROACH: 'APP',
    DEBOARDING: 'DEB',
    TAXI_IN: 'TXI',
    TAXI: 'TXI',
    GND: 'GND'
};

function computePhase(d, plan) {
    if (d.on_ground == null) return null;

    const gs = d.groundspeed_kts ?? 0;
    const alt = d.altitude_ft ?? 0;
    const vs = d.vertical_speed_fpm ?? 0;
    const dist = d.gps_distance_remaining_nm;
    const total = d.gps_flightplan_total_nm ?? plan?.distance_nm;

    const nearOrigin = dist != null && total && dist > total * 0.9;
    const nearDest = dist != null && dist < 5;
    const onApproach = dist != null && dist < 30 && alt < 5000;

    if (d.on_ground) {
        if (gs < 3) {
            if (nearOrigin) return 'BOARDING';
            if (nearDest) return 'DEBOARDING';
            return 'GND';
        }
        if (gs < 40) {
            if (nearOrigin) return 'TAXI_OUT';
            if (nearDest) return 'TAXI_IN';
            return 'TAXI';
        }
        return 'TAKEOFF';
    }

    if (vs > 500) return 'CLIMB';
    if (vs < -500) return onApproach ? 'APPROACH' : 'DESCENT';
    return onApproach ? 'APPROACH' : 'CRUISE';
}

function updatePhase(d, plan) {
    const newPhase = computePhase(d, plan);
    if (!newPhase) return;

    if (newPhase === currentPhase) {
        pendingPhase = null;
        return;
    }
    if (newPhase !== pendingPhase) {
        pendingPhase = newPhase;
        pendingSince = Date.now();
        return;
    }
    if (Date.now() - pendingSince >= PHASE_HOLD_MS) {
        const old = currentPhase;
        currentPhase = newPhase;
        pendingPhase = null;

        $('phase').textContent = PHASE_LABEL[newPhase] ?? newPhase;
        onPhaseChange(old, newPhase, plan);
    }
}

// --- Phase informer ---
const PHASE_MESSAGE = {
    TAKEOFF: (p) => ({
        icon: 'icon-takeoff',
        text: p.origin_icao ? `DEPARTED ${p.origin_icao}` : 'AIRBORNE'
    }),
    CLIMB: () => ({ icon: 'icon-climb', text: 'CLIMBING' }),
    CRUISE: () => ({ icon: 'icon-cruise', text: 'CRUISE' }),
    DESCENT: () => ({ icon: 'icon-descent', text: 'DESCENDING' }),
    APPROACH: (p) => ({
        icon: 'icon-approach',
        text: p.destination_icao ? `APPROACHING ${p.destination_icao}` : 'ON APPROACH'
    }),
    DEBOARDING: (p) => ({
        icon: 'icon-deboarding',
        text: p.destination_icao ? `ARRIVED AT ${p.destination_icao}` : 'ARRIVED'
    })
};

function onPhaseChange(oldPhase, newPhase, plan) {
    if (oldPhase === null) return;
    const msgFn = PHASE_MESSAGE[newPhase];
    if (!msgFn) return;

    const msgData = msgFn(plan ?? lastPlan);
    showMessage(msgData.icon, msgData.text);
}

let messageTimer;
function showMessage(iconId, text) {
    const el = $('message');
    if (!el) return;

    el.innerHTML = `
        <svg class="msg-icon"><use href="#${iconId}"></use></svg>
        <span>${text}</span>
    `;

    el.classList.add('show');
    clearTimeout(messageTimer);
    messageTimer = setTimeout(() => el.classList.remove('show'), 8000);
}

// --- Progress bar ---
// Waypoint-based GPS progress: total from GPS FLIGHTPLAN TOTAL DISTANCE
// (fallback: SimBrief route_distance), remain from GPS TARGET DISTANCE.
function getRouteProgress(d, p) {
    const total = d.gps_flightplan_total_nm ?? p.distance_nm;
    const remain = d.gps_distance_remaining_nm;
    if (!total || total <= 0 || remain == null) return null;
    return { total, remain };
}

function updateProgress(d, plan) {
    const fill = $('progress-fill');
    if (!fill) return;
    const prog = getRouteProgress(d, plan);
    if (!prog || prog.total <= 0) return;
    const pct = Math.max(0, Math.min(100, ((prog.total - prog.remain) / prog.total) * 100));
    fill.style.width = pct + '%';
}

// --- ETE state (module-level, shared across renderAll calls) ---
let takeoffTime = null;     // ms since epoch, set when we become airborne
let eteExpired = false;     // once true, stays true until landing
let lastPlanSig = null;     // signature of the current plan (reset on change)

function getETE(d, p) {
    // New plan — full reset (compare signatures, not references)
    const sig = `${p.callsign || ''}|${p.origin_icao || ''}|${p.destination_icao || ''}`;
    if (sig !== lastPlanSig) {
        lastPlanSig = sig;
        takeoffTime = null;
        eteExpired = false;
    }

    // Landed — reset for the next flight
    if (d.on_ground) {
        takeoffTime = null;
        eteExpired = false;
        return null;
    }

    // First time airborne — remember when the flight started
    if (takeoffTime === null) {
        takeoffTime = Date.now();
    }

    // Already expired — show DLY until we land
    if (eteExpired) return -1;

    // Check if we've exceeded the planned enroute time
    const planned = p.est_time_enroute_sec;
    if (planned > 0) {
        const elapsed = (Date.now() - takeoffTime) / 1000;
        if (elapsed > planned) {
            eteExpired = true;
            return -1;
        }
    }

    // Normal display: proportional remaining from SimBrief, or groundspeed
    const total = d.gps_flightplan_total_nm ?? p.distance_nm;
    const remain = d.gps_distance_remaining_nm;
    if (remain == null) return null;

    const gs = d.groundspeed_kts ?? 0;
    const vs = d.vertical_speed_fpm ?? 0;

    // During descent, actual groundspeed is more accurate than the planned average
    if (vs < -500 && gs > 100) {
        return (remain / gs) * 3600;
    }

    // Baseline: proportional from SimBrief
    if (planned > 0 && total > 0) {
        const ratio = Math.max(0, Math.min(1, remain / total));
        return planned * ratio;
    }

    // Fallback: groundspeed
    if (gs > 50) {
        return (remain / gs) * 3600;
    }

    return null;
}

function formatETE(seconds) {
    if (seconds === -1) return 'DLY';   // delayed: over planned time
    if (seconds == null || seconds < 0 || !isFinite(seconds)) return '--:--';
    const h = Math.floor(seconds / 3600);
    const m = Math.floor((seconds % 3600) / 60);
    return `${h.toString().padStart(2, '0')}:${m.toString().padStart(2, '0')}`;
}

// --- WebSocket ---
window.overlayWS.connect((msg) => {
    if (msg.type === 'FlightData') {
        lastData = msg.payload;
        renderAll();
    } else if (msg.type === 'FlightPlan') {
        lastPlan = msg.payload;
        renderAll();
    }
});