// The local audit log: what the launcher did that matters for trust. Stored on this computer only.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { button } from '../../components/ui.js';
import { confirmDialog } from '../../components/dialog.js';
import { emptyState, inlineError } from '../../components/states.js';
import { select, textInput } from '../../components/controls.js';
import { timeAgo } from '../../components/format.js';
import { toast } from '../../components/toast.js';
import { t } from '../../i18n.js';

const LABEL = { install: t('common.installed'), delete: t('security_audit.deleted'), launch: t('security_audit.launched'), import: t('security_audit.imported'), java_path_change: t('security_audit.java_path_changed'), jvm_args_change: t('security_audit.jvm_arguments_changed'),
  open_external_url: t('security_audit.opened_an_outside_site'), clear_caches: t('security_audit.cleared_caches'), clear_tokens: t('security_audit.forgot_sign_ins'), sign_in: t('security_audit.signed_in'), sign_out: t('security_audit.signed_out'), export_diagnostics: t('security_audit.exported_diagnostics'), clear_audit: t('security_audit.cleared_this_log') };

function detail(e) {
  return Object.entries(e).filter(([k]) => k !== 't' && k !== 'action').map(([k, v]) => `${k.replace(/_/g, ' ')}: ${typeof v === 'object' ? JSON.stringify(v) : v}`).join(' · ');
}

export async function renderAudit(el, reload) {
  let entries = [];
  let action = '';
  let query = '';
  try { entries = await api.list_audit_log(200); } catch (e) { el.replaceChildren(inlineError(e, reload)); return; }
  async function clear() {
    if (!(await confirmDialog({ title: t('security_audit.clear_the_audit_log'), body: t('security_audit.every_entry_is_removed_this_cannot'), confirm: t('security_audit.clear_the_log'), danger: true }))) return;
    try { await api.clear_audit_log(); reload(); } catch (e) { toast.error(e.message); }
  }
  const listHost = h('div');
  const shown = () => entries.filter((e) => (!action || e.action === action) && (!query || `${LABEL[e.action] ?? e.action} ${detail(e)}`.toLowerCase().includes(query)));
  const row = (e) => h('li', { class: 'list-row' }, h('div', { class: 'list-main' }, h('strong', {}, LABEL[e.action] ?? e.action), h('span', { class: 'dim' }, detail(e))), h('span', { class: 'dim num audit-when' }, timeAgo(e.t)));
  const drawList = () => {
    const rows = shown();
    listHost.replaceChildren(rows.length ? h('ul', { class: 'list audit-list' }, rows.map(row))
      : entries.length ? h('p', { class: 'dim' }, t('security_audit.nothing_matches'))
        : emptyState({ flat: true, iconName: 'list-checks', title: t('security_audit.nothing_recorded_yet'), body: t('security_audit.installs_deletions_launches_imports_and_changes') }));
  };
  const kinds = [...new Set(entries.map((e) => e.action))];
  const pick = () => select({ name: 'audit-action', label: t('security_audit.filter'), value: action, onChange: (v) => { action = v; drawList(); }, options: [['', t('security_audit.everything')], ...kinds.map((k) => [k, LABEL[k] ?? k])] });
  const search = textInput({ name: 'audit-search', label: t('security_audit.search'), placeholder: t('security_audit.search'), iconName: 'search', clearable: true, onInput: (v) => { query = v.trim().toLowerCase(); drawList(); } });
  drawList();
  const card = h('section', { class: 'card stack' }, h('div', { class: 'row between' }, h('h3', {}, t('security_audit.audit_log')),
    button({ label: t('security_audit.clear_log'), icon: 'trash-2', size: 'sm', variant: 'ghost', onclick: clear, disabled: !entries.length })),
    h('p', { class: 'dim' }, t('security_audit.kept_on_this_computer_only_with')),
    entries.length ? h('div', { class: 'audit-tools' }, search, pick()) : null, listHost);
  el.replaceChildren(card);
}
