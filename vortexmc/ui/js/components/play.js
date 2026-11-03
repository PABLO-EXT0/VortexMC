// Game state shared by every page: the play/stop button and launch errors.
import { api, on } from '../api.js';
import { store } from '../store.js';
import { h } from './dom.js';
import { icon } from './icons.js';
import { loaderName } from './loaderpicker.js';
import { toast } from './toast.js';

const ACTIVE = new Set(['preparing', 'running']);

export const gameState = (instance) => store.get().games[instance.id]?.state ?? instance.state ?? 'idle';
export const isActive = (state) => ACTIVE.has(state);
export const STATE_LABEL = { idle: 'Ready', preparing: 'Preparing', running: 'Running', stopped: 'Stopped', crashed: 'Crashed' };

// The line under an instance's name.
export function instanceLabel(i) {
  if (i.type === 'horizon') return `Horizon · Minecraft ${i.mc_version}`;
  return i.loader ? `${loaderName(i.loader)} ${i.loader_version} · Minecraft ${i.mc_version}` : `Minecraft ${i.mc_version}`;
}

export function initGames() {
  on('game', (g) => {
    const prev = store.get().games[g.instance_id]?.state;
    store.set((s) => ({ games: { ...s.games, [g.instance_id]: g } }));
    if (g.state === 'crashed' && prev !== 'crashed') toast.error('The game stopped with an error. Check the console.');
  });
}

export async function launch(id) {
  try {
    await api.launch_instance(id);
  } catch (e) {
    toast.error(e.message);
    if (['no_account', 'owner_required', 'sign_in_expired'].includes(e.code)) location.hash = '#/accounts';
    if (e.code === 'horizon_setup') location.hash = '#/horizon';
  }
}

// Keeps itself in step with the game until the button leaves the page.
export function playButton(instance, { primary = true } = {}) {
  const btn = h('button', { class: 'btn', type: 'button' });
  const draw = () => {
    if (!btn.isConnected && btn.dataset.drawn) { off(); return; }
    btn.dataset.drawn = '1';
    const active = isActive(gameState(instance));
    btn.className = `btn ${active ? '' : primary ? 'btn-primary' : ''}`.trim();
    btn.replaceChildren(icon(active ? 'stop' : 'play'), active ? 'Stop' : 'Play');
    btn.setAttribute('aria-label', `${active ? 'Stop' : 'Play'} ${instance.name}`);
  };
  btn.addEventListener('click', (e) => {
    e.preventDefault();
    e.stopPropagation();
    if (isActive(gameState(instance))) api.stop_instance(instance.id).catch((err) => toast.error(err.message));
    else launch(instance.id);
  });
  const off = store.select((s) => s.games[instance.id]?.state, draw);
  draw();
  return btn;
}
