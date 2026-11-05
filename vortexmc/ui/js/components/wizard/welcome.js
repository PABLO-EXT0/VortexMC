import { h } from '../dom.js';
import { icon } from '../icons.js';
import { t } from '../../i18n.js';

const POINTS = [
  ['box', t('wizard_welcome.instances_that_stay_apart'), t('wizard_welcome.every_instance_has_its_own_version')],
  ['shield-check', t('wizard_welcome.checked_before_you_play'), t('wizard_welcome.vortexmc_looks_for_broken_mods_and')],
  ['zap', t('wizard_welcome.horizon_included'), t('wizard_welcome.vanilla_fabric_quilt_forge_neoforge_and')],
];

export function welcomeStep(root, ctx) {
  root.append(
    h('div', { class: 'stack' }, h('h2', { class: 't-title', tabindex: '-1' }, t('wizard_welcome.welcome_to_vortexmc')),
      h('p', { class: 'dim' }, t('wizard_welcome.five_quick_steps_and_you_can'))),
    h('ul', { class: 'wizard-points' }, POINTS.map(([name, title, text]) => h('li', { class: 'wizard-point' },
      h('span', { class: 'folder-icon', 'aria-hidden': 'true' }, icon(name)), h('div', {}, h('strong', {}, title), h('p', { class: 'dim' }, text))))));
  ctx.footer({ back: false, primary: { label: t('wizard_welcome.get_started'), onclick: ctx.next } });
}
