// Asks before a risky setting is saved: a custom Java program, raw JVM arguments. The backend raises confirm_required with
// the reasons (details.risks); this shows them and resolves true only on an explicit yes.
import { h } from './dom.js';
import { openDialog } from './dialog.js';
import { banner } from './ui.js';
import { t } from '../i18n.js';

export function confirmRisks(risks) {
  return new Promise((resolve) => {
    let answer = false;
    const red = risks.some((r) => r.level === 'red');
    const blocks = risks.map((r) => banner({ kind: r.level === 'red' ? 'danger' : 'warning', title: r.title,
      body: h('div', { class: 'stack' }, h('span', {}, r.detail), r.value ? h('code', { class: 'risk-value' }, r.value) : null,
        r.args?.length ? h('ul', { class: 'health-list' }, r.args.map((a) => h('li', {}, h('code', {}, a.arg), h('span', { class: 'dim' }, ` ${a.reason}`)))) : null) }));
    const dlg = openDialog({ title: red ? t('risk.this_can_run_code_you_did') : t('risk.change_a_launch_setting'), wide: true,
      body: h('div', { class: 'stack' }, ...blocks, h('p', { class: 'dim' }, t('risk.only_continue_if_you_know_where'))),
      actions: [h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, t('common.cancel')),
        h('button', { class: `btn ${red ? 'btn-danger' : 'btn-primary'}`, type: 'button', onclick: () => { answer = true; dlg.close(); } }, red ? t('risk.use_it_anyway') : t('risk.save_the_change'))] });
    dlg.el.addEventListener('close', () => resolve(answer));
  });
}
