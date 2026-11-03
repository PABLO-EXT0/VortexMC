import { store } from '../store.js';
import { h } from '../components/dom.js';
import { emptyState, noticeCard } from '../components/states.js';

export default async function mount(host) {
  const { configured } = store.get().info;
  host.append(
    h('div', { class: 'row' },
      h('input', { class: 'input', type: 'search', placeholder: 'Search mods, modpacks, shaders…', disabled: true, 'aria-label': 'Search' })),
    emptyState({ title: 'Discover is on its way', body: 'Unified Modrinth and CurseForge search with one-click installs arrives in milestone M6.' }));
  if (!configured.curseforge_api_key) {
    host.append(noticeCard({
      title: 'CurseForge is not configured',
      body: 'Set VORTEX_CF_API_KEY (environment, .env, or config.local.json) to enable CurseForge. Modrinth needs no key.',
    }));
  }
}
