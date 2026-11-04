// Performance card: memory (with a recommendation), JVM tuning presets, and the Fast mode mod list.
import { api } from '../../api.js';
import { store } from '../../store.js';
import { h } from '../../components/dom.js';
import { button, badge } from '../../components/ui.js';
import { radioGroup, slider } from '../../components/controls.js';
import { toast } from '../../components/toast.js';
import { gameState, isActive } from '../../components/play.js';
import { openFastDialog } from './fastmods.js';

const gb = (mb) => `${Math.round((mb / 1024) * 10) / 10} GB`;
const option = (title, hint, tag) => h('span', { class: 'perf-opt' }, h('span', { class: 'perf-opt-title' }, title, tag ?? null), h('span', { class: 'dim' }, hint));
const NONE = ['none', option('Version defaults', 'Whatever this Minecraft version ships with.')];

export function performanceCard(instance, { onChanged }) {
  let view = null;
  let busy = false;
  const body = h('div', { class: 'stack' }, h('div', { class: 'skeleton dialog-sk' }));
  const card = h('section', { class: 'card stack perf-card' },
    h('div', {}, h('h3', {}, 'Performance'), h('p', { class: 'dim' }, 'Memory and Java tuning. These are rules of thumb, not measurements: try them and keep what feels smoother.')), body);
  const running = () => isActive(gameState(instance));

  const save = async (fn) => {
    busy = true; draw();
    try { view = await fn(); await onChanged(); } catch (e) { toast.error(e.message); }
    busy = false; draw();
  };
  const setMemory = (mb) => save(async () => { await api.update_instance(instance.id, { memory_mb: mb }); return api.get_performance(instance.id); });

  function memoryRow() {
    const max = Math.max(view.max_mb, view.memory_mb);
    const rec = view.recommended_mb;
    const reason = `About ${rec >= 1024 ? gb(rec) : `${rec} MB`} suits Minecraft ${instance.mc_version}${view.mod_count ? ` with ${view.mod_count} mod${view.mod_count === 1 ? '' : 's'}` : ''}${view.system_mb ? ` on a computer with ${gb(view.system_mb)}` : ''}.`;
    const at = view.memory_mb === rec;
    return h('div', { class: 'perf-row' },
      h('div', { class: 'perf-head' }, h('strong', {}, 'Memory'),
        at ? badge('Recommended', 'ok') : button({ label: `Use ${gb(rec)}`, icon: 'zap', size: 'sm', disabled: busy || running(), onclick: () => setMemory(rec) })),
      slider({ name: 'perf-memory', label: 'Memory', min: 1, max: Math.max(2, Math.floor((max / 1024) * 2) / 2), step: 0.5, value: Math.min(view.memory_mb / 1024, max / 1024), unit: ' GB',
        onCommit: (v) => setMemory(Math.round(v * 1024)) }),
      h('p', { class: 'dim perf-note' }, reason));
  }
  function presetRow() {
    const options = [NONE, ...view.presets.map((p) => [p.id, option(p.label, p.hint, p.id === view.recommended_preset ? badge('Fits your memory', 'accent') : null)])];
    return h('div', { class: 'perf-row' },
      h('div', { class: 'perf-head' }, h('strong', {}, 'Java tuning'), view.preset === 'custom' ? badge('Your own arguments', 'info') : null),
      h('div', { class: 'perf-presets' }, radioGroup({ name: 'perf-preset', label: 'JVM preset', options, value: view.preset === 'custom' ? '' : view.preset,
        onChange: (v) => { if (!busy && !running()) save(() => api.apply_jvm_preset(instance.id, v)); } })),
      h('p', { class: 'dim perf-note' }, view.preset === 'custom'
        ? 'JVM arguments are set by hand in Settings. Picking a preset replaces only the tuning flags it knows and keeps your other options.'
        : view.extra_args.length ? `Your other options (${view.extra_args.length}) are kept.` : 'Presets only change garbage collection. Memory is set above.'));
  }
  function fastRow() {
    const ok = instance.loader === 'fabric';
    return h('div', { class: 'perf-row' },
      h('div', { class: 'perf-head' }, h('strong', {}, 'Fast mode'),
        button({ label: 'Add performance mods', icon: 'zap', size: 'sm', disabled: !ok || busy || running(), onclick: () => openFastDialog(instance, { onDone: onChanged }) })),
      h('p', { class: 'dim perf-note' }, ok ? 'Sodium, Lithium, FerriteCore and a few more, picked for this Minecraft version.'
        : 'Fast mode uses Fabric. Switch this instance to Fabric in Mod loader above to use it.'));
  }
  function draw() {
    if (!view) return;
    body.replaceChildren(memoryRow(), presetRow(), fastRow());
    for (const el of body.querySelectorAll('input')) el.disabled = el.disabled || busy || running();
  }
  async function reload() {
    try { view = await api.get_performance(instance.id); draw(); } catch (e) { body.replaceChildren(h('p', { class: 'badge-bad' }, e.message), button({ label: 'Try again', icon: 'refresh-cw', size: 'sm', onclick: reload })); }
  }
  const offGame = store.select((s) => s.games[instance.id]?.state, () => { if (card.isConnected) draw(); });
  reload();
  return { el: card, reload, stop: offGame };
}
