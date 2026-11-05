// Gallery > Feedback and data: banners, badges, progress, skeletons, states, dialogs, menus, tables.
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { button, badge, banner, progressBar, skeletonLines } from '../../components/ui.js';
import { openDialog, confirmDialog } from '../../components/dialog.js';
import { toast } from '../../components/toast.js';
import { emptyState } from '../../components/states.js';
import { block } from './foundations.js';
import { t } from '../../i18n.js';

const label = (text) => h('div', { class: 't-eyebrow' }, text);

function banners() {
  return block(t('design_feedback.banners_and_badges'),
    h('div', { class: 'stack' },
      banner({ kind: 'info', title: t('design_feedback.java_21_will_be_downloaded'), body: t('design_feedback.about_45_mb_once') }),
      banner({ kind: 'success', title: t('common.installed'), body: t('design_feedback.sodium_0_6_and_2_required') }),
      banner({ kind: 'warning', title: t('design_feedback.this_mod_is_for_minecraft_1'), body: t('design_feedback.it_may_not_load_on_1'), actions: [button({ label: t('design_feedback.install_anyway'), size: 'sm' })] }),
      banner({ kind: 'danger', title: t('design_feedback.could_not_reach_modrinth'), body: t('design_feedback.check_your_connection_and_try_again'), actions: [button({ label: t('common.try_again'), icon: 'refresh-cw', size: 'sm' })] })),
    h('div', { class: 'row' }, badge(t('common.default')), badge(t('common.running'), 'ok', { dot: true }), badge(t('design_feedback.update'), 'warn'), badge(t('common.crashed'), 'bad'), badge(t('design_feedback.new'), 'info'), badge(t('common.fabric'), 'accent')));
}

function progress() {
  const failed = progressBar(0.7);
  failed.classList.add('is-error');
  return block(t('design_feedback.progress_and_loading'),
    label(t('design_feedback.determinate_indeterminate_error')), h('div', { class: 'stack' }, progressBar(0.35), progressBar(null), failed),
    label(t('design_feedback.skeletons')), h('div', { class: 'row gx-skeletons' }, h('div', { class: 'skeleton sk-circle' }), h('div', { class: 'gx-grow' }, skeletonLines(3))),
    label(t('design_feedback.busy_button')), h('div', { class: 'row' }, button({ label: t('design_feedback.installing'), variant: 'primary', busy: true })));
}

function overlays() {
  const dialog = () => {
    const dlg = openDialog({ title: t('design_feedback.rename_instance'), body: h('p', { class: 'dim' }, t('design_feedback.a_dialog_with_a_header_body')),
      actions: [button({ label: t('common.cancel'), onclick: () => dlg.close() }), button({ label: t('design_feedback.rename'), variant: 'primary', onclick: () => dlg.close() })] });
  };
  const popover = h('div', { class: 'popover gx-popover', role: 'menu' },
    h('button', { class: 'menu-item', role: 'menuitemradio', 'aria-checked': 'true', type: 'button' }, icon('user'), t('design_feedback.steve')),
    h('button', { class: 'menu-item', role: 'menuitemradio', 'aria-checked': 'false', type: 'button' }, icon('user'), t('design_feedback.alex')),
    h('hr', { class: 'menu-sep' }),
    h('button', { class: 'menu-item danger', role: 'menuitem', type: 'button' }, icon('trash-2'), t('design_feedback.remove_account')),
    h('button', { class: 'menu-item', role: 'menuitem', type: 'button', disabled: true }, icon('lock'), t('design_feedback.disabled_item')));
  return block(t('design_feedback.dialogs_toasts_and_menus'),
    h('div', { class: 'row' },
      button({ label: t('design_feedback.open_dialog'), onclick: dialog }),
      button({ label: t('design_feedback.confirm_dialog'), onclick: () => confirmDialog({ title: t('design_feedback.delete_world'), body: t('design_feedback.this_cannot_be_undone'), confirm: t('common.delete'), danger: true }) }),
      button({ label: t('design_feedback.info_toast'), onclick: () => toast.info(t('design_feedback.copied_to_clipboard')) }),
      button({ label: t('design_feedback.success_toast'), onclick: () => toast.success(t('design_feedback.instance_created')) }),
      button({ label: t('design_feedback.error_toast'), onclick: () => toast.error(t('design_feedback.could_not_write_the_file')) })),
    popover);
}

function data() {
  const rows = [[t('design_feedback.sodium'), '0.6.0', '1.2 MB'], [t('design_feedback.lithium'), '0.14.3', '640 kB'], [t('design_feedback.iris'), '1.8.1', '3.4 MB']];
  return block(t('design_feedback.data'),
    h('table', { class: 'table' }, h('thead', {}, h('tr', {}, h('th', {}, t('design_feedback.mod')), h('th', {}, t('common.version')), h('th', { class: 'num' }, t('design_feedback.size')))),
      h('tbody', {}, rows.map(([a, b, c]) => h('tr', {}, h('td', {}, a), h('td', { class: 'dim' }, b), h('td', { class: 'num' }, c))))),
    h('div', { class: 'list' }, rows.map(([a, b]) => h('div', { class: 'list-row' }, icon('puzzle'), h('div', { class: 'list-main' }, h('span', {}, a), h('span', { class: 'dim t-small' }, b)), badge(t('design_feedback.enabled'), 'ok')))),
    h('dl', { class: 'kv' }, h('dt', {}, t('design_feedback.java')), h('dd', {}, '21.0.4'), h('dt', {}, t('common.memory')), h('dd', {}, '4096 MB')),
    h('div', { class: 'row' }, h('span', { class: 'kbd' }, t('design_feedback.ctrl')), h('span', { class: 'kbd' }, 'K'), h('span', { class: 'dim' }, t('design_feedback.opens_the_command_palette'))));
}

function states() {
  return block(t('design_feedback.empty_and_error_states'),
    emptyState({ title: t('design_feedback.no_instances_yet'), body: t('design_feedback.create_one_pick_a_minecraft_version'), iconName: 'box', action: button({ label: t('common.new_instance'), icon: 'plus', variant: 'primary' }) }),
    emptyState({ title: t('design_feedback.something_went_wrong'), body: t('design_feedback.the_version_list_could_not_be'), iconName: 'triangle-alert', tone: 'danger', action: button({ label: t('common.try_again'), icon: 'refresh-cw' }) }));
}

export default () => [banners(), progress(), overlays(), data(), states()];
