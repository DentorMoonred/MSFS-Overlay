const $ = (id) => document.getElementById(id);

function setICAO(prefix, code) {
  const chars = (code || '----').padEnd(4, '-').slice(0, 4).split('');
  chars.forEach((c, i) => {
    const el = $(`flap-${prefix}${i + 1}`);
    if (el) el.textContent = c.toUpperCase();
  });
}

function setLine(id, icao, text) {
  const el = $(id);
  if (!el) return;
  if (text) {
    el.textContent = icao ? `${icao}: ${text}` : text;
    el.hidden = false;
  } else {
    el.textContent = '';
    el.hidden = true;
  }
}

function setBoxEmpty(boxId, isEmpty) {
  const box = $(boxId);
  if (box) box.dataset.empty = isEmpty ? '1' : '0';
}

function setCategory(id, category) {
  const el = $(id);
  if (!el) return;
  const cat = (category || '').trim().toLowerCase();
  if (cat) {
    el.textContent = cat.toUpperCase();
    el.dataset.cat = cat;
    el.hidden = false;
  } else {
    el.textContent = '';
    delete el.dataset.cat;
    el.hidden = true;
  }
}

function renderWeather(p) {
  if (!p) return;

  setLine('orig-metar', p.origin_icao, p.origin_metar);
  setCategory('orig-wx-cat', p.origin_metar_category);
  setBoxEmpty('wx-orig-metar-box', !p.origin_metar);

  setLine('orig-taf', p.origin_icao, p.origin_taf);
  setBoxEmpty('wx-orig-taf-box', !p.origin_taf);

  setLine('dest-metar', p.destination_icao, p.destination_metar);
  setCategory('dest-wx-cat', p.destination_metar_category);
  setBoxEmpty('wx-dest-metar-box', !p.destination_metar);

  setLine('dest-taf', p.destination_icao, p.destination_taf);
  setBoxEmpty('wx-dest-taf-box', !p.destination_taf);
}

window.overlayWS.connect((msg) => {
  if (msg.type === 'FlightPlan') {
    const p = msg.payload || {};
    if (p.origin_icao)      setICAO('o', p.origin_icao);
    if (p.destination_icao) setICAO('d', p.destination_icao);
    renderWeather(p);
  }
});