// Leather's Home: the artwork, and bottom right the instance (name, version and loader) over the Launch split. VortexMC's own Launch
// control is used (Preparing, Stop and the crash states are its own), as are its steps panel and menu (instances, profile, worlds).
// vortexHome draws only what the entry lists (the update banner and the broken-instance notice); no player, no card.
import vortexHome from '../../pages/home.js';
import { api } from '../../api.js';
import { loaderName } from '../../components/loaderpicker.js';
import { launchSplit } from '../../pages/home/launch.js';
import { statusPanel } from '../../pages/home/status_panel.js';
import { newInstanceDialog, importFromFile } from '../../pages/instances/lazy.js';
import { t } from '../../i18n.js';
import { h, icon } from '../critlayout/kit.js';
import { currentOf, setPick } from '../critlayout/current.js';

const sub = (i) => `${i.mc_version} • ${i.type === 'horizon' ? t('common.horizon') : i.loader ? loaderName(i.loader) : t('instance_card.vanilla')}`;
let homes = 0;      // a newer Home may open before the older one is cleaned up: only the one that set the mark removes it

export default async function mount(host) {
  const stop = await vortexHome(host);
  const main = document.querySelector('.main');
  const mine = String((homes += 1));
  main.dataset.crHome = mine;      // the page background is the artwork while Home is open (css/layouts/critlayout.css, leatherlayout.css)
  const { instances } = await api.list_instances();
  const dock = h('div', { class: 'lr-dock' });
  let launcher = null; let status = null;
  const draw = () => {
    launcher?.stop(); status?.stop(); launcher = null; status = null;
    const cur = currentOf(instances);
    if (!cur) {
      dock.replaceChildren(h('div', { class: 'lr-first' },
        h('button', { class: 'btn btn-primary btn-lg', type: 'button', onclick: () => newInstanceDialog() }, icon('plus'), t('common.new_instance')),
        h('button', { class: 'btn btn-lg', type: 'button', onclick: () => importFromFile() }, icon('package'), t('home_plain.import_modpack'))));
      return;
    }
    launcher = launchSplit({ instances, current: cur, menuSide: 'top', onPick: (i) => { setPick(i.id); draw(); } });
    status = statusPanel(cur, { onProgress: (phase, p, text) => launcher?.setProgress(phase, p, text) });
    dock.replaceChildren(status.el, h('div', { class: 'lr-meta' }, h('div', { class: 'lr-name' }, cur.name), h('div', { class: 'lr-sub' }, sub(cur))), h('div', { class: 'lr-launch' }, launcher.el));
  };
  draw();
  host.append(dock);
  return () => { if (main.dataset.crHome === mine) delete main.dataset.crHome; launcher?.stop(); status?.stop(); stop?.(); };
}
