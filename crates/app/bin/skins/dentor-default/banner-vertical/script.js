const MAX_MESSAGES = 10;
const FADE_AFTER_MS = 25000;
const FADE_DURATION_MS = 500;
const MAX_TEXT_LEN = 250;

const container = document.getElementById('chat');

function escapeHtml(s) {
  return s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')
          .replace(/"/g, '&quot;').replace(/'/g, '&#39;');
}

function addMessage(msg) {
  // В чат идёт только обычный текст и member, superchat — в баннер донатов
  if (msg.is_superchat) return;

  const el = document.createElement('div');
  el.className = 'chat-msg';
  if (msg.is_member) el.classList.add('member');

  let text = msg.text || '';
  if (text.length > MAX_TEXT_LEN) text = text.slice(0, MAX_TEXT_LEN) + '…';

  el.innerHTML =
    `<span class="chat-author">${escapeHtml(msg.author || '?')}</span>` +
    `<span class="chat-text">${escapeHtml(text)}</span>`;

  container.appendChild(el);
  while (container.children.length > MAX_MESSAGES) {
    container.removeChild(container.firstChild);
  }
  setTimeout(() => {
    el.classList.add('fading');
    setTimeout(() => el.remove(), FADE_DURATION_MS);
  }, FADE_AFTER_MS);
}

window.overlayWS.connect((msg) => {
  if (msg.type === 'Chat') addMessage(msg.payload);
});