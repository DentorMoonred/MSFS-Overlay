const MAX_MESSAGES = 10;
const FADE_AFTER_MS = 25000;
const FADE_DURATION_MS = 500;
const MAX_TEXT_LEN = 250;
const STAGGER_MS = 150;   // delay between messages in a batch
const SUPERCHAT_FADE_AFTER_MS = 75000;

// Classic YouTube colors for names in the chat by roles
const YOUTUBE_ROLE_COLORS = {
  OWNER: '#ffd600',      // Yellow badge/accent for channel owner
  MODERATOR: '#5e84f1',  // Blue color for YouTube moderator
  VERIFIED: '#aaaaaa',   // Light gray for verified users
  MEMBER: '#2ba640',     // Brand green for YouTube member
};

// The container for chat messages
const container = document.getElementById('chat');
let pendingBatch = [];
let isProcessingBatch = false;

function escapeHtml(s) {
  return String(s)
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;');
}

// Normalize a hex color string to the format "#RRGGBB" or "#RRGGBBAA".
function normalizeHexColor(raw, fallback = '#ffb300') {
  if (!raw || typeof raw !== 'string') return fallback;
  const trimmed = raw.trim();
  if (/^#[0-9a-fA-F]{6}$/.test(trimmed) || /^#[0-9a-fA-F]{8}$/.test(trimmed)) {
    return trimmed;
  }
  if (/^[0-9a-fA-F]{6}$/.test(trimmed)) {
    return '#' + trimmed;
  }
  return fallback;
}

// Get the label and icon URL for a badge, regardless of whether it's a string or an object.
function getBadgeInfo(badge) {
  if (typeof badge === 'string') {
    return { label: badge, iconUrl: '' };
  }
  if (!badge || typeof badge !== 'object') {
    return { label: '', iconUrl: '' };
  }
  return {
    label: String(badge.label || badge.name || badge.kind || badge.role || '').trim(),
    iconUrl: String(badge.icon_url || badge.iconUrl || badge.url || '').trim(),
  };
}

// Render the message text block. If `segments` contains smiles (inline
// emotes), render them as <img>. Otherwise fall back to plain `text`.
function renderTextBlock(msg) {
  const segments = Array.isArray(msg.segments) ? msg.segments : [];
  const hasSmile = segments.some(s => s && s.type === 'smile');
  const fallback = msg.text || '';

  // Long messages: truncated plain text, no rich rendering
  if (fallback.length > MAX_TEXT_LEN) {
    return `<span class="chat-text">${escapeHtml(fallback.slice(0, MAX_TEXT_LEN) + '…')}</span>`;
  }

  // Short messages with smiles: render segments
  if (hasSmile) {
    const parts = segments.map(s => {
      if (!s || typeof s !== 'object') return '';
      if (s.type === 'text') {
        return escapeHtml(s.text || '');
      }
      if (s.type === 'smile') {
        const safeName = escapeHtml(s.name || '');
        const alt = `:${safeName}:`;
        return `<img class="chat-smile" src="${escapeHtml(s.url || '')}" alt="${alt}" title="${alt}" referrerpolicy="no-referrer">`;
      }
      return '';
    }).join('');
    return `<span class="chat-text">${parts}</span>`;
  }

  // Short messages without smiles: plain text
  return fallback
    ? `<span class="chat-text">${escapeHtml(fallback)}</span>`
    : '';
}

function addMessage(msg) {
  const isSuperchat = Boolean(msg.is_superchat);

  const el = document.createElement('div');
  el.className = isSuperchat ? 'chat-msg superchat' : 'chat-msg';

  const parsedBadges = (Array.isArray(msg.badges) ? msg.badges : [])
    .map(getBadgeInfo)
    .filter(b => b.label || b.iconUrl);

  const upperLabels = parsedBadges.map(b => b.label.toUpperCase());

  // Platform detection — from the ChatMessage.platform field
  const isTwitch = msg.platform === 'twitch';
  if (isTwitch) {
    el.classList.add('platform-twitch');
  }

  // Role-based classes only for YouTube (Twitch uses author_color, not roles)
  let role = 'default';
  if (!isTwitch) {
    if (upperLabels.includes('OWNER')) {
      role = 'owner';
      el.classList.add('owner');
    } else if (upperLabels.includes('MODERATOR')) {
      role = 'moderator';
      el.classList.add('moderator');
    } else if (msg.is_member || upperLabels.some(l => l.includes('MEMBER'))) {
      role = 'member';
      el.classList.add('member');
    } else if (upperLabels.includes('VERIFIED')) {
      role = 'verified';
      el.classList.add('verified');
    }
  }

  // Signs: picture or text fallback
  const badgesHtml = parsedBadges
    .map(b => {
      const safeLabel = escapeHtml(b.label);
      const cls = b.label.toLowerCase().replace(/[^a-z0-9_-]+/g, '-');
      if (b.iconUrl) {
        return `<img class="chat-badge-icon" src="${escapeHtml(b.iconUrl)}" alt="${safeLabel}" title="${safeLabel}" referrerpolicy="no-referrer">`;
      }
      return `<span class="chat-badge chat-badge-${escapeHtml(cls)}">${safeLabel}</span>`;
    })
    .join('');

  const avatar = msg.avatar_url
    ? `<img class="chat-avatar" src="${escapeHtml(msg.avatar_url)}" alt="" referrerpolicy="no-referrer">`
    : '<span class="chat-avatar chat-avatar-placeholder"></span>';

  // Nickname color priority:
  // - Twitch: only author_color from Twitch (display_color). No role fallback.
  // - YouTube: author_color (always null) → role-based YouTube palette.
  const authorColor = isTwitch
    ? (msg.author_color || '')
    : (role === 'owner'     ? YOUTUBE_ROLE_COLORS.OWNER :
       role === 'moderator' ? YOUTUBE_ROLE_COLORS.MODERATOR :
       role === 'member'    ? YOUTUBE_ROLE_COLORS.MEMBER :
       role === 'verified'  ? YOUTUBE_ROLE_COLORS.VERIFIED : '');

  const amountRaw = String(msg.superchat_amount || msg.amount || '').trim();
  const amountHtml = isSuperchat && amountRaw
    ? `<span class="sc-amount">${escapeHtml(amountRaw)}</span>`
    : '';

  let authorStyle = '';
  if (isSuperchat) {
    const scColor = normalizeHexColor(
      msg.superchat_color || msg.sc_color || msg.header_color
    );
    el.style.setProperty('--sc-color', scColor);
    const scAuthorColor = msg.sc_author_color || '#111111';
    authorStyle = ` style="color: ${escapeHtml(scAuthorColor)};"`;
  } else if (authorColor) {
    authorStyle = ` style="color: ${authorColor};"`;
  }

  const textBlock = renderTextBlock(msg);

  el.innerHTML =
    avatar +
    `<div class="chat-body">` +
      `<div class="chat-header">` +
        `<span class="chat-author"${authorStyle}>${escapeHtml(msg.author || '?')}</span>` +
        badgesHtml +
        amountHtml +
      `</div>` +
      textBlock +
    `</div>`;

  container.appendChild(el);

  while (container.children.length > MAX_MESSAGES) {
    container.removeChild(container.firstChild);
  }

  const fadeAfter = isSuperchat ? SUPERCHAT_FADE_AFTER_MS : FADE_AFTER_MS;

  setTimeout(() => {
    el.classList.add('fading');
    setTimeout(() => el.remove(), FADE_DURATION_MS);
  }, fadeAfter);
}

// Queue messages and insert them one by one with a small delay.
// This prevents "batch of 10 appears at once" from polling.
function enqueueMessage(msg) {
  pendingBatch.push(msg);
  if (!isProcessingBatch) processBatch();
}

async function processBatch() {
  isProcessingBatch = true;
  while (pendingBatch.length > 0) {
    const msg = pendingBatch.shift();
    try {
      addMessage(msg);
    } catch (e) {
      console.error('Failed to render chat message:', e, msg);
    }
    await new Promise(r => setTimeout(r, STAGGER_MS));
  }
  isProcessingBatch = false;
}

window.overlayWS.connect((msg) => {
  if (msg.type === 'Chat') {
    enqueueMessage(msg.payload);
  }
});