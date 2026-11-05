// The immersive Home hero: backdrop, parallax layers, particles, the player model, the Launch control and the
// launch sequence. Everything optional is switched by `prefs` (heroPrefs): Lite or a switch removes that layer.
import { store } from '../../store.js';
import { currentUi } from '../../theme.js';
import { h } from '../../components/dom.js';
import { instanceLabel } from '../../components/play.js';
import { healthBadge } from '../../components/health.js';
import { formatWhen } from '../../components/format.js';
import { formatPlaytime } from '../instances.js';
import { watchActivity } from '../../hero/activity.js';
import { createParticles } from '../../hero/particles.js';
import { createParallax } from '../../hero/parallax.js';
import { mountStage } from '../../hero/stage.js';
import { playSound } from '../../hero/sound.js';
import { tintFor } from '../../hero/scene.js';
import { launchSplit } from './launch.js';
import { quickRow } from './quick.js';
import { statusPanel } from './status_panel.js';
import { prepareScene } from './scene_data.js';
import { t as tr } from '../../i18n.js';

const PICK_KEY = 'vx.hero.instance';
const CYCLE_MS = 9000;
const savedPick = () => { try { return localStorage.getItem(PICK_KEY); } catch { return null; } };
const savePick = (id) => { try { localStorage.setItem(PICK_KEY, id); } catch { /* storage can be unavailable */ } };

export const startInstance = (instances) => instances.find((i) => i.id === savedPick()) ?? instances.find((i) => i.last_played) ?? instances[0];

function setAccent(el, hex) {
  el.style.setProperty('--accent', hex);
  el.style.setProperty('--accent-contrast', window.__vxTheme.contrast(hex));
}

export function heroScene({ instances, prefs, data }) {
  let current = data.instance;
  let data_ = data;
  let imgIndex = 0;
  let cycleTimer = 0; let tintTimer = 0; let stage = null; let status = null; let launcher = null; let particles = null; let parallax = null;
  const sound = (name) => { if (prefs.sound) playSound(name, prefs.volume); };

  const layerA = h('div', { class: 'scene-layer scene-pic' });
  const layerB = h('div', { class: 'scene-layer scene-pic' });
  const far = h('div', { class: 'scene-layer scene-far' });
  const near = h('div', { class: 'scene-layer scene-near' });
  const tintEl = h('div', { class: 'scene-tint' });
  const picWrap = h('div', { class: 'scene-layer scene-picwrap' }, layerA, layerB);
  const zoom = h('div', { class: 'scene-zoom' }, picWrap, far, near, tintEl);
  const clip = h('div', { class: 'scene-clip', 'aria-hidden': 'true' }, zoom, h('div', { class: 'scene-shade' }), h('div', { class: 'scene-dim' }));
  const info = h('div', { class: 'scene-info' });
  const body = h('div', { class: 'scene-body' }, info);
  const el = h('section', { class: 'scene accent-scope', 'aria-labelledby': 'scene-title', dataset: { backdrop: data.backdrop.kind, phase: 'idle', skin: prefs.skin } }, clip, body);

  // --- picture: two stacked layers, the next one fades in over the last ---
  let front = layerA;
  function showPicture(url) {
    if (!url) { layerA.classList.remove('is-on'); layerB.classList.remove('is-on'); return; }
    const next = front === layerA ? layerB : layerA;
    next.style.backgroundImage = `url("${url}")`;
    next.classList.add('is-on'); front.classList.remove('is-on');
    front = next;
  }
  const applyData = (d) => {
    data_ = d; el.dataset.backdrop = d.backdrop.kind; el.dataset.kind = d.look.particles; el.dataset.loader = d.look.key;
    setAccent(el, d.accent);
    if (prefs.accentApp) window.__vxTheme.apply({ accent: d.accent });
    imgIndex = 0; showPicture(d.backdrop.urls[0]);
  };

  // --- info column ---
  function drawInfo() {
    const played = Boolean(current.last_played);
    launcher?.stop(); status?.stop();
    launcher = launchSplit({ instances, current, onSound: sound, onPick: (i) => select(i) });
    status = statusPanel(current, { onSound: sound });
    info.replaceChildren(
      h('div', { class: 't-eyebrow' }, played ? tr('home_scene.continue_playing') : tr('common.ready_to_play')),
      h('h2', { class: 'scene-title', id: 'scene-title' }, h('a', { class: 'scene-name', href: `#/instance?id=${encodeURIComponent(current.id)}` }, current.name)),
      h('p', { class: 'scene-meta' }, `${instanceLabel(current)} · ${played ? tr('home.played_recently', { when: formatWhen(current.last_played, { lower: true }), played: formatPlaytime(current.playtime_s) }) : tr('home_scene.not_played_yet')}`),
      h('div', { class: 'scene-actions' }, launcher.el, healthBadge(current)),
      status.el,
      quickRow(instances, { onPick: (i) => select(i), onSound: sound }));
  }
  async function select(instance) {
    if (instance.id === current.id) return;
    current = instance; savePick(instance.id);
    drawInfo();
    const next = await prepareScene(instance, prefs, currentUi(), store.get().accounts.accounts.find((a) => a.id === store.get().accounts.active)).catch(() => null);
    if (next && current.id === instance.id) { applyData(next); restartParticles(); }
  }

  // --- optional layers ---
  function restartParticles() {
    particles?.dispose(); particles?.el.remove(); particles = null;
    if (!prefs.particles) return;
    particles = createParticles({ scene: el, kind: data_.look.particles });
    clip.insertBefore(particles.el, clip.querySelector('.scene-shade'));
    particles.setActive(activity.active);
  }
  const activity = watchActivity(el, (on) => { particles?.setActive(on); parallax?.setActive(on); stage?.state.setActive(on); if (on) startTimers(); else stopTimers(); });
  function startTimers() {
    stopTimers();
    if (prefs.cycle && data_.backdrop.urls.length > 1) cycleTimer = setInterval(() => { imgIndex = (imgIndex + 1) % data_.backdrop.urls.length; showPicture(data_.backdrop.urls[imgIndex]); }, CYCLE_MS);
    if (prefs.tint) { const t = () => { el.dataset.tint = tintFor(new Date().getHours()); }; t(); tintTimer = setInterval(t, 600000); }
  }
  function stopTimers() { clearInterval(cycleTimer); clearInterval(tintTimer); cycleTimer = tintTimer = 0; }

  applyData(data);
  if (prefs.tint) el.dataset.tint = tintFor(new Date().getHours());
  drawInfo();
  restartParticles();
  if (prefs.skin !== 'off') {
    const account = store.get().accounts.accounts.find((a) => a.id === store.get().accounts.active) ?? { name: tr('common.player'), id: '' };
    stage = mountStage({ account, accent: data.accent, mode: prefs.skin, scene: el });
    body.append(stage.el);
    stage.state.setActive(activity.active);
  }
  if (prefs.parallax) parallax = createParallax(el, [{ el: picWrap, depth: 6 }, { el: far, depth: 10 }, { el: near, depth: 18 }, ...(stage ? [{ el: stage.el, depth: 8 }] : [])]);
  startTimers();
  // The whole scene follows the game: it zooms and dims while preparing, settles while running.
  const PHASES = { preparing: 'preparing', running: 'running', crashed: 'failed' };
  const offGames = store.select((s) => s.games, () => { el.dataset.phase = PHASES[store.get().games[current.id]?.state] ?? 'idle'; });
  el.dataset.phase = PHASES[store.get().games[current.id]?.state] ?? 'idle';

  return {
    el,
    current: () => current,
    focusLaunch: () => launcher?.play.focus({ preventScroll: true }),
    stop() {
      offGames(); stopTimers(); activity.stop();
      particles?.dispose(); parallax?.dispose(); stage?.dispose(); launcher?.stop(); status?.stop();
      if (prefs.accentApp) window.__vxTheme.apply({ accent: currentUi().accent });
    },
  };
}
