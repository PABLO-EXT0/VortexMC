// Settings > Security & privacy. One verdict, then what stands behind it: what protects the player, what is (not) sent
// anywhere, the tools to clean up or share a redacted report, and the log of what the launcher did.
import { api, on } from '../api.js';
import { h } from '../components/dom.js';
import { icon } from '../components/icons.js';
import { badge, button } from '../components/ui.js';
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

function verdict(s) {
  const active = s.items.filter((i) => i.state === 'ok').length;
  const title = s.worst === 'ok' ? tr(active === s.items.length ? 'security.all_protections_are_active' : 'security.nothing_needs_attention') : s.worst === 'bad' ? tr('security.a_protection_is_not_working') : tr('security.a_protection_needs_a_look');
  // Off is a choice the player made, so it keeps the verdict calm; only warn and bad color the seal.
  return h('section', { class: 'sec-verdict', dataset: { worst: s.worst }, role: 'status' },
    h('span', { class: 'sec-seal', 'aria-hidden': 'true' }, icon(s.worst === 'ok' ? 'shield-check' : 'triangle-alert', 24)),
    h('div', { class: 'sec-verdict-text' }, h('h2', { class: 't-heading' }, title), h('p', { class: 'dim' }, s.worst === 'ok' ? tr('security.active_count', { active, total: s.items.length }) : tr('security.see_the_list_below'))),
    button({ label: tr('common.settings'), icon: 'arrow-left', variant: 'ghost', href: '#/settings?section=security' }));
}

export default async function mount(host) {
  const body = h('div', { class: 'stack-lg' });
  host.append(body);
  const sections = { data: h('div'), audit: h('div') };
  async function load() {
    try {
      const s = await api.get_security_status();
      body.replaceChildren(verdict(s), h('div', { class: 'sec-panel' }, h('div', { class: 'inst-split' },
        h('div', { class: 'inst-main' },
          h('section', { class: 'card stack' }, h('h3', {}, tr('security.protections')), h('ul', { class: 'sec-list' }, s.items.map(protection))),
          sections.audit),
        h('div', { class: 'inst-aside' }, h('section', { class: 'card stack' }, h('h3', {}, tr('security.privacy')), h('ul', { class: 'sec-privacy' }, s.privacy.map((t) => h('li', {}, t)))), sections.data))));
      renderData(sections.data, s.stats, load);
      renderAudit(sections.audit, load);
    } catch (e) { body.replaceChildren(errorState(e, load)); }
  }
  const off = on('accounts', () => { if (host.isConnected) load(); });
  await load();
  return () => off?.();
}
