import { api } from '../api.js';
import { store } from '../store.js';
import { h } from '../components/dom.js';
import { instanceCard } from './instances.js';
import { loadSummaries } from '../components/health.js';

const stat = (label, value) => h('div', { class: 'card stat' }, h('div', { class: 'label' }, label), h('div', { class: 'value' }, value));

export default async function mount(host) {
  const { info } = store.get();
  const configured = info.configured;
  const { instances } = await api.list_instances();
  const recent = instances.slice(0, 3);
  loadSummaries(recent);
  host.append(
    h('section', { class: 'card card-hero' },
      h('h2', {}, 'Welcome to VortexMC'),
      h('p', { class: 'dim' }, recent.length ? 'Pick up where you left off.' : 'Create an instance to play your first world.'),
      h('div', { class: 'row' },
        h('a', { class: 'btn btn-primary', href: '#/instances' }, 'Instances'),
        h('a', { class: 'btn', href: '#/settings' }, 'Settings'))),
    recent.length ? h('div', { class: 'grid' }, recent.map(instanceCard)) : '',
    h('div', { class: 'grid' },
      stat('Launcher', `v${info.version}`),
      stat('Platform', info.platform),
      stat('Microsoft sign-in', configured.microsoft_client_id ? 'Configured' : 'Not configured'),
      stat('CurseForge', configured.curseforge_api_key ? 'Configured' : 'Not configured')),
    ...info.warnings.map((w) => h('div', { class: 'card notice' }, h('p', {}, w))));
}
