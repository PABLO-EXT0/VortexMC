// Clean up caches and tokens, and export redacted diagnostics after previewing exactly what goes into the file.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { badge, banner, button } from '../../components/ui.js';
import { confirmDialog, openDialog } from '../../components/dialog.js';
import { formatBytes } from '../../components/format.js';
import { toast } from '../../components/toast.js';
import { t } from '../../i18n.js';

const fail = (e) => toast.error(e.message || String(e));

async function previewDialog() {
  let p;
  try { p = await api.preview_diagnostics(); } catch (e) { fail(e); return; }
  const rows = p.files.map((f) => h('li', { class: 'list-row' }, icon('layers'), h('div', { class: 'list-main' }, h('code', {}, f.name), h('span', { class: 'dim' }, formatBytes(f.size))),
    badge(f.redactions ? t('security_data.hidden', { count: f.redactions }) : t('security_data.nothing_to_hide'), f.redactions ? 'ok' : '')));
  const save = h('button', { class: 'btn btn-primary', type: 'button', onclick: async () => {
    save.disabled = true;
    try {
      const r = await api.save_diagnostics(p.handle);
      dlg.close();
      toast.success(t('security_data.saved_name', { name: r.name }), { label: t('common.show'), onclick: () => api.open_folder('exports').catch(fail) });
    } catch (e) { save.disabled = false; fail(e); }
  } }, t('security_data.save_the_zip'));
  const dlg = openDialog({ title: t('security_data.export_diagnostics'), wide: true, body: h('div', { class: 'stack' },
    banner({ kind: 'info', title: t('security.redacted', { count: p.redactions }),
      body: t('security_data.tokens_keys_e_mail_addresses_your') }),
    h('ul', { class: 'list' }, rows), p.notes?.length ? h('p', { class: 'dim' }, p.notes.join(' ')) : null,
    h('h3', {}, t('security_data.system_information')), h('pre', { class: 'log sec-preview' }, p.system)),
  actions: [h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, t('common.cancel')), save] });
}

export function renderData(el, stats, reload) {
  async function clearCaches() {
    if (!(await confirmDialog({ title: t('security_data.clear_caches'), body: t('security_data.saved_web_answers_and_compatibility_checks'), confirm: t('security_data.clear_caches_2') }))) return;
    try { const r = await api.clear_caches(); toast.success(t('security_data.freed_bytes', { bytes: formatBytes(r.freed) })); reload(); } catch (e) { fail(e); }
  }
  async function clearTokens() {
    if (!(await confirmDialog({ title: t('security_data.forget_stored_sign_ins'), body: t('security_data.accounts_stay_listed_but_ask_you'), confirm: t('security_data.forget_sign_ins'), danger: true }))) return;
    try { const r = await api.clear_stored_tokens(); toast.info(r.cleared ? t('security.forgot', { count: r.cleared }) : t('security_data.no_sign_ins_were_stored')); reload(); } catch (e) { fail(e); }
  }
  el.replaceChildren(h('section', { class: 'card stack' }, h('h3', {}, t('security_data.your_data')), h('div', { class: 'list' },
    h('div', { class: 'list-row sec-tool' }, h('div', { class: 'list-main' }, h('strong', {}, t('security_data.caches')), h('span', { class: 'dim' }, t('security_data.bytes_of_saved_web_answers_and', { bytes: formatBytes(stats.cache_bytes) }))),
      button({ label: t('security_data.clear_caches_2'), icon: 'trash-2', onclick: clearCaches })),
    h('div', { class: 'list-row sec-tool' }, h('div', { class: 'list-main' }, h('strong', {}, t('security_data.stored_sign_ins')), h('span', { class: 'dim' }, stats.microsoft_login ? t('security_data.tokens_stored', { count: stats.tokens }) : t('security_data.microsoft_sign_in_is_off_so'))),
      button({ label: t('security_data.forget_sign_ins'), icon: 'lock', onclick: clearTokens, disabled: !stats.tokens })),
    h('div', { class: 'list-row sec-tool' }, h('div', { class: 'list-main' }, h('strong', {}, t('security_data.diagnostics')), h('span', { class: 'dim' }, t('security_data.a_zip_with_logs_and_system'))),
      button({ label: t('security_data.export_diagnostics'), icon: 'download', onclick: previewDialog })))));
}
