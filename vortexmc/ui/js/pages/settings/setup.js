// Settings > Setup: the data folder, and a way to run the first-run setup again.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { field } from '../../components/controls.js';
import { dataFolderPanel } from '../../components/datafolder.js';
import { openWizard } from '../../components/wizard/index.js';
import { toast } from '../../components/toast.js';
import { t } from '../../i18n.js';

export function setupSection() {
  const again = async (e) => {
    e.currentTarget.disabled = true;
    try {
      openWizard(await api.restart_onboarding(), { onFinished: (target) => { if (target) location.hash = '#' + target; } });
    } catch (err) { toast.error(err.message || String(err)); }
    e.currentTarget.disabled = false;
  };
  return h('section', { class: 'card', id: 'setup' }, h('h2', { class: 'section-title' }, t('settings_setup.setup')),
    h('div', { class: 'settings-body' },
      field(t('common.data_folder'), dataFolderPanel(), t('settings_setup.where_instances_worlds_backups_and_game')),
      field(t('settings_setup.first_run_setup'), h('button', { class: 'btn', type: 'button', onclick: again }, icon('sparkles'), t('settings_setup.run_setup_again')),
        t('settings_setup.walks_through_the_look_data_folder'))));
}
