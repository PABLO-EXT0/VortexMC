// Mod loader of one instance. The card says which one; changing it happens in a drawer, because it is rare and it
// rewrites the instance (config is backed up first, mods are not touched).
import { api } from '../../api.js';
import { store } from '../../store.js';
import { h } from '../../components/dom.js';
import { button, setButtonState } from '../../components/ui.js';
import { segmented } from '../../components/controls.js';
import { openDialog } from '../../components/dialog.js';
import { LOADER_OPTIONS, drawBuilds, loaderName } from '../../components/loaderpicker.js';
import { gameState, isActive } from '../../components/play.js';
import { toast } from '../../components/toast.js';
import { waitTask } from '../../components/waittask.js';
import { t } from '../../i18n.js';

export function openLoaderPicker(instance, onChanged, opener) {
  let loader = instance.loader || '';
  let build = '';
  let seq = 0;
  let busy = false;
  const locked = () => isActive(gameState(instance));
  const buildHost = h('div', {});
  const apply = h('button', { class: 'btn btn-primary', type: 'button', dataset: { key: 'loader-apply' }, disabled: true }, t('instance_loader.apply'));
  const note = h('p', { class: 'dim', role: 'status' });
  const same = () => loader === (instance.loader || '') && (!loader || build === instance.loader_version);
  const sync = () => {
    apply.disabled = busy || locked() || same() || (loader && !build);
    note.textContent = locked() ? t('instance_loader.stop_the_game_before_changing_the') : '';
  };
  const loadBuilds = () => {
    const mine = ++seq;
    build = '';
    buildHost.hidden = !loader;
    if (!loader) { buildHost.replaceChildren(); sync(); return; }
    drawBuilds(buildHost, { loader, mc: instance.mc_version, current: loader === instance.loader ? instance.loader_version : '',
      onChange: (v) => { build = v; sync(); }, isCurrent: () => mine === seq });
  };
  const dlg = openDialog({ title: t('common.mod_loader'), shape: 'drawer', from: opener,
    body: h('div', { class: 'stack' },
      segmented({ name: 'inst-loader', label: t('common.mod_loader'), options: LOADER_OPTIONS, value: loader, onChange: (l) => { loader = l; loadBuilds(); } }),
      buildHost, note, h('p', { class: 'dim' }, t('instance_loader.switching_text'))),
    actions: [h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, t('common.cancel')), apply] });
  apply.addEventListener('click', async () => {
    busy = true;
    sync();
    setButtonState(apply, 'busy');
    try {
      const task = await api.set_instance_loader(instance.id, loader, build);
      const { state, error } = await waitTask(task.id);
      if (state === 'done') {
        onChanged(await api.get_instance(instance.id));
        toast.success(t('instance_loader.loader_updated'));
        dlg.close();
        return;
      }
      if (state === 'error') toast.error(error || t('instance_loader.the_loader_could_not_be_installed'));
    } catch (e) { toast.error(e.message); }
    busy = false;
    setButtonState(apply, 'idle');
    sync();
  });
  loadBuilds();
}

export function loaderCard(instance, onChanged) {
  const change = button({ label: instance.loader ? t('instance_loader.change') : t('instance_content.choose_a_loader'), size: 'sm', dataset: { key: 'loader-change' }, onclick: (e) => openLoaderPicker(instance, onChanged, e.currentTarget) });
  const draw = () => { change.disabled = isActive(gameState(instance)); };
  const off = store.select((s) => s.games[instance.id]?.state, () => { if (el.isConnected) draw(); else off(); });
  const el = h('section', { class: 'card inst-loader' },
    h('div', {}, h('h3', {}, t('common.mod_loader')), h('p', { class: instance.loader ? '' : 'dim' }, instance.loader ? `${loaderName(instance.loader)} ${instance.loader_version}` : t('instance_loader.no_loader_plain_minecraft'))), change);
  draw();
  return el;
}
