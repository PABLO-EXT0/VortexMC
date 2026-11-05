import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { toast } from '../../components/toast.js';
import { newInstanceDialog } from '../instances/lazy.js';
import { t } from '../../i18n.js';

const tile = (name, title, text, props) => h(props.href ? 'a' : 'button', { class: 'action-tile', type: props.href ? null : 'button', ...props },
  h('span', { class: 'folder-icon', 'aria-hidden': 'true' }, icon(name)), h('span', { class: 'action-text' }, h('strong', {}, title), h('span', { class: 'dim' }, text)));

export function quickActions() {
  return h('section', { class: 'action-grid', 'aria-label': t('home_actions.quick_actions') },
    tile('plus', t('common.new_instance'), t('home_actions.pick_a_version_and_a_loader'), { onclick: () => newInstanceDialog() }),
    tile('compass', t('common.discover'), t('home_actions.mods_modpacks_shaders_and_more'), { href: '#/discover' }),
    tile('folder', t('common.data_folder'), t('home_actions.instances_worlds_and_backups'), { onclick: () => api.open_folder('data').catch((e) => toast.error(e.message)) }));
}
