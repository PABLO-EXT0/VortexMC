// Gallery > Overlays: modal, wide modal, drawer, sheet, confirm, toasts (live and pinned), tooltips.
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { button, iconButton, tooltip } from '../../components/ui.js';
import { openDialog, confirmDialog } from '../../components/dialog.js';
import { formField, select, toggle } from '../../components/controls.js';
import { toast } from '../../components/toast.js';
import { block, caption, noop } from './kit.js';
import { t } from '../../i18n.js';

function renameBody() {
  return h('div', { class: 'stack' },
    formField({ label: t('gx.instance_name'), id: 'gx-dlg-name', control: h('input', { class: 'input', value: t('gx.fabulous_survival') }) }),
    h('p', { class: 'dim t-small' }, t('gx.rename_note')));
}

function settingsBody() {
  return h('div', { class: 'stack' },
    formField({ label: t('common.memory'), id: 'gx-dlg-mem', control: h('input', { class: 'input', value: '6144' }), hint: t('gx.memory_hint') }),
    h('div', { class: 'row between' }, h('span', {}, t('gx.minimize_while_playing')), toggle({ name: 'gx-dlg-min', label: t('gx.minimize_while_playing'), checked: true, onChange: noop })),
    h('div', { class: 'field' }, h('span', { class: 'field-label' }, t('discover_filters.loader')),
      select({ name: 'gx-dlg-loader', label: t('discover_filters.loader'), value: 'fabric', options: [['fabric', t('common.fabric')], ['quilt', t('gx.quilt')]], onChange: noop })));
}

function dialogs() {
  const open = (shape, title, body, primary) => () => {
    let dlg = null;
    dlg = openDialog({ title, body: body(), shape, actions: [
      button({ label: t('common.cancel'), onclick: () => dlg.close() }), button({ label: primary, variant: 'primary', onclick: () => dlg.close() })] });
  };
  return block(t('gx.dialogs'), t('gx.dialogs_note'),
    h('div', { class: 'row' },
      button({ label: t('gx.rename'), icon: 'pencil', onclick: open('modal', t('gx.rename_instance'), renameBody, t('gx.rename')) }),
      button({ label: t('gx.instance_settings'), icon: 'settings', onclick: open('wide', t('gx.instance_settings'), settingsBody, t('gx.save')) }),
      button({ label: t('gx.drawer'), icon: 'sliders-horizontal', onclick: open('drawer', t('gx.instance_settings'), settingsBody, t('gx.save')) }),
      button({ label: t('gx.sheet'), icon: 'layers', onclick: open('sheet', t('gx.rename_instance'), renameBody, t('gx.rename')) }),
      button({ label: t('gx.delete_world'), icon: 'trash-2', variant: 'danger-quiet',
        onclick: () => confirmDialog({ title: t('gx.delete_world_title'), body: t('gx.delete_world_body'), confirm: t('common.delete'), danger: true }) })));
}

// Pinned toasts: drawn in the page with no timer, one per kind.
function pinned(kind, iconName, text, action) {
  return h('div', { class: `toast ${kind} gx-toast` },
    h('span', { class: 'toast-icon' }, icon(iconName)), h('div', { class: 'toast-body' }, text),
    action ? h('button', { class: 'btn btn-sm', type: 'button' }, action) : null,
    iconButton({ icon: 'x', label: t('toast.dismiss'), size: 'sm' }));
}

function toasts() {
  return block(t('gx.toasts'), t('gx.toasts_note'),
    h('div', { class: 'row' },
      button({ label: t('gx.info'), onclick: () => toast.info(t('gx.copied')) }),
      button({ label: t('gx.success_undo'), onclick: () => toast.success(t('gx.mod_removed'), { label: t('gx.undo'), onclick: () => toast.info(t('gx.mod_restored')) }) }),
      button({ label: t('gx.warning'), onclick: () => toast.warning(t('gx.low_memory')) }),
      button({ label: t('gx.error'), onclick: () => toast.error(t('gx.download_failed')) })),
    caption(t('gx.pinned_toasts')),
    h('div', { class: 'gx-toasts' },
      pinned('info', 'info', t('gx.copied')),
      pinned('success', 'circle-check', t('gx.mod_removed'), t('gx.undo')),
      pinned('warning', 'triangle-alert', t('gx.low_memory')),
      pinned('error', 'circle-x', t('gx.download_failed'))));
}

function tips() {
  const tool = (name, label) => tooltip(h('button', { class: 'btn btn-ghost btn-icon', type: 'button', 'aria-label': label }, icon(name)), label);
  return block(t('gx.tooltips'), t('gx.tooltips_note'),
    h('div', { class: 'row gx-toolbar', role: 'toolbar', 'aria-label': t('gx.toolbar') },
      tool('play', t('common.play')), tool('folder-open', t('gx.open_folder')), tool('copy', t('gx.copy_path')), tool('terminal', t('gx.show_console')),
      tool('refresh-cw', t('gx.check_updates')), tool('trash-2', t('common.delete'))),
    h('p', { class: 'dim t-small' }, t('gx.tooltip_edge_note')));
}

export default () => [dialogs(), toasts(), tips()];
