// Gallery > Feedback and data: banners, badges, progress, skeletons, states, dialogs, menus, tables.
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { button, badge, banner, progressBar, skeletonLines } from '../../components/ui.js';
import { openDialog, confirmDialog } from '../../components/dialog.js';
import { toast } from '../../components/toast.js';
import { emptyState } from '../../components/states.js';
import { block } from './foundations.js';

const label = (text) => h('div', { class: 't-eyebrow' }, text);

function banners() {
  return block('Banners and badges',
    h('div', { class: 'stack' },
      banner({ kind: 'info', title: 'Java 21 will be downloaded', body: 'About 45 MB, once.' }),
      banner({ kind: 'success', title: 'Installed', body: 'Sodium 0.6 and 2 required mods.' }),
      banner({ kind: 'warning', title: 'This mod is for Minecraft 1.20', body: 'It may not load on 1.21.', actions: [button({ label: 'Install anyway', size: 'sm' })] }),
      banner({ kind: 'danger', title: 'Could not reach Modrinth', body: 'Check your connection and try again.', actions: [button({ label: 'Try again', icon: 'refresh-cw', size: 'sm' })] })),
    h('div', { class: 'row' }, badge('Default'), badge('Running', 'ok', { dot: true }), badge('Update', 'warn'), badge('Crashed', 'bad'), badge('New', 'info'), badge('Fabric', 'accent')));
}

function progress() {
  const failed = progressBar(0.7);
  failed.classList.add('is-error');
  return block('Progress and loading',
    label('Determinate, indeterminate, error'), h('div', { class: 'stack' }, progressBar(0.35), progressBar(null), failed),
    label('Skeletons'), h('div', { class: 'row gx-skeletons' }, h('div', { class: 'skeleton sk-circle' }), h('div', { class: 'gx-grow' }, skeletonLines(3))),
    label('Busy button'), h('div', { class: 'row' }, button({ label: 'Installing', variant: 'primary', busy: true })));
}

function overlays() {
  const dialog = () => {
    const dlg = openDialog({ title: 'Rename instance', body: h('p', { class: 'dim' }, 'A dialog with a header, body and actions.'),
      actions: [button({ label: 'Cancel', onclick: () => dlg.close() }), button({ label: 'Rename', variant: 'primary', onclick: () => dlg.close() })] });
  };
  const popover = h('div', { class: 'popover gx-popover', role: 'menu' },
    h('button', { class: 'menu-item', role: 'menuitemradio', 'aria-checked': 'true', type: 'button' }, icon('user'), 'Steve'),
    h('button', { class: 'menu-item', role: 'menuitemradio', 'aria-checked': 'false', type: 'button' }, icon('user'), 'Alex'),
    h('hr', { class: 'menu-sep' }),
    h('button', { class: 'menu-item danger', role: 'menuitem', type: 'button' }, icon('trash-2'), 'Remove account'),
    h('button', { class: 'menu-item', role: 'menuitem', type: 'button', disabled: true }, icon('lock'), 'Disabled item'));
  return block('Dialogs, toasts and menus',
    h('div', { class: 'row' },
      button({ label: 'Open dialog', onclick: dialog }),
      button({ label: 'Confirm dialog', onclick: () => confirmDialog({ title: 'Delete world?', body: 'This cannot be undone.', confirm: 'Delete', danger: true }) }),
      button({ label: 'Info toast', onclick: () => toast.info('Copied to clipboard') }),
      button({ label: 'Success toast', onclick: () => toast.success('Instance created') }),
      button({ label: 'Error toast', onclick: () => toast.error('Could not write the file') })),
    popover);
}

function data() {
  const rows = [['Sodium', '0.6.0', '1.2 MB'], ['Lithium', '0.14.3', '640 kB'], ['Iris', '1.8.1', '3.4 MB']];
  return block('Data',
    h('table', { class: 'table' }, h('thead', {}, h('tr', {}, h('th', {}, 'Mod'), h('th', {}, 'Version'), h('th', { class: 'num' }, 'Size'))),
      h('tbody', {}, rows.map(([a, b, c]) => h('tr', {}, h('td', {}, a), h('td', { class: 'dim' }, b), h('td', { class: 'num' }, c))))),
    h('div', { class: 'list' }, rows.map(([a, b]) => h('div', { class: 'list-row' }, icon('puzzle'), h('div', { class: 'list-main' }, h('span', {}, a), h('span', { class: 'dim t-small' }, b)), badge('Enabled', 'ok')))),
    h('dl', { class: 'kv' }, h('dt', {}, 'Java'), h('dd', {}, '21.0.4'), h('dt', {}, 'Memory'), h('dd', {}, '4096 MB')),
    h('div', { class: 'row' }, h('span', { class: 'kbd' }, 'Ctrl'), h('span', { class: 'kbd' }, 'K'), h('span', { class: 'dim' }, 'opens the command palette')));
}

function states() {
  return block('Empty and error states',
    emptyState({ title: 'No instances yet', body: 'Create one, pick a Minecraft version, and press Play.', iconName: 'box', action: button({ label: 'New instance', icon: 'plus', variant: 'primary' }) }),
    emptyState({ title: 'Something went wrong', body: 'The version list could not be loaded.', iconName: 'triangle-alert', tone: 'danger', action: button({ label: 'Try again', icon: 'refresh-cw' }) }));
}

export default () => [banners(), progress(), overlays(), data(), states()];
