// A player's face, drawn from their skin; a lettered tile for accounts with no skin.
import { api } from '../api.js';
import { h } from './dom.js';

const heads = new Map();   // skin url -> Promise<HTMLImageElement|null>

export function loadImage(base64) {
  return new Promise((resolve) => {
    const img = new Image();
    img.onload = () => resolve(img);
    img.onerror = () => resolve(null);
    img.src = `data:image/png;base64,${base64}`;
  });
}

const fetchSkin = (account) => api.get_account_skin(account.id).then((s) => (s?.data ? loadImage(s.data) : null), () => null);

export function playerHead(account, size = 32) {
  const canvas = h('canvas', { class: 'player-head', width: 8, height: 8, style: { width: `${size}px`, height: `${size}px` }, 'aria-hidden': 'true' });
  const tile = h('span', { class: 'player-head player-head-tile', style: { width: `${size}px`, height: `${size}px` }, 'aria-hidden': 'true' }, account.name.slice(0, 1).toUpperCase());
  if (!account.skin_url) return tile;
  if (!heads.has(account.skin_url)) heads.set(account.skin_url, fetchSkin(account));
  const box = h('span', { class: 'player-head-box' }, tile);
  heads.get(account.skin_url).then((img) => {
    if (!img) return;
    const g = canvas.getContext('2d');
    g.imageSmoothingEnabled = false;
    g.drawImage(img, 8, 8, 8, 8, 0, 0, 8, 8);
    g.drawImage(img, 40, 8, 8, 8, 0, 0, 8, 8);
    box.replaceChildren(canvas);
  });
  return box;
}
