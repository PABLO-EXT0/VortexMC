// Crit layout's "New instance" view: a back arrow and one card. It is VortexMC's own New instance form (pages/instances/new.js,
// drawn into this card instead of a dialog), so the types, loaders, builds, Fast and Horizon all stay. "Use Crit Client" is in
// the reference but VortexMC has no such client: it is shown as the reference shows it, off and unavailable.
import { toast } from '../../components/toast.js';
import { t } from '../../i18n.js';
import { h, icon, brandMark } from './kit.js';

export default async function mount(host) {
  const card = h('div', { class: 'cr-newcard' });
  host.append(h('div', { class: 'cr-newpage' },
    h('div', { class: 'cr-newhead' }, h('a', { class: 'cr-nav-btn cr-newback', href: '#/instances', 'aria-label': t('common.back') }, icon('chevron-left', 18)), h('h2', { class: 'cr-title' }, t('critlayout.new_instance'))), card));
  try {
    const { newInstanceDialog } = await import('../../pages/instances/new.js');
    newInstanceDialog({ host: card, onCreated: () => { location.hash = '#/instances'; } });
    // The reference's "Use Crit Client" row, under Name.
    const client = h('div', { class: 'cr-client', title: t('critlayout.not_available'), dataset: { key: 'crit-client' } },
      h('span', { class: 'cr-client-mark', 'aria-hidden': 'true' }, brandMark()),
      h('div', { class: 'cr-client-text' }, h('strong', {}, t('critlayout.use_crit_client')), h('span', {}, t('critlayout.crit_client_sub'))),
      h('label', { class: 'toggle' }, h('input', { type: 'checkbox', role: 'switch', disabled: true, 'aria-label': t('critlayout.use_crit_client') }), h('span', { class: 'toggle-track', 'aria-hidden': 'true' })));
    card.querySelector('.dialog-body > .field')?.after(client);
  } catch (e) { toast.error(e.message); }
  return undefined;
}
