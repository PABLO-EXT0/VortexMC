// Game state shared by every page: the play/stop button and launch errors.
import { api, on } from '../api.js';
import { store } from '../store.js';
import { h } from './dom.js';
import { icon } from './icons.js';
import { loaderName } from './loaderpicker.js';
import { toast } from './toast.js';
import { SEV, launchAnywayDialog } from './health.js';
import { pulse, swapContent } from '../motion.js';
import { t } from '../i18n.js';

const ACTIVE = new Set(['preparing', 'running']);

export const gameState = (instance) => store.get().games[instance.id]?.state ?? instance.state ?? 'idle';
export const isActive = (state) => ACTIVE.has(state);
export const STATE_LABEL = { idle: t('play.ready'), preparing: t('play.preparing'), running: t('common.running'), stopped: t('play.stopped'), crashed: t('common.crashed') };

// The line under an instance's name.
export function instanceLabel(i) {
  if (i.type === 'horizon') return [t('play.horizon_minecraft_mc_version', { mc_version: i.mc_version }), i.horizon_subtitle].filter(Boolean).join(' · ');
  return i.loader ? t('play.loadername_loader_version_minecraft_mc_version', { loaderName: loaderName(i.loader), loader_version: i.loader_version, mc_version: i.mc_version }) : t('play.minecraft_mc_version', { mc_version: i.mc_version });
}

export function initGames() {
  on('game', (g) => {
    const prev = store.get().games[g.instance_id]?.state;
    store.set((s) => ({ games: { ...s.games, [g.instance_id]: g } }));
    if (g.state === 'crashed' && prev !== 'crashed') toast.error(t('play.the_game_stopped_with_an_error'));
  });
}

export async function launch(id, confirmed = false, quick = null) {
  try {
    const res = await (quick ? api.launch_instance(id, confirmed, quick) : api.launch_instance(id, confirmed));
    const s = res?.health;
    if (s?.worst === 'amber') toast.info(t('play.likely_problems', { count: s.counts.amber }));
  } catch (e) {
    if (e.code === 'launch_blocked') {
      const name = (await api.get_instance(id).catch(() => null))?.name ?? t('play.this_instance');
      if (await launchAnywayDialog({ ...e.details, instance_id: id }, name)) launch(id, true, quick);
      return;
    }
    toast.error(e.message);
    if (['no_account', 'owner_required', 'sign_in_expired'].includes(e.code)) location.hash = '#/accounts';
    if (e.code === 'horizon_setup') location.hash = '#/horizon';
  }
}

// Launch flow on one button: Play -> Preparing (a bar runs along the bottom edge, pressing it cancels) ->
// Stop. The label and icon swap in place (swapContent) and the width is fixed in css, so nothing jumps.
// A crash nudges the button sideways once. Keeps itself in step with the game until it leaves the page.
const PHASE = { preparing: 'preparing', running: 'running' };

export function playButton(instance, { primary = true, idleLabel = t('common.play') } = {}) {
  const btn = h('button', { class: 'btn btn-play', type: 'button' });
  let lastPhase = null;
  let lastState = null;
  let lastSev = '';
  let connected = false;
  const draw = () => {
    if (btn.isConnected) connected = true;
    else if (connected) { off(); offHealth(); return; }   // left the page. Until it first arrives the page may still be detached.
    const state = gameState(instance);
    const phase = PHASE[state] ?? 'idle';
    const active = isActive(state);
    btn.className = `btn btn-play ${active || !primary ? '' : 'btn-primary'}`.trim();
    btn.dataset.phase = phase;
    const label = phase === 'preparing' ? t('play.preparing') : active ? t('common.stop') : idleLabel;
    const sev = active ? '' : (store.get().health[instance.id]?.worst ?? '');
    btn.dataset.sev = sev;
    const kids = [icon(active ? 'square' : 'play'), h('span', {}, label), sev ? h('i', { class: 'sev-dot', title: SEV[sev].label }) : null];
    if (lastPhase === null || sev !== lastSev) btn.replaceChildren(...kids.filter(Boolean)); else if (phase !== lastPhase) swapContent(btn, ...kids.filter(Boolean));
    btn.setAttribute('aria-label', phase === 'preparing' ? t('play.cancel_launch_of_name', { name: instance.name }) : `${active ? t('common.stop') : idleLabel} ${instance.name}${sev ? `. ${SEV[sev].label}` : ''}`);
    if (state === 'crashed' && lastState !== null && lastState !== 'crashed') pulse(btn, 'nudge');
    lastPhase = phase;
    lastState = state;
    lastSev = sev;
    btn.dataset.drawn = '1';
  };
  btn.addEventListener('click', (e) => {
    e.preventDefault();
    e.stopPropagation();
    if (isActive(gameState(instance))) api.stop_instance(instance.id).catch((err) => toast.error(err.message));
    else launch(instance.id);
  });
  const off = store.select((s) => s.games[instance.id]?.state, draw);
  const offHealth = store.select((s) => s.health[instance.id]?.worst, draw);
  draw();
  return btn;
}
