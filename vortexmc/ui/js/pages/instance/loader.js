// Mod loader of one instance: shows it and switches it (config is backed up first).
import { api } from '../../api.js';
import { store } from '../../store.js';
import { h } from '../../components/dom.js';
import { segmented } from '../../components/controls.js';
import { LOADER_OPTIONS, drawBuilds, loaderName } from '../../components/loaderpicker.js';
import { gameState, isActive } from '../../components/play.js';
import { toast } from '../../components/toast.js';
import { t } from '../../i18n.js';

export function loaderCard(instance, onChanged) {
  let loader = instance.loader || '';
  let build = '';
  let seq = 0;
  let busy = false;
  const current = h('p', {});
  const buildHost = h('div', {});
  const apply = h('button', { class: 'btn btn-primary', type: 'button', disabled: true }, t('instance_loader.apply'));
  const note = h('p', { class: 'dim' });

  const same = () => loader === (instance.loader || '') && (!loader || build === instance.loader_version);
  const sync = () => {
    apply.disabled = busy || same() || (loader && !build);
    note.textContent = isActive(gameState(instance)) ? t('instance_loader.stop_the_game_before_changing_the') : '';
    if (isActive(gameState(instance))) apply.disabled = true;
  };
  const drawCurrent = () => current.replaceChildren(instance.loader
    ? h('strong', {}, `${loaderName(instance.loader)} ${instance.loader_version}`)
    : h('span', { class: 'dim' }, t('instance_loader.no_loader_plain_minecraft')));
  const loadBuilds = () => {
    const mine = ++seq;
    build = '';
    buildHost.hidden = !loader;
    if (!loader) { buildHost.replaceChildren(); sync(); return; }
    drawBuilds(buildHost, { loader, mc: instance.mc_version, current: loader === instance.loader ? instance.loader_version : '',
      onChange: (v) => { build = v; sync(); }, isCurrent: () => mine === seq });
  };

  apply.addEventListener('click', async () => {
    busy = true;
    sync();
    try {
      const task = await api.set_instance_loader(instance.id, loader, build);
      const finish = async (state) => {
        if (state === 'running' || state === undefined) return false;
        busy = false;
        if (state === 'done') {
          try {
            onChanged(await api.get_instance(instance.id));
            drawCurrent();
            toast.success(t('instance_loader.loader_updated'));
          } catch (e) { toast.error(e.message); }
        } else if (state === 'error') {
          toast.error(store.get().tasks[task.id]?.error || t('instance_loader.the_loader_could_not_be_installed'));
        }
        sync();
        return true;
      };
      const off = store.select((s) => s.tasks[task.id]?.state, async (st) => { if (await finish(st)) off(); });
      if (await finish(store.get().tasks[task.id]?.state)) off();
    } catch (e) {
      busy = false;
      toast.error(e.message);
      sync();
    }
  });
  store.select((s) => s.games[instance.id]?.state, () => { if (current.isConnected) sync(); });
  drawCurrent();
  loadBuilds();
  return h('section', { class: 'card' }, h('h2', { class: 'section-title' }, t('common.mod_loader')),
    current,
    h('div', { class: 'stack' },
      segmented({ name: 'inst-loader', label: t('common.mod_loader'), options: LOADER_OPTIONS, value: loader, onChange: (l) => { loader = l; loadBuilds(); } }),
      buildHost, h('div', { class: 'row' }, apply), note,
      h('p', { class: 'dim' }, 'Mods are made for one loader and Minecraft version. Switching backs up this instance\'s config folder first; your mods are not touched.')));
}
