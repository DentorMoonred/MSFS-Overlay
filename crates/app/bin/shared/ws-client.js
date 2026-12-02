window.overlayWS = {
  connect(onMessage) {
    const proto = location.protocol === 'https:' ? 'wss' : 'ws';
    const ws = new WebSocket(`${proto}://${location.host}/ws`);
    ws.onmessage = (e) => {
      try { onMessage(JSON.parse(e.data)); } catch (_) {}
    };
    ws.onclose = () => setTimeout(() => this.connect(onMessage), 2000);
    return ws;
  }
};

// Отключаем выделение, драг и правый клик в оверлее
document.addEventListener('contextmenu', (e) => {
  const tag = e.target?.tagName?.toLowerCase();
  if (tag === 'input' || tag === 'textarea') return;
  e.preventDefault();
});

document.addEventListener('dragstart', (e) => e.preventDefault());

const _s = document.createElement('style');
_s.textContent = `
  html, body {
    user-select: none;
    -webkit-user-select: none;
    cursor: default;
  }
  input, textarea, [contenteditable] {
    user-select: text;
    -webkit-user-select: text;
    cursor: text;
  }
`;
document.head.appendChild(_s);