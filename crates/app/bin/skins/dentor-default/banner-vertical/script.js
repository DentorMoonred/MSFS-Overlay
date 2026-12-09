const MAX_MESSAGES = 15;
const FADE_AFTER_MS = 25000;
const FADE_DURATION_MS = 500;
const MAX_TEXT_LEN = 250;
const STAGGER_MS = 150;   // delay between messages in a batch

// Classic YouTube colors for names in the chat by roles
const YOUTUBE_ROLE_COLORS = {
  OWNER: '#ffd600',      // Yellow badge/accent for channel owner
  MODERATOR: '#5e84f1',  // Blue color for YouTube moderator
  VERIFIED: '#aaaaaa',   // Light gray for verified users
  MEMBER: '#2ba640',     // Brand green for YouTube member`
};

const container = document.getElementById('chat');
let pendingBatch = [];
let isProcessingBatch = false;

function escapeHtml(s) {
  return s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')
          .replace(/"/g, '&quot;').replace(/'/g, '&#39;');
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
// Get the label for a badge, regardless of whether it's a string or an object.
function getBadgeLabel(badge) {
  if (typeof badge === 'string') return badge;
  if (!badge || typeof badge !== 'object') return '';
  return String(badge.label || badge.name || badge.kind || badge.role || '');
}

function addMessage(msg) {
  if (msg.is_superchat) return;

  const el = document.createElement('div');
  el.className = 'chat-msg';

  const parsedBadges = (Array.isArray(msg.badges) ? msg.badges : [])
    .map(getBadgeInfo)
    .filter(b => b.label || b.iconUrl);

  const upperLabels = parsedBadges.map(b => b.label.toUpperCase());

  // Определяем роль и цвет имени как на YouTube
  let role = 'default';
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

  // Рендерим значки: если есть картинка — <img>, если нет — компактный текстовый фолбэк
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

  let text = msg.text || '';
  if (text.length > MAX_TEXT_LEN) text = text.slice(0, MAX_TEXT_LEN) + '…';

  const avatar = msg.avatar_url
    ? `<img class="chat-avatar" src="${escapeHtml(msg.avatar_url)}" alt="" referrerpolicy="no-referrer">`
    : '<span class="chat-avatar chat-avatar-placeholder"></span>';

  const authorColor =
    role === 'owner'     ? YOUTUBE_ROLE_COLORS.OWNER :
    role === 'moderator' ? YOUTUBE_ROLE_COLORS.MODERATOR :
    role === 'member'    ? YOUTUBE_ROLE_COLORS.MEMBER :
    role === 'verified'  ? YOUTUBE_ROLE_COLORS.VERIFIED : '';

  const authorStyle = authorColor ? ` style="color: ${authorColor};"` : '';

  el.innerHTML =
    avatar +
    `<div class="chat-body">` +
      `<div class="chat-header">` +
        `<span class="chat-author"${authorStyle}>${escapeHtml(msg.author || '?')}</span>` +
        badgesHtml +
      `</div>` +
      `<span class="chat-text">${escapeHtml(text)}</span>` +
    `</div>`;

  container.appendChild(el);

  while (container.children.length > MAX_MESSAGES) {
    container.removeChild(container.firstChild);
  }

  setTimeout(() => {
    el.classList.add('fading');
    setTimeout(() => el.remove(), FADE_DURATION_MS);
  }, FADE_AFTER_MS);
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
    addMessage(msg);
    await new Promise(r => setTimeout(r, STAGGER_MS));
  }
  isProcessingBatch = false;
}

window.overlayWS.connect((msg) => {
  if (msg.type === 'Chat') {
    enqueueMessage(msg.payload);
  }
});