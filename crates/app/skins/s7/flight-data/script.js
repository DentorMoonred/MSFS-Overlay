const $ = (id) => document.getElementById(id);
const fmt = (v, d = 0) => (v == null) ? '---' : Number(v).toFixed(d);

// ── Состояние: последнее из сима и последнее из SimBrief ────
let lastData = {};   // FlightData
let lastPlan = {};   // FlightPlanInfo

// ── Единая точка рендера с приоритетом ──────────────────────
function renderAll() {
  const d = lastData;
  const p = lastPlan;

  // Цифры — только из сима (SimBrief их не знает)
  $('ias').textContent  = fmt(d.airspeed_kts);
  $('gs').textContent   = fmt(d.groundspeed_kts);
  $('alt').textContent  = fmt(d.altitude_ft);
  $('hdg').textContent  = fmt(d.heading_deg);
  $('vs').textContent   = fmt(d.vertical_speed_fpm);
  $('dist').textContent = fmt(d.gps_distance_remaining_nm, 1);

  // Позывной: SimBrief приоритетнее, чем ATC ID из сима
  const callsign = p.callsign || d.atc_id;
  if (callsign) $('callsign').textContent = callsign;

  // Тип ВС: SimBrief (ICAO) приоритетнее, чем ATC MODEL из сима
  const aircraft = p.aircraft_icao || d.atc_model;
  if (aircraft) $('aircraft').textContent = aircraft;

  // Бортномер: только из SimBrief (сим даёт мусор от предыдущего ВС)
  if (p.registration) $('reg').textContent = p.registration;

  // Аэропорты: только из SimBrief
  if (p.origin_icao) {
    $('origin').textContent = p.origin_icao;
    // $('origin-end').textContent = p.origin_icao; // EXPIRED keep for some cases
  }
  if (p.destination_icao) {
    $('destination').textContent = p.destination_icao;
    // $('dest-end').textContent = p.destination_icao; // EXPIRED keep for some cases
  }

  // Фаза и прогресс — пересчитываются на каждом тике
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
    $('phase').textContent = PHASE_LABEL[newPhase] ?? newPhase;
    onPhaseChange(old, newPhase, plan);
  }
}

// ── Сообщения для зрителей ───────────────────────────
const PHASE_MESSAGE = {
  TAKEOFF:    (p) => p.origin_icao      ? `🛫 Departed ${p.origin_icao}`       : '🛫 Airborne',
  CLIMB:      ()  => '⬆️ Climbing',
  CRUISE:     ()  => '✈️ Cruise',
  DESCENT:    ()  => '⬇️ Descending',
  APPROACH:   (p) => p.destination_icao ? `🛬 Approaching ${p.destination_icao}` : '🛬 On approach',
  DEBOARDING: (p) => p.destination_icao ? `✅ Arrived at ${p.destination_icao}`  : '✅ Arrived',
};

function onPhaseChange(oldPhase, newPhase, plan) {
  // Первая установка фазы — инициализация, не событие:
  // при загрузке на перроне не хотим выкидывать сообщение «взлетели».
  if (oldPhase === null) return;

  const msgFn = PHASE_MESSAGE[newPhase];
  if (!msgFn) return;
  showMessage(msgFn(plan ?? lastPlan));
}

let messageTimer;
function showMessage(text) {
  const el = $('message');
  if (!el) return;
  el.textContent = text;
  el.classList.add('show');
  clearTimeout(messageTimer);
  messageTimer = setTimeout(() => el.classList.remove('show'), 12000);
}

// ── Прогресс-бар ─────────────────────────────────────
function updateProgress(d, plan) {
  const total = plan?.distance_nm;
  const remain = d.gps_distance_remaining_nm;
  const fill = $('progress-fill');
  if (!fill) return;
  if (total && remain != null && total > 0) {
    const pct = Math.max(0, Math.min(100, ((total - remain) / total) * 100));
    fill.style.width = pct + '%';
  }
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