// A banner when the last (already stored) update check found a newer launcher. No network call.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { banner } from '../../components/ui.js';
import { t } from '../../i18n.js';

export function updateBanner() {
  const el = h('div', { hidden: true });
  api.get_integrations().then(({ update }) => {
    if (update.state !== 'available') return;
    el.replaceChildren(banner({ kind: 'info', title: t('common.vortexmc_latest_is_available', { latest: update.latest }), body: t('home_update.install_it_from_settings_it_is'),
      actions: [h('a', { class: 'btn btn-sm', href: '#/settings?focus=updates' }, t('common.view'))] }));
    el.hidden = false;
  }, () => {});     // a failed read just means no banner
  return el;
}
