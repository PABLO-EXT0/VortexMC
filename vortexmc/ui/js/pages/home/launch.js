// The big Launch control, centered under the figure: Launch (the shared play button, so Preparing/Stop/crash behave the same
// everywhere) plus a split that names the instance. Its menu switches instance, picks the launch profile and starts straight
// into a world or server. While a launch runs the control morphs into a progress state with the real step text.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { openMenu } from '../../components/menu.js';
import { instanceLabel, launch, playButton } from '../../components/play.js';
import { toast } from '../../components/toast.js';
import { quickPlayOk } from './quickplay.js';
import { t } from '../../i18n.js';

const QUICK_MAX = 6;
const horizonBadge = () => h('span', { class: 'badge badge-accent' }, t('common.horizon'));

export function launchSplit({ instances, current, onPick, onSound }) {
  const play = playButton(current, { idleLabel: t('home_launch.launch') });
  play.classList.add('launch-main');
  const nameRow = h('span', { class: 'launch-pick-name' }, h('span', { class: 'launch-pick-title' }, current.name), current.type === 'horizon' ? horizonBadge() : null);
  const pick = h('button', { class: 'launch-pick', type: 'button', 'aria-haspopup': 'menu', 'aria-expanded': 'false', title: t('home_launch.change_instance_or_start_in_a') },
    h('span', { class: 'sr-only' }, t('home_launch.instance')), h('span', { class: 'launch-pick-glyph' }, icon('scroll-text')), h('span', { class: 'launch-pick-text' }, nameRow, h('span', { class: 'launch-pick-sub dim' }, instanceLabel(current))), icon('chevron-down'));
  const kind = current.type === 'horizon' ? t('common.horizon') : current.loader ? t('home_launch.kind_modded') : t('home_launch.kind_vanilla');
  const sub = h('span', { class: 'launch-sub', 'aria-hidden': 'true' }, [`${kind} ${current.mc_version}`, current.loader && current.type !== 'horizon' ? current.loader_version : null].filter(Boolean).join(' · '));
  const fill = h('span', { class: 'launch-fill', 'aria-hidden': 'true' });
  const stepText = h('span', { class: 'launch-step' });
  const meter = h('span', { class: 'launch-meter', 'aria-hidden': 'true' }, fill);
  const morph = h('span', { class: 'launch-morph' }, stepText, meter);
  const el = h('div', { class: 'launch', dataset: { phase: 'idle' } }, play, pick, morph, sub);
  let quick = null;      // {worlds, servers} for the current instance, fetched before the menu first opens
  let menu = null;

  async function loadQuick() {
    if (quick || !quickPlayOk(current.mc_version, current.type)) return;
    const [worlds, servers] = await Promise.all([api.list_worlds(current.id).catch(() => []), api.list_servers(current.id).catch(() => [])]);
    quick = { worlds: worlds.filter((w) => !w.damaged).slice(0, QUICK_MAX), servers: servers.slice(0, QUICK_MAX) };
    menu?.setItems?.(items());
  }
  const start = (q) => { onSound?.('launch'); launch(current.id, false, q); };
  const safe = () => { onSound?.('launch'); api.launch_safe_mode(current.id).catch((e) => toast.error(e.message)); };

  function items() {
    const rows = [{ group: t('common.instance') }, ...instances.map((i) => ({ label: i.name, meta: instanceLabel(i), radio: true, checked: i.id === current.id,
      badge: i.type === 'horizon' ? horizonBadge() : null, onSelect: () => { onSound?.('click'); onPick(i); } }))];
    rows.push({ group: t('home_launch.launch_profile') },
      { label: t('home_launch.normal_start'), radio: true, checked: true, onSelect: () => start(null) });
    if (current.type !== 'horizon') rows.push({ label: t('home_launch.safe_mode'), meta: t('home_launch.safe_mode_hint'), icon: 'shield-check', onSelect: safe });
    if (quickPlayOk(current.mc_version, current.type)) {
      rows.push({ group: t('home_launch.start_straight_into') });
      if (!quick) rows.push({ label: t('home_launch.looking_for_worlds_and_servers'), disabled: true });
      else if (!quick.worlds.length && !quick.servers.length) rows.push({ label: t('home_launch.no_worlds_or_saved_servers_in'), disabled: true });
      else {
        for (const w of quick.worlds) rows.push({ label: w.title, icon: 'globe', onSelect: () => start({ kind: 'world', folder: w.folder }) });
        for (const s of quick.servers) rows.push({ label: s.name || s.address, icon: 'server', onSelect: () => start({ kind: 'server', index: s.index }) });
      }
    }
    return rows;
  }

  const show = (keyboard) => {
    if (menu?.isOpen()) { menu.close('toggle'); return; }
    pick.setAttribute('aria-expanded', 'true');
    menu = openMenu({ anchor: pick, align: 'end', items: items(), search: false, keyboard, label: t('home_launch.instance'), className: 'launch-menu', minWidth: el.getBoundingClientRect().width,
      onClose: () => pick.setAttribute('aria-expanded', 'false') });
    loadQuick();
  };
  pick.addEventListener('click', (e) => show(e.detail === 0));
  pick.addEventListener('keydown', (e) => { if ((e.key === 'ArrowDown' || e.key === 'ArrowUp') && !menu?.isOpen()) { e.preventDefault(); show(true); } });
  return {
    el, play,
    // phase idle|preparing|running|failed; p 0..1 from the launch task, text is its real step.
    setProgress(phase, p = 0, text = '') {
      el.dataset.phase = phase;
      fill.style.transform = `scaleX(${Math.max(0.02, Math.min(1, p)).toFixed(3)})`;
      if (text) stepText.textContent = text;
    },
    stop() { menu?.close('close'); },
  };
}
