// Gallery > Controls: buttons in every state, then fields and choices (fields.js, choices.js).
import { h } from '../../components/dom.js';
import { button, iconButton, setButtonState, splitButton, toggleButton, tooltip } from '../../components/ui.js';
import { toast } from '../../components/toast.js';
import { block, caption, force, states } from './kit.js';
import fields from './fields.js';
import choices from './choices.js';
import { t } from '../../i18n.js';

const VARIANTS = () => [['primary', t('gx.primary')], ['secondary', t('gx.secondary')], ['ghost', t('gx.ghost')], ['danger', t('gx.danger')], ['danger-quiet', t('gx.danger_quiet')]];

function stateCells(variant, label) {
  const b = (extra = {}) => button({ label, variant, icon: variant === 'danger' || variant === 'danger-quiet' ? 'trash-2' : 'download', ...extra });
  const progress = b(); setButtonState(progress, { progress: 0.62 });
  const done = b(); setButtonState(done, 'success');
  clearTimeout(done._vxStateTimer);
  return states([
    [t('gx.state_default'), b()], [t('gx.state_hover'), force(b(), 'is-hover')], [t('gx.state_focus'), force(b(), 'is-focus')],
    [t('gx.state_pressed'), force(b(), 'is-active')], [t('gx.state_disabled'), b({ disabled: true })], [t('gx.state_busy'), b({ busy: true })],
    [t('gx.state_progress'), progress], [t('gx.state_success'), done],
  ]);
}

function matrix() {
  return block(t('gx.buttons'), t('gx.buttons_note'),
    ...VARIANTS().flatMap(([v, name]) => [caption(name), stateCells(v, v === 'danger' || v === 'danger-quiet' ? t('gx.delete_world') : t('gx.install'))]));
}

// A real flow: press it and it goes busy, fills, then lands on a check. Second press fails with a nudge.
function liveButtons() {
  let round = 0;
  const run = (btn) => async () => {
    round += 1;
    setButtonState(btn, 'busy');
    await new Promise((r) => setTimeout(r, 500));
    for (const p of [0.2, 0.45, 0.7, 1]) { setButtonState(btn, { progress: p }); await new Promise((r) => setTimeout(r, 260)); }
    if (round % 2) { setButtonState(btn, 'success'); toast.success(t('gx.sodium_installed')); }
    else { setButtonState(btn, 'idle'); setButtonState(btn, 'error'); toast.error(t('gx.download_failed')); }
  };
  const install = button({ label: t('gx.install_sodium'), icon: 'download', variant: 'primary' });
  install.addEventListener('click', run(install));
  const split = splitButton({ label: t('common.play'), icon: 'play', onclick: () => toast.info(t('gx.launching')), moreLabel: t('gx.launch_options'), items: [
    { group: t('gx.instance') },
    { label: t('gx.fabulous_survival'), meta: t('gx.fabric_1_21'), radio: true, checked: true },
    { label: t('gx.creative_flat'), meta: t('gx.vanilla_1_21'), radio: true, checked: false },
    { separator: true },
    { label: t('gx.quick_play_world'), icon: 'globe', items: [{ label: t('gx.world_meadow') }, { label: t('gx.world_skyblock') }] },
    { label: t('gx.open_folder'), icon: 'folder-open', hint: 'Ctrl+O' },
  ] });
  return block(t('gx.buttons_in_use'), t('gx.buttons_in_use_note'),
    h('div', { class: 'row' }, install, split),
    caption(t('gx.sizes')),
    h('div', { class: 'row' }, ['sm', 'md', 'lg'].map((s) => button({ label: t('gx.size_name', { s }), size: s, variant: s === 'lg' ? 'primary' : 'secondary' }))),
    caption(t('gx.icon_buttons')),
    h('div', { class: 'row' },
      iconButton({ icon: 'settings', label: t('common.settings'), tip: true }), iconButton({ icon: 'copy', label: t('gx.copy_path'), variant: 'secondary', tip: true }),
      iconButton({ icon: 'folder-open', label: t('gx.open_folder'), variant: 'secondary', tip: true }), iconButton({ icon: 'trash-2', label: t('common.delete'), variant: 'danger', tip: true }),
      iconButton({ icon: 'refresh-cw', label: t('gx.check_updates'), size: 'sm', tip: true })),
    caption(t('gx.toggle_buttons')),
    h('div', { class: 'row' },
      toggleButton({ label: t('gx.show_snapshots'), icon: 'eye', pressed: true }), toggleButton({ label: t('gx.only_installed'), icon: 'check' }),
      tooltip(toggleButton({ label: t('gx.pin'), icon: 'lock', iconOnly: true }), t('gx.pin'))),
    caption(t('gx.group')),
    h('div', { class: 'btn-group', role: 'group', 'aria-label': t('gx.group') }, button({ label: t('gx.day') }), button({ label: t('gx.week') }), button({ label: t('gx.month') })));
}

export default () => [matrix(), liveButtons(), ...fields(), ...choices()];
