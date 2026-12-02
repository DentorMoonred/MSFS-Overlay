function setICAO(prefix, code) {
  const chars = (code || '----').padEnd(4, '-').slice(0, 4).split('');
  chars.forEach((c, i) => {
    const el = document.getElementById(`flap-${prefix}${i + 1}`);
    if (el) el.textContent = c.toUpperCase();
  });
}

console.log('[Intro] script.js загружен, подключаюсь к WS...');

window.overlayWS.connect((msg) => {
  console.log('[Intro] WS message:', msg.type);
  if (msg.type === 'FlightPlan') {
    const p = msg.payload;
    console.log('[Intro] FlightPlan:', p.origin_icao, '→', p.destination_icao);
    if (p.origin_icao)      setICAO('o', p.origin_icao);
    if (p.destination_icao) setICAO('d', p.destination_icao);
  }
});