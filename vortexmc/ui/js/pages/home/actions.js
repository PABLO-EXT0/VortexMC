import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { toast } from '../../components/toast.js';
import { newInstanceDialog } from '../instances/new.js';

const tile = (name, title, text, props) => h(props.href ? 'a' : 'button', { class: 'action-tile', type: props.href ? null : 'button', ...props },
  h('span', { class: 'folder-icon', 'aria-hidden': 'true' }, icon(name)), h('span', { class: 'action-text' }, h('strong', {}, title), h('span', { class: 'dim' }, text)));

export function quickActions() {
  return h('section', { class: 'action-grid', 'aria-label': 'Quick actions' },
    tile('plus', 'New instance', 'Pick a version and a loader', { onclick: () => newInstanceDialog() }),
    tile('compass', 'Discover', 'Mods, modpacks, shaders and more', { href: '#/discover' }),
    tile('folder', 'Data folder', 'Instances, worlds and backups', { onclick: () => api.open_folder('data').catch((e) => toast.error(e.message)) }));
}
