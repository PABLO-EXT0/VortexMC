// The Home hero: one glass panel over the app's static backdrop. The player in the middle with the name tag above the head,
// the big Launch control directly beneath, the quick row under that. Everything optional is switched by `prefs` (heroPrefs),
// and the whole hero follows the game: it dims while preparing and settles while running. Nothing here repaints per frame
// except the player model itself.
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
import { mountStage } from '../../hero/stage.js';
import { playSound } from '../../hero/sound.js';
import { launchSplit } from './launch.js';
import { quickRow } from './quick.js';
import { statusPanel } from './status_panel.js';
import { prepareScene } from './scene_data.js';
import { t as tr } from '../../i18n.js';

const PICK_KEY = 'vx.hero.instance';
const savedPick = () => { try { return localStorage.getItem(PICK_KEY); } catch { return null; } };
const savePick = (id) => { try { localStorage.setItem(PICK_KEY, id); } catch { /* storage can be unavailable */ } };
const activeAccount = () => { const a = store.get().accounts; return a.accounts.find((x) => x.id === a.active) ?? null; };
const MINUTE = 60;
const SKIN_KEYS = ['skin_source', 'skin_file', 'skin_variant', 'cape_file', 'flat_file', 'track_outside'];

export const startInstance = (instances) => instances.find((i) => i.id === savedPick()) ?? instances.find((i) => i.last_played) ?? instances[0] ?? null;

// "played yesterday · 2 h" for a played instance; a session under a minute never reads "not played yet" next to it.
export function playedLine(i) {
  if (!i.last_played) return tr('home_scene.not_played_yet');
  const when = formatWhen(i.last_played, { lower: true });
  return i.playtime_s >= MINUTE ? tr('home.played_recently', { when, played: formatPlaytime(i.playtime_s) }) : tr('home_scene.played_when', { when });
}

export function heroScene({ instances, prefs, data }) {
  let current = data.instance;
  let data_ = data;
  let stage = null; let status = null; let launcher = null;
  const sound = (name) => { if (prefs.sound) playSound(name, prefs.volume); };

  const dim = h('div', { class: 'scene-dim', 'aria-hidden': 'true' });
  const head = h('div', { class: 'scene-head' });
  const launchHost = h('div', { class: 'scene-launch' });
  const body = h('div', { class: 'scene-body' }, head, launchHost);
  const el = h('section', { class: 'scene glass', 'aria-labelledby': 'scene-title', dataset: { phase: 'idle', skin: prefs.skin } }, dim, body);
  const applyData = (d) => { data_ = d; el.dataset.loader = d.look.key; };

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
    if (next && current.id === instance.id) applyData(next);
  }

  // A layout's own control (Crit's rail) can pick the instance without Home being drawn again, which would rebuild the player.
  el.addEventListener('vx-pick', (e) => { const i = instances.find((x) => x.id === e.detail); if (i) select(i); });

  const activity = watchActivity(el, () => {}, (seen) => stage?.state.setActive(seen));
  function mountFigure() {
    const account = activeAccount() ?? { name: tr('common.player'), id: '' };
    stage = mountStage({ account, accent: data_.accent, mode: prefs.skin, ui: currentUi() });
    body.insertBefore(stage.el, launchHost);
    stage.state.setActive(activity.active);
  }
  if (prefs.skin !== 'off') mountFigure();
  applyData(data);
  drawInfo();
  // A setting changed the skin while Home is open: redraw the figure in place.
  const skinKey = (st) => { const u = st.config.ui; return SKIN_KEYS.map((k) => u[k]).join('|'); };
  const offSkin = store.select(skinKey, () => { if (stage) { const old = stage; mountFigure(); old.dispose(); old.el.remove(); } });
  const PHASES = { preparing: 'preparing', running: 'running', crashed: 'failed' };
  const phaseOf = () => PHASES[current ? store.get().games[current.id]?.state : ''] ?? 'idle';
  const offGames = store.select((s) => s.games, () => { el.dataset.phase = phaseOf(); });
  el.dataset.phase = phaseOf();

  return {
    el,
    /** The pieces a layout may place elsewhere (pages/home/compose.js): moving a node keeps its listeners. */
    parts: { head, launch: launchHost, body },
    current: () => current,
    focusLaunch: () => launcher?.play.focus({ preventScroll: true, focusVisible: false }),   // Enter launches; no ring for a mouse user (Chromium honours it, WebKit ignores it)
    stop() {
      offGames(); offSkin(); activity.stop();
      stage?.dispose(); launcher?.stop(); status?.stop();
    },
  };
}
