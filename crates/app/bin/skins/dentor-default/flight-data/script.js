const $ = (id) => document.getElementById(id);
const fmt = (v, d = 0) => (v == null) ? '---' : Number(v).toFixed(d);

// ── Compass: anti-jump rotation ──────────────────────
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
    requestAnimationFrame(() => { el.style.transition = ''; });
    return;
  }

  let delta = hdg - _prevHdg;
  if (delta > 180) delta -= 360;
  if (delta < -180) delta += 360;
  _unwrappedHdg += delta;
  _prevHdg = hdg;

  el.style.transform = `rotate(${_unwrappedHdg}deg)`;
}

// ── Состояние: последнее из сима и последнее из SimBrief ────
let lastData = {};   // FlightData
let lastPlan = {};   // FlightPlanInfo

// ── Единая точка рендера с приоритетом ──────────────────────
function renderAll() {
  const d = lastData;
  const p = lastPlan;

  $('ias').textContent  = fmt(d.airspeed_kts);
  $('gs').textContent   = fmt(d.groundspeed_kts);
  $('alt').textContent  = fmt(d.altitude_ft);
  $('hdg').textContent  = fmt(d.heading_deg);
  updateCompass(d.heading_deg);
  $('vs').textContent   = fmt(d.vertical_speed_fpm);
  const prog = getRouteProgress(d, p);
  $('dist').textContent = prog ? fmt(prog.remain, 0) : '---';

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

// ── State machine для фаз ────────────────────────────
let currentPhase = null;
let pendingPhase = null;
let pendingSince = 0;
const PHASE_HOLD_MS = 2000;

const PHASE_LABEL = {
  BOARDING:   'BRD',
  TAXI_OUT:   'TXI',
  TAKEOFF:    'TO',
  CLIMB:      'CLB',
  CRUISE:     'CRZ',
  DESCENT:    'DSC',
  APPROACH:   'APP',
  DEBOARDING: 'DEB',
  TAXI_IN:    'TXI',
  TAXI:       'TXI',
  GND:        'GND',
};

function computePhase(d, plan) {
  if (d.on_ground == null) return null;

  const gs    = d.groundspeed_kts ?? 0;
  const alt   = d.altitude_ft ?? 0;
  const vs    = d.vertical_speed_fpm ?? 0;
  const dist  = d.gps_distance_remaining_nm;
  const total = plan?.distance_nm;

  const nearOrigin = dist != null && total && dist > total * 0.9;
  const nearDest   = dist != null && dist < 5;
  const onApproach = dist != null && dist < 30 && alt < 5000;

  if (d.on_ground) {
    if (gs < 3) {
      if (nearOrigin) return 'BOARDING';
      if (nearDest)   return 'DEBOARDING';
      return 'GND';
    }
    if (gs < 40) {
      if (nearOrigin) return 'TAXI_OUT';
      if (nearDest)   return 'TAXI_IN';
      return 'TAXI';
    }
    return 'TAKEOFF';
  }

  if (vs > 500)  return 'CLIMB';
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
    
    // Меняем только текст в баре
    $('phase').textContent = PHASE_LABEL[newPhase] ?? newPhase;
    
    // Вызываем показ сообщения с иконкой
    onPhaseChange(old, newPhase, plan);
  }
}

// ── Сообщения для зрителей ───────────────────────────
const PHASE_MESSAGE = {
  TAKEOFF:    (p) => ({ icon: 'icon-takeoff',    text: p.origin_icao ? `DEPARTED ${p.origin_icao}` : 'AIRBORNE' }),
  CLIMB:      ()  => ({ icon: 'icon-climb',      text: 'CLIMBING' }),
  CRUISE:     ()  => ({ icon: 'icon-cruise',     text: 'CRUISE' }),
  DESCENT:    ()  => ({ icon: 'icon-descent',    text: 'DESCENDING' }),
  APPROACH:   (p) => ({ icon: 'icon-approach',   text: p.destination_icao ? `APPROACHING ${p.destination_icao}` : 'ON APPROACH' }),
  DEBOARDING: (p) => ({ icon: 'icon-deboarding', text: p.destination_icao ? `ARRIVED AT ${p.destination_icao}` : 'ARRIVED' }),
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
  
  // Вставляем SVG-иконку и текст
  el.innerHTML = `
    <svg class="msg-icon"><use href="#${iconId}"></use></svg>
    <span>${text}</span>
  `;
  
  el.classList.add('show');
  clearTimeout(messageTimer);
  messageTimer = setTimeout(() => el.classList.remove('show'), 8000); // Уменьшил до 8 сек
}

// ── Прогресс-бар ─────────────────────────────────────
function haversineNm(lat1, lon1, lat2, lon2) {
  const R = 3440.065;
  const toRad = (d) => d * Math.PI / 180;
  const dLat = toRad(lat2 - lat1);
  const dLon = toRad(lon2 - lon1);
  const a = Math.sin(dLat / 2) ** 2
          + Math.cos(toRad(lat1)) * Math.cos(toRad(lat2)) * Math.sin(dLon / 2) ** 2;
  return 2 * R * Math.asin(Math.sqrt(a));
}

function isValidCoord(lat, lon) {
  return Number.isFinite(lat) && Number.isFinite(lon)
    && Math.abs(lat) <= 90 && Math.abs(lon) <= 180
    && Math.abs(lat) > 1e-3 && Math.abs(lon) > 1e-3;
}

function getRouteProgress(d, p) {
  // 1. GPS DISTANCE REMAINING из сима (если работает)
  if (d.gps_distance_remaining_nm != null && p.distance_nm) {
    return { total: p.distance_nm, remain: d.gps_distance_remaining_nm };
  }
  // 2. Fallback: haversine по координатам (только если они валидные)
  if (isValidCoord(p.origin_lat, p.origin_lon)
      && isValidCoord(p.destination_lat, p.destination_lon)
      && isValidCoord(d.latitude, d.longitude)) {
    const total = haversineNm(p.origin_lat, p.origin_lon, p.destination_lat, p.destination_lon);
    const remain = haversineNm(d.latitude, d.longitude, p.destination_lat, p.destination_lon);
    return { total, remain };
  }
  return null;
}

function updateProgress(d, plan) {
  const fill = $('progress-fill');
  if (!fill) return;
  const prog = getRouteProgress(d, plan);
  if (!prog || prog.total <= 0) return;
  const pct = Math.max(0, Math.min(100, ((prog.total - prog.remain) / prog.total) * 100));
  fill.style.width = pct + '%';
}

// ── WebSocket ────────────────────────────────────────
window.overlayWS.connect((msg) => {
  if (msg.type === 'FlightData') {
    lastData = msg.payload;
    renderAll();
  } else if (msg.type === 'FlightPlan') {
    lastPlan = msg.payload;
    renderAll();
  }
});