// Performance card: memory (with a recommendation), JVM tuning presets, and the Fast mode mod list.
import { api } from '../../api.js';
import { store } from '../../store.js';
import { h } from '../../components/dom.js';
import { formatMemory } from '../../components/format.js';
import { button, badge } from '../../components/ui.js';
import { radioGroup, slider } from '../../components/controls.js';
import { toast } from '../../components/toast.js';
import { gameState, isActive } from '../../components/play.js';
import { openFastDialog } from './fastmods.js';
import { t } from '../../i18n.js';

const gb = formatMemory;
const option = (title, hint, tag) => h('span', { class: 'perf-opt' }, h('span', { class: 'perf-opt-title' }, title, tag ?? null), h('span', { class: 'dim' }, hint));
const NONE = ['none', option(t('instance_performance.version_defaults'), t('instance_performance.whatever_this_minecraft_version_ships_with'))];

export function performanceCard(instance, { onChanged }) {
  let view = null;
  let busy = false;
  const body = h('div', { class: 'stack' }, h('div', { class: 'skeleton dialog-sk' }));
  const card = h('section', { class: 'card stack perf-card' },
    h('div', {}, h('h3', {}, t('instance_performance.performance')), h('p', { class: 'dim' }, t('instance_performance.memory_and_java_tuning_these_are'))), body);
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
    const reason = t(`performance.suits${view.mod_count ? '_mods' : ''}${view.system_mb ? '_system' : ''}`, { memory: formatMemory(rec), mc: instance.mc_version, count: view.mod_count || undefined, system: view.system_mb ? formatMemory(view.system_mb) : '' });
    const at = view.memory_mb === rec;
    return h('div', { class: 'perf-row' },
      h('div', { class: 'perf-head' }, h('strong', {}, t('common.memory')),
        at ? badge(t('instance_performance.recommended'), 'ok') : button({ label: t('instance_performance.use_gb', { gb: gb(rec) }), icon: 'zap', size: 'sm', disabled: busy || running(), onclick: () => setMemory(rec) })),
      slider({ name: 'perf-memory', label: t('common.memory'), min: 1, max: Math.max(2, Math.floor((max / 1024) * 2) / 2), step: 0.5, value: Math.min(view.memory_mb / 1024, max / 1024), unit: ' GB',
        onCommit: (v) => setMemory(Math.round(v * 1024)) }),
      h('p', { class: 'dim perf-note' }, reason));
  }
  function presetRow() {
    const options = [NONE, ...view.presets.map((p) => [p.id, option(p.label, p.hint, p.id === view.recommended_preset ? badge(t('instance_performance.fits_your_memory'), 'accent') : null)])];
    return h('div', { class: 'perf-row' },
      h('div', { class: 'perf-head' }, h('strong', {}, t('instance_performance.java_tuning')), view.preset === 'custom' ? badge(t('instance_performance.your_own_arguments'), 'info') : null),
      h('div', { class: 'perf-presets' }, radioGroup({ name: 'perf-preset', label: t('instance_performance.jvm_preset'), options, value: view.preset === 'custom' ? '' : view.preset,
        onChange: (v) => { if (!busy && !running()) save(() => api.apply_jvm_preset(instance.id, v)); } })),
      h('p', { class: 'dim perf-note' }, view.preset === 'custom'
        ? t('instance_performance.jvm_arguments_are_set_by_hand')
        : view.extra_args.length ? t('instance_performance.your_other_options_length_are_kept', { length: view.extra_args.length }) : t('instance_performance.presets_only_change_garbage_collection_memory')));
  }
  function fastRow() {
    const ok = instance.loader === 'fabric';
    return h('div', { class: 'perf-row' },
      h('div', { class: 'perf-head' }, h('strong', {}, t('instance_performance.fast_mode')),
        button({ label: t('instance_performance.add_performance_mods'), icon: 'zap', size: 'sm', disabled: !ok || busy || running(), onclick: () => openFastDialog(instance, { onDone: onChanged }) })),
      h('p', { class: 'dim perf-note' }, ok ? t('instance_performance.sodium_lithium_ferritecore_and_a_few')
        : t('instance_performance.fast_mode_uses_fabric_switch_this')));
  }
  function draw() {
    if (!view) return;
    body.replaceChildren(memoryRow(), presetRow(), fastRow());
    for (const el of body.querySelectorAll('input')) el.disabled = el.disabled || busy || running();
  }
  async function reload() {
    try { view = await api.get_performance(instance.id); draw(); } catch (e) { body.replaceChildren(h('p', { class: 'badge-bad' }, e.message), button({ label: t('common.try_again'), icon: 'refresh-cw', size: 'sm', onclick: reload })); }
  }
  const offGame = store.select((s) => s.games[instance.id]?.state, () => { if (card.isConnected) draw(); });
  reload();
  return { el: card, reload, stop: offGame };
}
