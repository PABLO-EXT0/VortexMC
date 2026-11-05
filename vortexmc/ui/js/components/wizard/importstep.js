// First-run setup: offers the import wizard when another launcher is on this computer. Optional: Continue moves on.
import { api } from '../../api.js';
import { h } from '../dom.js';
import { icon } from '../icons.js';
import { banner, skeletonLines } from '../ui.js';
import { t } from '../../i18n.js';

export function importStep(root, ctx) {
  root.append(h('div', { class: 'stack' }, h('h2', { class: 't-title', tabindex: '-1' }, t('wizard_import.bring_your_instances')),
    h('p', { class: 'dim' }, t('wizard_import.copied_never_changed'))));
  const body = h('div', { class: 'stack-lg' }, skeletonLines(2));
  root.append(body);
  ctx.footer({ primary: { label: t('common.continue'), onclick: ctx.next } });

  const open = async () => {
    const { importWizard } = await import('../../pages/instances/importwizard.js');
    const made = await importWizard();
    if (made) { ctx.shared.instance = made; ctx.next(); }
  };
  const action = () => h('button', { class: 'btn', type: 'button', onclick: () => open().catch(ctx.fail) }, icon('folder-open'), t('wizard_import.import_instances'));

  api.list_import_sources().then(({ sources }) => {
    const usable = sources.filter((s) => !s.problem);
    const launchers = [...new Set(usable.map((s) => s.launcher))].join(', ');
    body.replaceChildren(usable.length
      ? h('div', { class: 'card row between' }, h('div', {}, h('strong', {}, t('wizard_import.found', { count: usable.length })), h('p', { class: 'dim' }, launchers)), action())
      : h('div', { class: 'card row between' }, h('p', { class: 'dim' }, t('wizard_import.nothing_found')), action()));
  }, (e) => {
    body.replaceChildren(banner({ kind: 'warning', title: t('wizard_import.could_not_look'), body: e.message }));
  });
}
