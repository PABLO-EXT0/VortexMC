// Gallery > Shell: what the app frame does that the other tabs cannot show. The rail and the top bar are around this
// page; these controls drive them, and the title bar is previewed here because it needs a restart in the app.
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { button } from '../../components/ui.js';
import { openDialog } from '../../components/dialog.js';
import { toast } from '../../components/toast.js';
import { showShortcuts } from '../../components/shortcuts.js';
import { setRailCompact } from '../../components/rail.js';
import { currentUi } from '../../theme.js';
import { block } from './kit.js';
import { t } from '../../i18n.js';

const titlebar = () => h('div', { class: 'titlebar gx-titlebar' },
  h('div', { class: 'titlebar-drag' }, h('span', { class: 'brand-mark', 'aria-hidden': 'true' }), h('span', { class: 'titlebar-name' }, t('shell.app_name'))),
  h('div', { class: 'titlebar-controls', 'aria-hidden': 'true' }, ['minus', 'square', 'x'].map((name) =>
    h('span', { class: `btn btn-ghost btn-icon window-btn${name === 'x' ? ' window-close' : ''}` }, icon(name, 16)))));

function toastOverDialog() {
  const dlg = openDialog({ title: t('gx.shell_dialog_title'), body: h('p', { class: 'dim' }, t('gx.shell_dialog_body')),
    actions: [h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, t('common.close'))] });
  toast.success(t('gx.shell_repeat_msg'));
}

export default () => [
  block(t('gx.shell_nav'), t('gx.shell_nav_note'), h('div', { class: 'row' },
    button({ label: t('gx.shell_toggle_rail'), onclick: () => setRailCompact(!currentUi().nav_compact) }))),
  block(t('gx.shell_titlebar'), t('gx.shell_titlebar_note'), titlebar()),
  block(t('gx.shell_toasts'), h('div', { class: 'row' },
    button({ label: t('gx.shell_repeat'), onclick: () => { toast.info(t('gx.shell_repeat_msg')); toast.info(t('gx.shell_repeat_msg')); } }),
    button({ label: t('gx.shell_over_dialog'), onclick: toastOverDialog }))),
  block(t('gx.shell_palette'), h('div', { class: 'row' },
    button({ label: t('gx.shell_open_palette'), onclick: () => import('../../components/palette.js').then((m) => m.openPalette({ showShortcuts })) }))),
];
