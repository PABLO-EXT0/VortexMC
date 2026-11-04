// Settings > Setup: the data folder, and a way to run the first-run setup again.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { field } from '../../components/controls.js';
import { dataFolderPanel } from '../../components/datafolder.js';
import { openWizard } from '../../components/wizard/index.js';
import { toast } from '../../components/toast.js';

export function setupSection() {
  const again = async (e) => {
    e.currentTarget.disabled = true;
    try {
      openWizard(await api.restart_onboarding(), { onFinished: (target) => { if (target) location.hash = '#' + target; } });
    } catch (err) { toast.error(err.message || String(err)); }
    e.currentTarget.disabled = false;
  };
  return h('section', { class: 'card', id: 'setup' }, h('h2', { class: 'section-title' }, 'Setup'),
    h('div', { class: 'settings-body' },
      field('Data folder', dataFolderPanel(), 'Where instances, worlds, backups and game files are kept. A change applies after a restart and moves nothing.'),
      field('First-run setup', h('button', { class: 'btn', type: 'button', onclick: again }, icon('sparkles'), 'Run setup again'),
        'Walks through the look, data folder, player name and first instance again. Nothing you already made is touched.')));
}
