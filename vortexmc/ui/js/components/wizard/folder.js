import { api } from '../../api.js';
import { h } from '../dom.js';
import { icon } from '../icons.js';
import { dataFolderPanel } from '../datafolder.js';
import { t } from '../../i18n.js';

// If the folder changes, everything made after this point would land in the old one. So with a new folder chosen the only
// way forward is a restart, and the setup comes back on the next step.
export function folderStep(root, ctx) {
  const restart = () => api.set_onboarding_step('profile');
  const onState = (view) => {
    if (view.pending) ctx.footer({ primary: { label: t('wizard_folder.restart_now'), icon: icon('refresh-cw'), onclick: () => panel.restart() } });
    else ctx.footer({ primary: { label: t('wizard_folder.use_this_folder'), onclick: ctx.next } });
  };
  const panel = dataFolderPanel({ onRestart: restart, onState });
  root.append(h('div', { class: 'stack' }, h('h2', { class: 't-title', tabindex: '-1' }, t('wizard_folder.where_should_files_go')),
    h('p', { class: 'dim' }, t('wizard_folder.game_files_instances_worlds_and_backups'))), panel);
  ctx.footer({ primary: { label: t('wizard_folder.use_this_folder'), onclick: ctx.next } });
}
