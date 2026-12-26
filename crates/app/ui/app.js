// Disable browser context menu outside of input fields.
// Inputs, textareas, and contenteditable keep the native menu (for Paste / Copy).
document.addEventListener('contextmenu', (e) => {
    if (e.target.closest('input, textarea, select, [contenteditable="true"]')) return;
    e.preventDefault();
});

const { invoke } = window.__TAURI__.core;
const $ = (s) => document.querySelector(s);
const $$ = (s) => document.querySelectorAll(s);
let translations = {};

// --- Localization ---
async function loadLocale(lang) {
    try {
        // Fall back to English if lang is not en/ru
        const safeLang = lang === 'ru' ? 'ru' : 'en';
        const resp = await fetch(`./locales/${safeLang}.json`);
        translations = await resp.json();

        document.querySelectorAll('[data-i18n]').forEach((el) => {
            const key = el.dataset.i18n;
            if (translations[key]) {
                el.textContent = translations[key];
            }
        });
    } catch (e) {
        console.error('Failed to load locale:', e);
    }
}

// --- Tabs ---
$$('.tab').forEach((t) => {
    t.addEventListener('click', () => {
        $$('.tab').forEach((x) => x.classList.remove('active'));
        $$('.page').forEach((x) => x.classList.remove('active'));
        t.classList.add('active');
        $('#page-' + t.dataset.tab).classList.add('active');
        setTimeout(updatePreviewScales, 50);
    });
});

// --- Template list + dropdown initialization ---
let allSkins = [];

async function initTemplates() {
    allSkins = await invoke('get_skins');
    const settings = await invoke('get_settings');

    // Load UI language from settings (fallback for locales like en-US, ru-RU)
    const rawLang = settings.language || 'en';
    const safeLang = rawLang.startsWith('ru') ? 'ru' : 'en';
    const langSel = $('#lang');
    if (langSel) langSel.value = safeLang;
    await loadLocale(safeLang);

    // Populate per-kind dropdowns, grouped by skin
    $$('.template-select').forEach((sel) => {
        const kind = sel.dataset.kind;
        const activePath = settings.active[kind] || '';
        sel.innerHTML = '';

        let hasAny = false;

        allSkins.forEach((skin) => {
            const kindInfo = skin.kinds.find((k) => k.kind === kind);
            if (!kindInfo || kindInfo.variants.length === 0) return;
            hasAny = true;

            const builtinMark = skin.source === 'builtin' ? ' (built-in)' : '';

            kindInfo.variants.forEach((v) => {
                const opt = document.createElement('option');
                opt.value = v.path;
                opt.dataset.active = v.path === activePath ? '1' : '0';
                opt.dataset.skinId = skin.id;

                const variantSuffix = kindInfo.variants.length > 1 ? ` · ${v.name}` : '';
                const dot = v.path === activePath ? '● ' : '';
                opt.textContent = dot + skin.name + builtinMark + variantSuffix;

                sel.appendChild(opt);
            });
        });

        if (!hasAny) {
            const opt = document.createElement('option');
            opt.textContent = '(no variants)';
            opt.value = '';
            sel.appendChild(opt);
            sel.disabled = true;

            const frame = $(`.preview-frame[data-kind="${kind}"]`);
            if (frame) {
                frame.srcdoc = `<body style="background:#1a1a1f;color:#666;font-family:sans-serif;display:flex;align-items:center;justify-content:center;height:100vh;margin:0;font-size:12px">
                    No templates for "${kind}"<br>Add a skin with this kind</body>`;
            }
            return;
        }

        sel.disabled = false;

        // Select the current path if it exists in the list
        const exists = Array.from(sel.options).some((o) => o.value === activePath);
        if (exists) {
            sel.value = activePath;
        } else if (sel.options.length > 0) {
            sel.selectedIndex = 0;
        }

        const frame = $(`.preview-frame[data-kind="${kind}"]`);
        if (frame && sel.value) {
            frame.src = `http://127.0.0.1:8765/${sel.value}/overlay.html?v=${Date.now()}`;
        }
        updateSaveState(kind, sel);
    });

    // Skin dropdown
    initSkinBar(settings);

    if (settings.simbrief.pilot_id) $('#pilot-id').value = settings.simbrief.pilot_id;
    $('#refresh-min').value = settings.simbrief.refresh_interval_min;

    if (settings.youtube) {
        document.getElementById('yt-enabled').checked = settings.youtube.enabled;
        document.getElementById('yt-channel').value = settings.youtube.channel || '';
    }

    if (settings.twitch) {
        document.getElementById('tw-enabled').checked = Boolean(settings.twitch.enabled);
        document.getElementById('tw-channel').value = settings.twitch.channel || '';
    }

    if (settings.vk) {
        document.getElementById('vk-enabled').checked = Boolean(settings.vk.enabled);
        document.getElementById('vk-channel').value = settings.vk.channel || '';
        document.getElementById('vk-connect-token').value = settings.vk.connect_token || '';
    }
}

// --- Skin bar ---
let skinBarBound = false;

function initSkinBar(settings) {
    const sel = $('#skin-select');
    const reset = $('#skin-reset');
    sel.innerHTML = '';

    allSkins.forEach((skin) => {
        const opt = document.createElement('option');
        opt.value = skin.id;
        opt.textContent = skin.name + (skin.source === 'builtin' ? ' (built-in)' : '');
        sel.appendChild(opt);
    });

    const current =
        settings.skin && allSkins.some((s) => s.id === settings.skin)
            ? settings.skin
            : allSkins[0]?.id || '';
    if (current) sel.value = current;

    updateSkinStatus(settings);

    if (!skinBarBound) {
        sel.addEventListener('change', async () => {
            try {
                await invoke('set_skin', { skinId: sel.value });
                await initTemplates();
            } catch (e) {
                alert('set_skin failed: ' + e);
            }
        });

        reset.addEventListener('click', async () => {
            try {
                await invoke('set_skin', { skinId: sel.value });
                await initTemplates();
            } catch (e) {
                alert('reset failed: ' + e);
            }
        });

        skinBarBound = true;
    }
}

function computeOverrides(settings) {
    if (!settings.skin) return [];
    const skin = allSkins.find((s) => s.id === settings.skin);
    if (!skin) return [];
    const overrides = [];
    skin.kinds.forEach((kindInfo) => {
        const currentPath = settings.active[kindInfo.kind];
        if (!currentPath) return;
        const fromSkinPaths = kindInfo.variants.map((v) => v.path);
        if (!fromSkinPaths.includes(currentPath)) {
            overrides.push(kindInfo.kind);
        }
    });
    return overrides;
}

function updateSkinStatus(settings) {
    const overrides = computeOverrides(settings);
    const status = $('#skin-status');
    const reset = $('#skin-reset');
    if (overrides.length === 0) {
        status.textContent = '';
        reset.disabled = true;
    } else {
        status.textContent = `⚠ ${overrides.length} override${overrides.length > 1 ? 's' : ''}: ${overrides.join(', ')}`;
        reset.disabled = false;
    }
}

function updateSaveState(kind, sel) {
    const btn = $(`.save-btn[data-kind="${kind}"]`);
    if (!btn) return;
    const opt = sel.querySelector(`option[value="${sel.value}"]`);
    btn.disabled = opt?.dataset.active === '1';
}

// --- Event handlers ---
$$('.template-select').forEach((sel) => {
    sel.addEventListener('change', () => {
        const kind = sel.dataset.kind;
        const frame = $(`.preview-frame[data-kind="${kind}"]`);
        if (frame && sel.value) {
            frame.src = `http://127.0.0.1:8765/${sel.value}/overlay.html?v=${Date.now()}`;
        }
        updateSaveState(kind, sel);
    });
});

$$('.save-btn[data-kind]').forEach((btn) => {
    btn.addEventListener('click', async () => {
        const kind = btn.dataset.kind;
        const sel = $(`.template-select[data-kind="${kind}"]`);
        try {
            await invoke('set_active', { kind, path: sel.value });
            sel.querySelectorAll('option').forEach((o) => {
                const name = o.textContent.replace(/^● /, '');
                const isActive = o.value === sel.value;
                o.textContent = (isActive ? '● ' : '') + name;
                o.dataset.active = isActive ? '1' : '0';
            });
            updateSaveState(kind, sel);
            const freshSettings = await invoke('get_settings');
            updateSkinStatus(freshSettings);
            const toast = $(`.saved-toast[data-kind="${kind}"]`);
            if (toast) {
                toast.classList.add('show');
                setTimeout(() => toast.classList.remove('show'), 2500);
            }
        } catch (e) {
            alert('Save failed: ' + e);
        }
    });
});

$$('.url-box button').forEach((btn) => {
    btn.addEventListener('click', () => {
        navigator.clipboard.writeText(btn.dataset.url);
        const orig = btn.textContent;
        btn.textContent = translations['btn.copied'] || 'Copied';
        setTimeout(() => (btn.textContent = orig), 1500);
    });
});

$('#test-sb').addEventListener('click', async () => {
    const pid = $('#pilot-id').value.trim();
    const out = $('#sb-result');
    if (!pid) {
        out.textContent = 'Enter Pilot ID';
        out.className = 'result show err';
        return;
    }
    out.textContent = translations['config.testing'] || 'Testing...';
    out.className = 'result show';
    try {
        const plan = await invoke('test_simbrief', { pilotId: pid });
        out.textContent = `OK\n${plan.origin_icao ?? '?'} → ${plan.destination_icao ?? '?'}\nCallsign: ${plan.callsign ?? '—'}\nReg: ${plan.registration ?? '—'}`;
        out.className = 'result show ok';
    } catch (e) {
        out.textContent = (translations['config.error'] || 'Error: ') + e;
        out.className = 'result show err';
    }
});

$('#save-config').addEventListener('click', async () => {
    const out = $('#save-result');
    try {
        const settings = await invoke('get_settings');
        settings.simbrief.pilot_id = $('#pilot-id').value.trim() || null;
        settings.simbrief.refresh_interval_min = parseInt($('#refresh-min').value) || 10;
        settings.language = $('#lang').value;
        settings.youtube = settings.youtube || {};
        settings.youtube.enabled = document.getElementById('yt-enabled').checked;
        settings.youtube.channel = document.getElementById('yt-channel').value.trim() || null;
        settings.twitch = settings.twitch || {};
        settings.twitch.enabled = document.getElementById('tw-enabled').checked;
        settings.twitch.channel = document.getElementById('tw-channel').value.trim() || null;
        settings.vk = settings.vk || {};
        settings.vk.enabled = document.getElementById('vk-enabled').checked;
        settings.vk.channel = document.getElementById('vk-channel').value.trim() || null;
        settings.vk.connect_token = document.getElementById('vk-connect-token').value.trim() || null;

        await invoke('save_settings', { settings });

        // Apply the new language immediately
        await loadLocale(settings.language);

        out.textContent = translations['config.saved_ok'] || 'Saved.';
        out.className = 'result show ok';
        setTimeout(() => (out.className = 'result'), 2000);
    } catch (e) {
        out.textContent = (translations['config.error'] || 'Error: ') + e;
        out.className = 'result show err';
    }
});

// --- WebSocket live data ---
let ws;

function connectWs() {
    try {
        ws = new WebSocket('ws://127.0.0.1:8765/ws');

        ws.onmessage = (e) => {
            const msg = JSON.parse(e.data);
            if (msg.type === 'FlightData') {
                const d = msg.payload;
                $('#dot-sim').className = 'dot on';
                $('#live-ias').textContent = (d.airspeed_kts ?? 0).toFixed(0);
                $('#live-alt').textContent = (d.altitude_ft ?? 0).toFixed(0);
                if (d.atc_id) $('#live-cs').textContent = d.atc_id;
            } else if (msg.type === 'FlightPlan') {
                $('#dot-sb').className = 'dot on';
                if (msg.payload.callsign) $('#live-cs').textContent = msg.payload.callsign;
            }
        };

        ws.onclose = () => {
            $('#dot-sim').className = 'dot off';
            $('#dot-sb').className = 'dot off';
            setTimeout(connectWs, 2000);
        };
    } catch (e) {
        setTimeout(connectWs, 2000);
    }
}

connectWs();

initTemplates().then(() => {
    updatePreviewScales();
    setTimeout(updatePreviewScales, 200);
});

function updatePreviewScales() {
    document.querySelectorAll('.preview-wrap').forEach((wrap) => {
        const frame = wrap.querySelector('.preview-frame');
        if (!frame) return;
        const scale = wrap.clientWidth / 1920;
        frame.style.transform = `scale(${scale})`;
    });
}

async function checkForUpdates() {
    try {
        const info = await window.__TAURI__.core.invoke('check_for_updates');
        if (!info) return;

        const bar = document.getElementById('update-bar');
        const text = document.getElementById('update-text');
        const btn = document.getElementById('update-btn');

        text.textContent = `Availible new version ${info.version}`;

        btn.addEventListener('click', async () => {
            try {
                await window.__TAURI__.core.invoke('open_url', { url: info.url });
            } catch (e) {
                console.error('open_url failed:', e);
            }
        });

        bar.classList.remove('hidden');
    } catch (e) {
        console.error('update check failed:', e);
    }
}

window.addEventListener('DOMContentLoaded', () => {
    setTimeout(checkForUpdates, 1500);
});

window.addEventListener('resize', updatePreviewScales);