// A banner when the last (already stored) update check found a newer launcher. No network call.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { banner } from '../../components/ui.js';

export function updateBanner() {
  const el = h('div', { hidden: true });
  api.get_integrations().then(({ update }) => {
    if (update.state !== 'available') return;
    el.replaceChildren(banner({ kind: 'info', title: `VortexMC ${update.latest} is available`, body: 'Install it from Settings. It is checked and verified before anything runs.',
      actions: [h('a', { class: 'btn btn-sm', href: '#/settings?focus=updates' }, 'View')] }));
    el.hidden = false;
  }, () => {});     // a failed read just means no banner
  return el;
}
