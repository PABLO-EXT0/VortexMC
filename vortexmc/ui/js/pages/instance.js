// One instance: actions, settings and the live console.
import { api } from '../api.js';
import { h } from '../components/dom.js';
import { icon } from '../components/icons.js';
import { confirmDialog } from '../components/dialog.js';
import { emptyState } from '../components/states.js';
import { instanceLabel, playButton } from '../components/play.js';
import { horizonLimits } from '../components/horizon.js';
import { toast } from '../components/toast.js';
import { formatPlaytime } from './instances.js';
import { settingsCard } from './instance/settings.js';
import { consoleCard } from './instance/console.js';
import { horizonCard } from './instance/horizon.js';
import { loaderCard } from './instance/loader.js';

export default async function mount(host, { query }) {
  let instance;
  try {
    instance = await api.get_instance(query.id ?? '');
  } catch (e) {
    host.append(emptyState({ title: 'Instance not found', body: e.message, action: h('a', { class: 'btn btn-primary', href: '#/instances' }, 'All instances') }));
    return undefined;
  }
  const title = h('h2', {}, instance.name);
  document.getElementById('page-title').textContent = instance.name;
  const remove = async () => {
    const yes = await confirmDialog({ title: `Delete ${instance.name}?`, body: 'This removes its worlds, settings and screenshots from this computer. It cannot be undone.', confirm: 'Delete', danger: true });
    if (!yes) return;
    try {
      await api.delete_instance(instance.id);
      location.hash = '#/instances';
    } catch (e) { toast.error(e.message); }
  };
  const consoleView = consoleCard(instance);
  const sub = h('p', { class: 'dim' });
  const drawSub = () => { sub.textContent = `${instanceLabel(instance)} · ${formatPlaytime(instance.playtime_s)}`; };
  drawSub();
  host.append(
    h('section', { class: 'card card-hero' },
      title,
      sub,
      h('div', { class: 'row' }, playButton(instance),
        h('button', { class: 'btn', type: 'button', onclick: () => api.open_instance_folder(instance.id).catch((e) => toast.error(e.message)) }, icon('folder'), 'Open folder'),
        ...(instance.type === 'horizon' ? [] : [h('a', { class: 'btn', href: `#/discover?instance=${encodeURIComponent(instance.id)}` }, icon('compass'), 'Add content')]),
        h('button', { class: 'btn btn-ghost', type: 'button', onclick: remove }, icon('trash'), 'Delete'))),
    consoleView.el,
    ...(instance.type === 'horizon' ? [horizonCard(instance), horizonLimits()]
      : [loaderCard(instance, (saved) => { Object.assign(instance, saved); drawSub(); })]),
    settingsCard(instance, (saved) => { title.textContent = saved.name; document.getElementById('page-title').textContent = saved.name; }));
  await consoleView.start();
  return consoleView.stop;
}
