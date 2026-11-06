// Gallery > Menus: dropdown menus, submenus, check and radio items, context menu, long list with search, popover,
// and a menu drawn open with every row state pinned.
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { button } from '../../components/ui.js';
import { contextMenu, menuButton, openPopover } from '../../components/menu.js';
import { toast } from '../../components/toast.js';
import { block, caption } from './kit.js';
import { t } from '../../i18n.js';

const say = (text) => () => toast.info(text);

function instanceItems() {
  return [
    { label: t('common.play'), icon: 'play', hint: t('gx.key_enter'), onSelect: say(t('gx.launching')) },
    { label: t('gx.open_folder'), icon: 'folder-open', hint: 'Ctrl+O', onSelect: say(t('gx.open_folder')) },
    { label: t('gx.copy_path'), icon: 'copy', onSelect: say(t('gx.copied')) },
    { separator: true },
    { label: t('gx.move_to_group'), icon: 'layers', items: [
      { label: t('gx.group_survival'), radio: true, checked: true }, { label: t('gx.group_modded'), radio: true, checked: false }, { label: t('gx.group_tests'), radio: true, checked: false }] },
    { label: t('gx.show_on_home'), checked: true, keepOpen: true },
    { label: t('gx.repair'), icon: 'wrench', disabled: true },
    { separator: true },
    { label: t('gx.delete_instance'), icon: 'trash-2', danger: true, onSelect: say(t('gx.moved_to_trash')) },
  ];
}

function sortItems() {
  return [{ group: t('gx.sort_by') },
    ...[['played', t('gx.last_played')], ['name', t('gx.name')], ['created', t('gx.created')], ['time', t('gx.time_played')]].map(([id, label], i) => ({ id, label, radio: true, checked: i === 0 })),
    { separator: true }, { group: t('gx.show') },
    { label: t('gx.running_first'), checked: true, keepOpen: true }, { label: t('gx.hide_broken'), checked: false, keepOpen: true }];
}

const VERSIONS = Array.from({ length: 24 }, (_, i) => `1.${21 - Math.floor(i / 3)}.${(3 - (i % 3))}`);

function dropdowns() {
  const more = button({ label: t('gx.instance_actions'), icon: 'ellipsis' });
  menuButton(more, instanceItems, { label: t('gx.instance_actions') });
  const sort = button({ label: t('gx.sort'), icon: 'arrow-up', variant: 'ghost' });
  menuButton(sort, sortItems, { label: t('gx.sort') });
  const long = button({ label: t('common.minecraft_version'), icon: 'chevron-down' });
  menuButton(long, () => VERSIONS.map((v, i) => ({ label: v, meta: i % 3 === 0 ? t('gx.release') : null, onSelect: say(v), keywords: [v.replace(/\./g, ' ')] })), { label: t('common.minecraft_version') });
  const pop = button({ label: t('gx.whats_this'), icon: 'circle-help', variant: 'ghost' });
  pop.addEventListener('click', () => openPopover({ anchor: pop, label: t('gx.whats_this'), content: h('div', { class: 'popover-panel gx-pop' },
    h('div', { class: 'popover-title' }, t('gx.popover_title')), h('p', { class: 'dim t-small' }, t('gx.popover_text')),
    h('div', { class: 'row' }, button({ label: t('gx.got_it'), size: 'sm', variant: 'primary' }))) }));
  return block(t('gx.menus'), t('gx.menus_note'),
    h('div', { class: 'row' }, more, sort, long, pop));
}

function context() {
  const area = h('div', { class: 'gx-context', tabindex: '0', role: 'button', 'aria-label': t('gx.context_area_label') },
    icon('box', 24), h('span', {}, t('gx.fabulous_survival')), h('span', { class: 'dim t-small' }, t('gx.context_hint')));
  contextMenu(area, instanceItems, { label: t('gx.instance_actions') });
  return block(t('gx.context_menu'), t('gx.context_note'), area);
}

// A menu drawn in place with each row state pinned, so the states can be compared in every theme.
function specimen() {
  const row = (label, { cls = '', iconName, hint, mark, role = 'menuitem', checked, disabled, danger, sub } = {}) =>
    h('div', { class: `menu-item ${cls}${danger ? ' danger' : ''}`, role, 'aria-checked': checked == null ? null : String(checked), 'aria-disabled': disabled ? 'true' : null },
      mark ? h('span', { class: 'menu-item-mark' }, icon('check')) : null, iconName ? icon(iconName) : null,
      h('span', { class: 'menu-item-text' }, h('span', { class: 'menu-item-label' }, label)),
      hint ? h('span', { class: 'menu-item-hint' }, hint) : null, sub ? h('span', { class: 'menu-item-more' }, icon('chevron-right')) : null);
  const menu = h('div', { class: 'menu gx-menu-static', role: 'menu', 'aria-label': t('gx.menu_states') }, h('div', { class: 'menu-scroll' },
    h('div', { class: 'menu-group' }, t('gx.menu_states')),
    row(t('gx.state_default'), { iconName: 'play', hint: t('gx.key_enter') }),
    row(t('gx.state_hover'), { cls: 'is-hover', iconName: 'folder-open' }),
    row(t('gx.state_pressed'), { cls: 'is-active', iconName: 'copy' }),
    row(t('gx.state_keyboard'), { cls: 'is-current gx-kb', iconName: 'layers', sub: true }),
    row(t('gx.state_checked'), { mark: true, role: 'menuitemcheckbox', checked: true }),
    row(t('gx.state_unchecked'), { mark: true, role: 'menuitemcheckbox', checked: false }),
    row(t('gx.state_disabled'), { iconName: 'wrench', disabled: true }),
    h('hr', { class: 'menu-sep' }),
    row(t('gx.danger'), { iconName: 'trash-2', danger: true })));
  return block(t('gx.menu_states'), t('gx.menu_states_note'), h('div', { class: 'gx-menus' }, menu,
    h('div', { class: 'stack gx-grow' }, caption(t('gx.keyboard')), h('ul', { class: 'gx-keys' },
      [t('gx.keys_arrows'), t('gx.keys_type'), t('gx.keys_enter'), t('gx.keys_right'), t('gx.keys_esc')].map((k) => h('li', {}, k))))));
}

export default () => [dropdowns(), context(), specimen()];
