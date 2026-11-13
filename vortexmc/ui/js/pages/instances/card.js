// An instance on the Instances page. One element for grid and list: the view changes in css, so moving between them is a
// FLIP of the same nodes. The status, progress and clock change in place; the page calls draw() when something moved.
import { api } from '../../api.js';
import { store } from '../../store.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { badge, iconButton, progressBar, setProgress } from '../../components/ui.js';
import { contextMenu, menuButton } from '../../components/menu.js';
import { channelBadge } from '../../components/channel.js';
import { formatNumber } from '../../components/format.js';
import { instanceLabel, playButton } from '../../components/play.js';
import { instanceStatus, runningFor, statusBadge } from '../../components/instance_status.js';
import { loaderName } from '../../components/loaderpicker.js';
import { removeInstance } from '../../components/removal.js';
import { instanceGlyph, pickInstanceIcon, renameInstance } from '../../components/instance_icon.js';
import { skyline } from '../../components/skyline.js';
import { toast } from '../../components/toast.js';
import { liveGlow, sharedTransition, swapContent, tilt } from '../../motion.js';
import { t } from '../../i18n.js';

export function formatPlaytime(seconds) {
  const m = Math.floor((seconds || 0) / 60);
  if (m < 1) return t('instances.not_played_yet');
  return m < 60 ? t('instances.minutes_played', { minutes: formatNumber(m) }) : t('instances.hours_played', { hours: formatNumber(m / 60, { minimumFractionDigits: 1, maximumFractionDigits: 1 }) });
}

export const instanceHash = (id, tab) => `#/instance?id=${encodeURIComponent(id)}${tab ? `&tab=${tab}` : ''}`;

// What kind of instance this is: a quiet word, never a color of its own.
function typeMark(i) {
  if (i.type === 'horizon') return channelBadge(i.horizon_channel);
  return badge(i.fast ? t('instance_card.fast') : i.loader ? loaderName(i.loader) : t('instance_card.vanilla'));
}

// A rename or a new icon changes what every list shows: the page draws itself again from the saved data.
const again = () => window.dispatchEvent(new HashChangeEvent('hashchange'));

export function instanceActions(i, { onRemoved } = {}) {
  const fail = (e) => toast.error(e.message);
  return [
    { label: t('home_side.open_instance'), icon: 'box', onSelect: () => { location.hash = instanceHash(i.id); } },
    { label: t('instance_icon.rename'), icon: 'pencil', onSelect: async () => { if (await renameInstance(i)) again(); } },
    { label: t('instance_icon.change_icon'), icon: 'image', onSelect: async () => { if (await pickInstanceIcon(i)) again(); } },
    { label: t('home_status_panel.show_console'), icon: 'terminal', onSelect: () => { location.hash = instanceHash(i.id, 'console'); } },
    { label: t('instance.add_content'), icon: 'compass', onSelect: () => { location.hash = `#/discover?instance=${encodeURIComponent(i.id)}`; } },
    { label: t('instance.open_folder'), icon: 'folder', onSelect: () => api.open_instance_folder(i.id).catch(fail) },
    { separator: true },
    { label: t('common.delete'), icon: 'trash-2', danger: true, onSelect: async () => { if (await removeInstance(i, () => { location.hash = instanceHash(i.id); })) onRemoved?.(i); } },
  ];
}

// The skyline travels to the instance page. It waits for the page to be in place, at most a moment.
function openShared(sky, hash) {
  return sharedTransition(sky, () => new Promise((resolve) => {
    const seen = new MutationObserver(() => { if (document.querySelector('[data-shared]')) done(); });
    const done = () => { seen.disconnect(); clearTimeout(limit); resolve(); };
    const limit = setTimeout(done, 300);
    seen.observe(document.getElementById('view') ?? document.body, { childList: true, subtree: true });
    location.hash = hash;
  }));
}

// twin: another instance has the same name, so the short id tells them apart.
export function instanceCard(i, { twin = false, onRemoved } = {}) {
  const sky = skyline(i.id, { className: 'inst-sky' });
  const chip = h('span', { class: 'inst-chip' });
  const meta = h('span', { class: 'inst-meta tnum' });
  const bar = progressBar(null);
  bar.classList.add('inst-progress');
  bar.hidden = true;
  const sub = [instanceLabel(i), twin ? `#${i.id.slice(-6)}` : ''].filter(Boolean).join(' · ');
  const more = iconButton({ icon: 'ellipsis', label: t('home_side.more_for_name', { name: i.name }), size: 'sm', class: 'btn btn-icon btn-ghost btn-sm inst-more' });
  menuButton(more, () => instanceActions(i, { onRemoved }), { label: t('home_side.more_for_name', { name: i.name }), align: 'end', search: false });
  const link = h('a', { class: 'instance-link', href: instanceHash(i.id), onclick: (e) => {
    if (e.ctrlKey || e.metaKey || e.shiftKey || e.button) return;
    e.preventDefault();
    openShared(sky, instanceHash(i.id));
  } }, h('h3', { title: i.name }, i.icon ? h('span', { class: 'inst-glyph' }, instanceGlyph(i, 18)) : null, i.name), h('p', { class: 'dim instance-sub' }, sub));
  const el = tilt(h('article', { class: 'card instance-card', dataset: { flip: i.id, status: 'ready', prefetch: JSON.stringify({ kind: 'instance', ref: { id: i.id } }) } },
    sky, h('div', { class: 'inst-top' }, link, more),
    h('div', { class: 'inst-foot' }, h('div', { class: 'inst-state' }, chip, typeMark(i), meta), playButton(i, { primary: true })), bar));
  contextMenu(el, () => instanceActions(i, { onRemoved }), { label: t('home_side.more_for_name', { name: i.name }) });

  let drawn = '';
  let glow = null;
  function draw() {
    const s = instanceStatus(i);
    const line = s.id === 'preparing' ? s.step : s.id === 'running' && s.started ? runningFor(s.started) : formatPlaytime(i.playtime_s);
    const running = s.id === 'running';
    const busy = s.id === 'preparing' || s.id === 'updating';
    if (busy) setProgress(bar, s.progress);
    if (meta.textContent !== line) meta.textContent = line;
    if (drawn === s.id) return;
    const first = !drawn;
    drawn = s.id;
    el.dataset.status = s.id;
    bar.hidden = !busy;
    if (first) chip.replaceChildren(statusBadge(s)); else swapContent(chip, statusBadge(s));   // the label rises in when the state changes
    if (running && !glow) { glow = liveGlow(); el.append(glow); } else if (!running && glow) { glow.remove(); glow = null; }
  }
  draw();
  return { el, draw, running: () => store.get().games[i.id]?.state === 'running' };
}
