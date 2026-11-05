// Settings > Security & privacy: what protects the player, what is (not) sent anywhere, and the tools to clean up or
// share a redacted report.
import { api, on } from '../api.js';
import { h } from '../components/dom.js';
import { icon } from '../components/icons.js';
import { badge, banner, button, pageHeader } from '../components/ui.js';
import { errorState } from '../components/states.js';
import { renderData } from './security/data.js';
import { renderAudit } from './security/audit.js';
import { t as tr } from '../i18n.js';

const STATE = { ok: [tr('security.active'), 'ok'], warn: [tr('security.check'), 'warn'], bad: [tr('security.problem'), 'bad'], off: [tr('common.off'), ''] };

function protection(i) {
  const [label, kind] = STATE[i.state] ?? STATE.off;
  return h('li', { class: 'sec-item' }, h('span', { class: `sec-icon sec-${i.state}` }, icon(i.state === 'ok' ? 'shield-check' : i.state === 'off' ? 'info' : 'triangle-alert')),
    h('div', { class: 'list-main' }, h('strong', {}, i.label), h('span', { class: 'dim' }, i.detail)), badge(label, kind, { dot: true }));
}

export default async function mount(host) {
  const body = h('div', { class: 'stack' });
  host.append(pageHeader({ title: tr('common.security_privacy'), subtitle: tr('security.what_vortexmc_checks_for_you_what'),
    actions: [button({ label: tr('common.settings'), icon: 'arrow-left', href: '#/settings' })] }), body);
  const sections = { data: h('div'), audit: h('div') };
  async function load() {
    try {
      const s = await api.get_security_status();
      const head = s.worst === 'ok' ? banner({ kind: 'success', title: tr('security.all_protections_are_active') })
        : banner({ kind: s.worst === 'bad' ? 'danger' : 'warning', title: s.worst === 'bad' ? tr('security.a_protection_is_not_working') : tr('security.a_protection_needs_a_look'), body: tr('security.see_the_list_below') });
      body.replaceChildren(head,
        h('section', { class: 'card' }, h('h2', { class: 'section-title' }, tr('security.protections')), h('ul', { class: 'list sec-list' }, s.items.map(protection))),
        h('section', { class: 'card' }, h('h2', { class: 'section-title' }, tr('security.privacy')), h('ul', { class: 'sec-privacy' }, s.privacy.map((t) => h('li', {}, t)))),
        sections.data, sections.audit);
      renderData(sections.data, s.stats, load);
      renderAudit(sections.audit, load);
    } catch (e) { body.replaceChildren(errorState(e, load)); }
  }
  const off = on('accounts', () => { if (host.isConnected) load(); });
  await load();
  return () => off?.();
}
