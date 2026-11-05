// Tells the player once when the background check finds a newer version. Installing happens in Settings.
import { on } from '../api.js';
import { toast } from './toast.js';
import { t } from '../i18n.js';

export function initUpdates() {
  let told = '';
  on('update', (s) => {
    if (s.state !== 'available' || s.latest === told) return;
    told = s.latest;
    toast.info(t('common.vortexmc_latest_is_available', { latest: s.latest }), { label: t('common.view'), onclick: () => { location.hash = '#/settings'; setTimeout(() => document.getElementById('updates')?.scrollIntoView({ block: 'start' }), 400); } });
  });
}
