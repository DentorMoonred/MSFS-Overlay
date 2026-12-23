const SHOW_MS = 10000;         // Keep the donation visible for 10 seconds
const FADE_MS = 600;
const MAX_TEXT_LEN = 300;

const container = document.getElementById('donations');

function escapeHtml(s) {
  return s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')
          .replace(/"/g, '&quot;').replace(/'/g, '&#39;');
}

function addDonation(msg) {
  if (!msg.is_superchat) return;

  const el = document.createElement('div');
  el.className = 'donation';

  let text = msg.text || '';
  if (text.length > MAX_TEXT_LEN) text = text.slice(0, MAX_TEXT_LEN) + '…';

  el.innerHTML = `
    <div class="donation-header">
      <span class="donation-amount">${escapeHtml(msg.amount || '?')}</span>
      <span class="donation-author">${escapeHtml(msg.author || '?')}</span>
    </div>
    <div class="donation-text">${escapeHtml(text)}</div>
  `;

  container.appendChild(el);

  setTimeout(() => {
    el.classList.add('fading');
    setTimeout(() => el.remove(), FADE_MS);
  }, SHOW_MS);
}

window.overlayWS.connect((msg) => {
  if (msg.type === 'Chat') addDonation(msg.payload);
});