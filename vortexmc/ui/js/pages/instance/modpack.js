// Modpack card: which pack this instance came from, updates and version switching, and exporting it as a pack.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { badge, button, skeletonLines } from '../../components/ui.js';
import { inlineError } from '../../components/states.js';
import { toast } from '../../components/toast.js';
import { waitTask } from '../../components/waittask.js';
import { gameState, isActive } from '../../components/play.js';
import { store } from '../../store.js';
import { versionsDialog } from '../discover/versions.js';
import { exportDialog } from './export.js';
import { t } from '../../i18n.js';

const SOURCE = { modrinth: t('common.modrinth'), curseforge: t('common.curseforge'), file: t('instance_modpack.a_file') };

export function modpackCard(instance) {
  const st = { info: undefined, update: null, checking: false, busy: false, error: null };
  const body = h('div', { class: 'stack' }, skeletonLines(2));
  const card = h('section', { class: 'card stack modpack-card' }, body);
  const running = () => isActive(gameState(instance));

  async function check(silent) {
    st.checking = true; draw();
    try { st.update = await api.check_modpack_update(instance.id); if (!silent && !st.update.available) toast.success(t('instance_modpack.this_modpack_is_up_to_date')); }
    catch (e) { if (!silent) toast.error(e.message); }
    st.checking = false; draw();
  }
  async function load() {
    try { st.info = await api.get_modpack_info(instance.id); st.error = null; } catch (e) { st.error = e; }
    draw();
    if (st.info?.can_update && !st.update) check(true);
  }
  async function switchTo(version) {
    st.busy = true; draw();
    try {
      const task = await api.update_modpack(instance.id, version.id);
      toast.info(t('instance_modpack.updating_name', { name: st.info.name }));
      const { state, error } = await waitTask(task.id);
      if (state === 'error') toast.error(error || t('instance_modpack.the_update_failed'));
      if (state === 'done') {
        st.update = null;
        const last = (await api.list_mods(instance.id)).history[0];
        toast.success(t('instance_modpack.name_is_now_number', { name: st.info.name, number: version.number || version.name }), last ? { label: t('common.undo'), onclick: async () => {
          try { await api.undo_mod_change(instance.id, last.id); st.update = null; toast.info(t('instance_modpack.update_undone')); await load(); } catch (e) { toast.error(e.message); }
        } } : undefined);
      }
    } catch (e) { toast.error(e.message); }
    st.busy = false; await load();
  }
  const versions = () => versionsDialog({ hit: { title: st.info.name, source: st.info.source, id: st.info.project_id, kind: 'modpack' }, mc: '', loader: '', canInstall: true,
    target: instance.name, action: t('common.switch'), current: st.info.version_id, onInstall: switchTo });

  function draw() {
    const i = st.info, off = st.busy || running();
    if (st.error) { body.replaceChildren(inlineError(st.error, load)); return; }
    if (i === undefined) return;
    const exportBtn = button({ label: t('common.export'), icon: 'upload', onclick: () => exportDialog(instance) });
    const head = h('div', { class: 'mods-head' },
      h('div', {}, h('h3', {}, t('instance_modpack.modpack')),
        h('p', { class: 'dim' }, i ? t('modpack.from', { name: i.version ? `${i.name} ${i.version}` : i.name, source: SOURCE[i.source] ?? i.source }) : t('instance_modpack.this_instance_was_not_installed_from'))),
      h('div', { class: 'row' },
        ...(i?.can_update ? [st.update?.available
          ? button({ label: t('instance_modpack.update_to_number', { number: st.update.latest.number || st.update.latest.name }), icon: 'download', variant: 'primary', disabled: off, onclick: () => switchTo(st.update.latest) })
          : button({ label: st.checking ? t('instance_modpack.checking') : t('instance_modpack.check_for_updates'), icon: 'refresh-cw', busy: st.checking, disabled: off || st.checking, onclick: () => check(false) }),
        button({ label: t('instance_modpack.versions'), icon: 'layers', disabled: off, onclick: versions })] : []),
        ...(i ? [] : [h('a', { class: 'btn', href: '#/discover?kind=modpack' }, icon('compass'), t('instance_modpack.browse_modpacks'))]),
        exportBtn));
    body.replaceChildren(...[head,
      i && !i.can_update ? h('p', { class: 'dim' }, t('instance_modpack.installed_from_a_file_so_it')) : null,
      i && st.update?.available ? h('p', {}, badge(t('instance_modpack.update_available'), 'accent'), h('span', { class: 'dim' }, ` ${st.update.latest.name}`)) : null,
      running() ? h('p', { class: 'dim' }, t('instance_modpack.stop_the_game_to_change_the')) : null].filter(Boolean));
  }

  const unwatch = store.select((s) => s.games[instance.id]?.state, () => { if (card.isConnected) draw(); });
  load();
  return { el: card, stop: unwatch };
}
