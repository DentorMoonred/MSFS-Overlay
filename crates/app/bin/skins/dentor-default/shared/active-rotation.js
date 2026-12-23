(() => {
  'use strict';

  const DEFAULT_INTERVAL_MS = 8000;
  const DEFAULT_TRANSITION_MS = 450;
  const DEFAULT_VISIBLE_COUNT = 3;
  const ANIMATION_STAGGER_MS = 70;
  const controllers = new WeakMap();

  function createElement(tagName, className, text) {
    const element = document.createElement(tagName);

    if (className) {
      element.className = className;
    }

    if (text !== undefined) {
      element.textContent = text;
    }

    return element;
  }

  function getRoutePool(routes) {
    return Object.entries(routes).filter(([, route]) => (
      route &&
      route.flight &&
      route.airline &&
      route.origin?.icao &&
      route.destination?.icao
    ));
  }

  function shuffle(items) {
    const result = items.slice();

    for (let index = result.length - 1; index > 0; index -= 1) {
      const randomIndex = Math.floor(Math.random() * (index + 1));
      [result[index], result[randomIndex]] = [result[randomIndex], result[index]];
    }

    return result;
  }

  function pickRoutes(pool, count, previousKeys) {
    const freshRoutes = shuffle(pool.filter(([key]) => !previousKeys.has(key)));
    const selected = freshRoutes.slice(0, count);

    if (selected.length < count) {
      const selectedKeys = new Set(selected.map(([key]) => key));
      const remainingRoutes = shuffle(pool.filter(([key]) => !selectedKeys.has(key)));
      selected.push(...remainingRoutes.slice(0, count - selected.length));
    }

    return selected;
  }

  function createFlightCard(key, route, airlines) {
    const card = createElement('article', 'flight-card');
    const topMeta = createElement('div', 'flight-meta-top');
    const airlineInfo = createElement('span', 'airline-info');
    const airline = airlines[route.airline];
    const airlineIcon = createElement('i');

    if (airline?.iconClass) {
      airlineIcon.classList.add(...airline.iconClass.split(/\s+/).filter(Boolean));
      airlineIcon.setAttribute('aria-hidden', 'true');
      airlineInfo.append(airlineIcon);
    }

    airlineInfo.append(createElement(
      'span',
      'f-airline',
      airline?.name || route.airline,
    ));
    topMeta.append(
      airlineInfo,
      createElement('span', 'f-flight', route.flight),
    );

    const mainRoute = createElement('div', 'flight-route-main');
    mainRoute.append(
      createElement('span', 'f-dep', route.origin.icao),
      createElement('span', 'separator', '➔'),
      createElement('span', 'f-arr', route.destination.icao),
    );

    const bottomMeta = createElement('div', 'flight-meta-bottom');
    const cityRoute = [route.origin.city, route.destination.city]
      .filter(Boolean)
      .join(' — ');

    bottomMeta.append(
      createElement('span', 'f-acft', route.aircraft || ''),
      createElement('span', 'f-cities', cityRoute),
      createElement('span', 'f-eet', `EET ${route.eet || '—'}`),
    );

    card.dataset.routeKey = key;
    card.append(topMeta, mainRoute, bottomMeta);
    return card;
  }

  function animateCards(cards, direction, duration) {
    if (duration === 0) {
      return Promise.resolve([]);
    }

    const isLeaving = direction === 'out';
    const animations = cards
      .filter((card) => typeof card.animate === 'function')
      .map((card, index) => card.animate(
        isLeaving
          ? [
              { opacity: 1, transform: 'translateY(0)' },
              { opacity: 0, transform: 'translateY(-10px)' },
            ]
          : [
              { opacity: 0, transform: 'translateY(10px)' },
              { opacity: 1, transform: 'translateY(0)' },
            ],
        {
          duration,
          delay: index * ANIMATION_STAGGER_MS,
          easing: 'ease-in-out',
          fill: 'both',
        },
      ));

    return Promise.all(animations.map((animation) => (
      animation.finished.catch(() => null)
    ))).then(() => animations);
  }

  function mountRandomFlightRotation({
    container,
    visibleCount = DEFAULT_VISIBLE_COUNT,
    intervalMs = DEFAULT_INTERVAL_MS,
    transitionMs = DEFAULT_TRANSITION_MS,
  } = {}) {
    if (typeof container === 'string') {
      container = document.getElementById(container);
    }

    if (!(container instanceof Element)) {
      return null;
    }

    controllers.get(container)?.stop();

    const routes = window.ROUTES_DB || {};
    const airlines = window.AIRLINES_DB || {};
    const pool = getRoutePool(routes);
    const count = Math.max(1, Math.floor(Number(visibleCount) || DEFAULT_VISIBLE_COUNT));
    const interval = Math.max(1000, Number(intervalMs) || DEFAULT_INTERVAL_MS);
    const transition = Math.max(0, Number(transitionMs) || 0);

    container.replaceChildren();
    container.setAttribute('role', 'region');
    container.setAttribute('aria-label', 'Random flight routes');

    if (pool.length === 0) {
      return null;
    }

    let currentRoutes = pickRoutes(pool, Math.min(count, pool.length), new Set());
    let timer = null;
    let animations = [];
    let running = true;
    let rotating = false;

    function render(routeEntries) {
      const cards = routeEntries.map(([key, route]) => (
        createFlightCard(key, route, airlines)
      ));
      container.replaceChildren(...cards);
      return cards;
    }

    function scheduleNext() {
      if (running && pool.length > currentRoutes.length) {
        timer = window.setTimeout(rotate, interval);
      }
    }

    async function rotate() {
      if (!running || rotating || pool.length <= currentRoutes.length) {
        return;
      }

      window.clearTimeout(timer);
      rotating = true;

      const currentCards = Array.from(container.querySelectorAll('.flight-card'));
      animations = await animateCards(currentCards, 'out', transition);

      if (!running) {
        animations.forEach((animation) => animation.cancel());
        animations = [];
        rotating = false;
        return;
      }

      animations.forEach((animation) => animation.cancel());
      animations = [];

      const previousKeys = new Set(currentRoutes.map(([key]) => key));
      currentRoutes = pickRoutes(pool, Math.min(count, pool.length), previousKeys);
      const nextCards = render(currentRoutes);
      animations = await animateCards(nextCards, 'in', transition);
      animations.forEach((animation) => animation.cancel());
      animations = [];
      rotating = false;
      scheduleNext();
    }

    function stop() {
      running = false;
      window.clearTimeout(timer);
      animations.forEach((animation) => animation.cancel());
      animations = [];
      timer = null;
    }

    render(currentRoutes);
    scheduleNext();

    const controller = {
      next: rotate,
      stop,
      get currentRoutes() {
        return currentRoutes.map(([key]) => key);
      },
    };

    controllers.set(container, controller);
    return controller;
  }

  window.mountRandomFlightRotation = mountRandomFlightRotation;
})();
