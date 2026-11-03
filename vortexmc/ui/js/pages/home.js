import { store } from '../store.js';
import { h } from '../components/dom.js';

const stat = (label, value) => h('div', { class: 'card stat' }, h('div', { class: 'label' }, label), h('div', { class: 'value' }, value));

export default async function mount(host) {
  const { info } = store.get();
  const configured = info.configured;
  host.append(
    h('section', { class: 'card card-hero' },
      h('h2', {}, 'Welcome to VortexMC'),
      h('p', { class: 'dim' }, 'A fast, calm Minecraft launcher. Vanilla, modded and Horizon instances are coming together milestone by milestone.'),
      h('div', { class: 'row' },
        h('a', { class: 'btn btn-primary', href: '#/instances' }, 'Instances'),
        h('a', { class: 'btn', href: '#/settings' }, 'Settings'))),
    h('div', { class: 'grid' },
      stat('Launcher', `v${info.version}`),
      stat('Platform', info.platform),
      stat('Microsoft sign-in', configured.microsoft_client_id ? 'Configured' : 'Not configured'),
      stat('CurseForge', configured.curseforge_api_key ? 'Configured' : 'Not configured')),
    ...info.warnings.map((w) => h('div', { class: 'card notice' }, h('p', {}, w))));
}
