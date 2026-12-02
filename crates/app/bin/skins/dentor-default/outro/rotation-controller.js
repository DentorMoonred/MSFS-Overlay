window.createFlightRotation = function (opts) {
  const {
    activeMount,
    randomMount,
    renderCardHtml,
    pool,
    randomCount = 2,
    intervalMs = 6000,
    transitionMs = 500,
    staggerMs = 80,
    mode = 'slide',
    poolHardExclude = [],
    activeFixed = null,        // ← NEW: если хочется задать конкретный рейс руками
  } = opts;

  const poolKeys = Object.keys(pool).filter(k => !poolHardExclude.includes(k));
  const isFlip = mode === 'flip';

  // ── Активная карточка: выбирается ОДИН раз и висит до перезагрузки ──
  let activeKey = null;
function pickActiveKey() {
  if (activeFixed && poolKeys.includes(activeFixed)) return activeFixed;
  const saved = sessionStorage.getItem('activeFlightKey');
  if (saved && poolKeys.includes(saved)) return saved;
  if (!poolKeys.length) return null;
  const k = poolKeys[Math.floor(Math.random() * poolKeys.length)];
  sessionStorage.setItem('activeFlightKey', k);
  return k;
}

  let currentKeys = [];
  let timer = null;
  let busy = false;

  const sleep = (ms) => new Promise(r => setTimeout(r, ms));
  const animClass = (phase) =>
    phase === 'leave'
      ? (isFlip ? 'flip-out' : 'slide-out')
      : (isFlip ? 'flip-in'  : 'slide-in');
  const animClassOpposite = (phase) =>
    phase === 'leave'
      ? (isFlip ? 'flip-in'  : 'slide-in')
      : (isFlip ? 'flip-out' : 'slide-out');

  function pickRandomKeys(n, hardExclude, softExclude) {
    let available = poolKeys.filter(k => !hardExclude.includes(k));
    if (!available.length) return [];
    let preferred = available.filter(k => !softExclude.includes(k));
    if (preferred.length < n) preferred = available;
    const picked = [];
    while (picked.length < n && preferred.length) {
      const i = Math.floor(Math.random() * preferred.length);
      picked.push(preferred.splice(i, 1)[0]);
    }
    return picked;
  }

  function renderActive() {
    if (!activeMount) return;
    if (!activeKey) { activeMount.innerHTML = ''; return; }
    activeMount.innerHTML = renderCardHtml(activeKey, 'active', null);
  }

  function renderRandom(keys) {
    randomMount.innerHTML = keys.map(k => renderCardHtml(k, 'upcoming', null)).join('');
    currentKeys = keys.slice();
  }

  function applyAnim(phase) {
    const cards = Array.from(randomMount.querySelectorAll('.flight-card'));
    const add = animClass(phase);
    cards.forEach((card, i) => {
      card.classList.remove('slide-in','slide-out','flip-in','flip-out');
      card.style.animationDelay = `${i * staggerMs}ms`;
      card.classList.add(add);
    });
  }

  async function rotate() {
    if (busy || poolKeys.length <= randomCount + 1) return;
    busy = true;

    applyAnim('leave');
    await sleep(transitionMs + (randomCount - 1) * staggerMs + 50);

    // hardExclude — активная карточка, softExclude — текущие две
    const newKeys = pickRandomKeys(randomCount, [activeKey], currentKeys);
    renderRandom(newKeys);

    applyAnim('enter');
    await sleep(transitionMs + (randomCount - 1) * staggerMs + 50);
    busy = false;
  }

  function start() {
    stop();
    currentKeys = pickRandomKeys(randomCount, [activeKey], []);
    renderRandom(currentKeys);
    applyAnim('enter');
    timer = setInterval(rotate, intervalMs);
  }

  function stop() {
    if (timer) clearInterval(timer);
    timer = null;
  }

  return {
    init() {
      activeKey = pickActiveKey();   // ← фиксируется здесь, один раз
      renderActive();
      start();
    },
    rotate,
    refreshActive: () => { activeKey = pickActiveKey(); renderActive(); },
    stop,
    get activeKey() { return activeKey; },
  };
};