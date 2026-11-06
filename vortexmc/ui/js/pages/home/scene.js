// The Home hero: one column. The panorama behind, the player in the middle with the name tag above the head, the big Launch
// control directly beneath, the quick row under that. Everything optional is switched by `prefs` (heroPrefs), and the whole
// hero follows the game: it dims while preparing and settles while running.
import { store } from '../../store.js';
import { currentUi } from '../../theme.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { instanceLabel } from '../../components/play.js';
import { healthBadge } from '../../components/health.js';
import { formatWhen } from '../../components/format.js';
import { formatPlaytime } from '../instances.js';
import { importFromFile, newInstanceDialog } from '../instances/lazy.js';
import { watchActivity } from '../../hero/activity.js';
import { createParticles } from '../../hero/particles.js';
import { createParallax } from '../../hero/parallax.js';
import { mountStage } from '../../hero/stage.js';
import { applyControls, mountPanorama } from '../../hero/panorama/index.js';
import { playSound } from '../../hero/sound.js';
import { launchSplit } from './launch.js';
import { quickRow } from './quick.js';
import { statusPanel } from './status_panel.js';
import { prepareScene } from './scene_data.js';
import { t as tr } from '../../i18n.js';

const PICK_KEY = 'vx.hero.instance';
const CYCLE_MS = 9000;
const savedPick = () => { try { return localStorage.getItem(PICK_KEY); } catch { return null; } };
const savePick = (id) => { try { localStorage.setItem(PICK_KEY, id); } catch { /* storage can be unavailable */ } };
const activeAccount = () => { const a = store.get().accounts; return a.accounts.find((x) => x.id === a.active) ?? null; };
const MINUTE = 60;
const PANO_KEYS = ['backdrop', 'pano_id', 'pano_game', 'pano_time', 'pano_blur', 'pano_dim', 'pano_saturation', 'pano_tint', 'pano_speed', 'pano_parallax', 'pano_vignette', 'pano_scrim'];
const SKIN_KEYS = ['skin_source', 'skin_file', 'skin_variant', 'cape_file', 'flat_file', 'track_outside'];

export const startInstance = (instances) => instances.find((i) => i.id === savedPick()) ?? instances.find((i) => i.last_played) ?? instances[0] ?? null;

// "played yesterday · 2 h" for a played instance; a session under a minute never reads "not played yet" next to it.
export function playedLine(i) {
  if (!i.last_played) return tr('home_scene.not_played_yet');
  const when = formatWhen(i.last_played, { lower: true });
  return i.playtime_s >= MINUTE ? tr('home.played_recently', { when, played: formatPlaytime(i.playtime_s) }) : tr('home_scene.played_when', { when });
}

function setAccent(el, hex) {
  el.style.setProperty('--accent', hex);
  el.style.setProperty('--on-accent', window.__vxTheme.contrast(hex));
}

export function heroScene({ instances, prefs, data }) {
  let current = data.instance;
  let imgIndex = 0;
  let data_ = data;
  let cycleTimer = 0; let stage = null; let status = null; let launcher = null; let particles = null; let parallax = null; let pano = null; let token = 0;
  const sound = (name) => { if (prefs.sound) playSound(name, prefs.volume); };

  const tintEl = h('div', { class: 'scene-tint' });
  const zoom = h('div', { class: 'scene-zoom' });
  const clip = h('div', { class: 'scene-clip', 'aria-hidden': 'true' }, zoom, tintEl, h('div', { class: 'scene-vignette' }), h('div', { class: 'scene-shade' }), h('div', { class: 'scene-dim' }));
  const head = h('div', { class: 'scene-head' });
  const launchHost = h('div', { class: 'scene-launch' });
  const body = h('div', { class: 'scene-body' }, head, launchHost);
  const el = h('section', { class: 'scene accent-scope', 'aria-labelledby': 'scene-title', dataset: { backdrop: data.backdrop.kind, phase: 'idle', skin: prefs.skin } }, clip, body);

  function applyPanorama(d) {
    const mine = ++token;
    const ui = currentUi();
    applyControls(el, ui);
    const next = mountPanorama({ source: d.pano, time: d.time, seed: d.seed, rotate: prefs.rotate, speed: ui.pano_speed });
    zoom.append(next.el);
    next.ready().catch(() => {}).then(() => {
      if (mine !== token) { next.dispose(); return; }
      pano?.dispose();
      pano = next;
      pano.setActive(activity.active);
      parallax?.dispose();
      const layers = [...pano.layers.map((node) => ({ el: node, depth: layerDepth(node) })), ...(stage ? [{ el: stage.el, depth: 6 }] : [])];
      parallax = prefs.parallax ? createParallax(el, layers, ui.pano_parallax / 50) : null;
      parallax?.setActive(activity.active);
    });
    imgIndex = 0;
  }
  const layerDepth = (node) => (node.classList.contains('pano-near') ? 18 : node.classList.contains('pano-mid') ? 11 : 6);

  const applyData = (d) => {
    data_ = d; el.dataset.backdrop = d.backdrop.kind; el.dataset.kind = d.look.particles; el.dataset.loader = d.look.key;
    setAccent(el, d.accent);
    if (prefs.accentApp) window.__vxTheme.apply({ accent: d.accent });
    applyPanorama(d);
  };

  function drawInfo() {
    launcher?.stop(); status?.stop(); launcher = null; status = null;
    if (!current) {
      head.replaceChildren(h('h2', { class: 'scene-title', id: 'scene-title' }, tr('home_plain.make_your_first_instance')), h('p', { class: 'scene-meta' }, tr('home_plain.pick_a_minecraft_version_press_play')));
      launchHost.replaceChildren(h('div', { class: 'scene-first' },
        h('button', { class: 'btn btn-primary btn-lg', type: 'button', onclick: () => newInstanceDialog() }, icon('plus'), tr('common.new_instance')),
        h('button', { class: 'btn btn-lg', type: 'button', onclick: () => importFromFile() }, icon('package'), tr('home_plain.import_modpack'))));
      return;
    }
    launcher = launchSplit({ instances, current, onSound: sound, onPick: (i) => select(i) });
    status = statusPanel(current, { onSound: sound, onProgress: (phase, p, text) => launcher?.setProgress(phase, p, text) });
    head.replaceChildren(
      h('div', { class: 't-eyebrow' }, current.last_played ? tr('home_scene.continue_playing') : tr('common.ready_to_play')),
      h('h2', { class: 'scene-title', id: 'scene-title' }, h('a', { class: 'scene-name', href: `#/instance?id=${encodeURIComponent(current.id)}` }, current.name)),
      h('p', { class: 'scene-meta' }, `${instanceLabel(current)} · ${playedLine(current)}`), healthBadge(current));
    launchHost.replaceChildren(launcher.el, status.el, quickRow(instances, { current, onPick: (i) => select(i), onSound: sound }));
  }
  async function select(instance) {
    if (instance.id === current?.id) return;
    current = instance; savePick(instance.id);
    drawInfo();
    const next = await prepareScene(instance, prefs, currentUi(), activeAccount()).catch(() => null);
    if (next && current.id === instance.id) { applyData(next); restartParticles(); }
  }

  function restartParticles() {
    particles?.dispose(); particles?.el.remove(); particles = null;
    if (!prefs.particles) return;
    const dark = data_.pano.kind === 'scene' && (data_.time === 'night' || data_.time === 'dusk');
    particles = createParticles({ scene: el, kind: dark ? 'fireflies' : data_.look.particles });
    clip.insertBefore(particles.el, clip.querySelector('.scene-vignette'));
    particles.setActive(activity.active);
  }
  const activity = watchActivity(el, (on) => { particles?.setActive(on); parallax?.setActive(on); pano?.setActive(on); if (on) startCycle(); else stopCycle(); },
    (seen) => stage?.state.setActive(seen));
  function startCycle() {
    stopCycle();
    if (prefs.cycle && data_.backdrop.urls.length > 1) cycleTimer = setInterval(() => { imgIndex = (imgIndex + 1) % data_.backdrop.urls.length; pano?.el.querySelector('.pano-still')?.style.setProperty('background-image', `url("${data_.backdrop.urls[imgIndex]}")`); }, CYCLE_MS);
  }
  function stopCycle() { clearInterval(cycleTimer); cycleTimer = 0; }

  function mountFigure() {
    const account = activeAccount() ?? { name: tr('common.player'), id: '' };
    stage = mountStage({ account, accent: data_.accent, mode: prefs.skin, ui: currentUi() });
    body.insertBefore(stage.el, launchHost);
    stage.state.setActive(activity.active);
  }
  if (prefs.skin !== 'off') mountFigure();
  applyData(data);
  drawInfo();
  restartParticles();
  startCycle();
  // A preset or a setting changed the look while Home is open: redraw the backdrop and the figure in place.
  const lookKey = (st) => { const u = st.config.ui; return PANO_KEYS.map((k) => u[k]).join('|'); };
  const skinKey = (st) => { const u = st.config.ui; return SKIN_KEYS.map((k) => u[k]).join('|'); };
  const offLook = store.select(lookKey, () => { prepareScene(current, prefs, currentUi(), activeAccount()).then((d) => { applyData(d); restartParticles(); }, () => {}); });
  const offSkin = store.select(skinKey, () => { if (stage) { const old = stage; mountFigure(); old.dispose(); old.el.remove(); } });
  const PHASES = { preparing: 'preparing', running: 'running', crashed: 'failed' };
  const phaseOf = () => PHASES[current ? store.get().games[current.id]?.state : ''] ?? 'idle';
  const offGames = store.select((s) => s.games, () => { el.dataset.phase = phaseOf(); });
  el.dataset.phase = phaseOf();

  return {
    el,
    current: () => current,
    focusLaunch: () => launcher?.play.focus({ preventScroll: true, focusVisible: false }),   // Enter launches; no ring for a mouse user (Chromium honours it, WebKit ignores it)
    stop() {
      token += 1; offGames(); offLook(); offSkin(); stopCycle(); activity.stop();
      particles?.dispose(); parallax?.dispose(); pano?.dispose(); stage?.dispose(); launcher?.stop(); status?.stop();
      if (prefs.accentApp) window.__vxTheme.apply({ accent: currentUi().accent });
    },
  };
}
