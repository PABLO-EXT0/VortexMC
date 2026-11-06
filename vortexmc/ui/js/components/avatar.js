// Avatar: the player's face drawn from their skin, pixel-crisp, with an optional status dot and ring. A profile with
// no skin gets the face of our own default skin (hero/skin_default.js, the same one Home shows), never a stock picture.
// size: 24 | 32 | 40 | 56.
import { h } from './dom.js';
import { playerHead } from './skinhead.js';
import { drawDefaultSkin } from '../hero/skin_default.js';
import { t } from '../i18n.js';

const STATUS = { online: 'avatar.online', busy: 'avatar.playing', error: 'avatar.signed_out', offline: 'avatar.offline' };

function defaultFace(account, size) {
  const canvas = h('canvas', { class: 'player-head', width: 8, height: 8, style: { width: `${size}px`, height: `${size}px` }, 'aria-hidden': 'true' });
  try {
    const skin = drawDefaultSkin(account.name, getComputedStyle(document.documentElement).getPropertyValue('--accent').trim());
    const g = canvas.getContext('2d');
    g.imageSmoothingEnabled = false;
    g.drawImage(skin, 8, 8, 8, 8, 0, 0, 8, 8);
    g.drawImage(skin, 40, 8, 8, 8, 0, 0, 8, 8);
    return canvas;
  } catch { return playerHead(account, size); }   // no canvas: the lettered tile
}

export function avatar(account, { size = 40, status = null, ring = false } = {}) {
  return h('span', { class: `avatar${size === 40 ? '' : ` avatar-${size}`}${ring ? ' is-ring' : ''}` },
    h('span', { class: 'avatar-face' }, account.skin_url ? playerHead(account, size) : defaultFace(account, size)),
    status ? h('span', { class: `avatar-dot is-${status}`, role: 'img', 'aria-label': t(STATUS[status] ?? STATUS.offline) }) : null);
}
