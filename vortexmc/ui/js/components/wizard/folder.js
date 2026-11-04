import { api } from '../../api.js';
import { h } from '../dom.js';
import { icon } from '../icons.js';
import { dataFolderPanel } from '../datafolder.js';

// If the folder changes, everything made after this point would land in the old one. So with a new folder chosen the only
// way forward is a restart, and the setup comes back on the next step.
export function folderStep(root, ctx) {
  const restart = () => api.set_onboarding_step('profile');
  const onState = (view) => {
    if (view.pending) ctx.footer({ primary: { label: 'Restart now', icon: icon('refresh-cw'), onclick: () => panel.restart() } });
    else ctx.footer({ primary: { label: 'Use this folder', onclick: ctx.next } });
  };
  const panel = dataFolderPanel({ onRestart: restart, onState });
  root.append(h('div', { class: 'stack' }, h('h2', { class: 't-title', tabindex: '-1' }, 'Where should files go?'),
    h('p', { class: 'dim' }, 'Game files, instances, worlds and backups are kept in one folder. The default is fine for most people. Pick another drive if this one is short on space.')), panel);
  ctx.footer({ primary: { label: 'Use this folder', onclick: ctx.next } });
}
