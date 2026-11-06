// Where installs land: the instance's skyline and name, always in view. A modpack makes its own instance, so that is said here.
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { chevron, menuButton } from '../../components/menu.js';
import { instanceLabel } from '../../components/play.js';
import { skyline } from '../../components/skyline.js';
import { t } from '../../i18n.js';

const BROWSE = '';

export function targetPicker({ targets, current, onPick }) {
  const art = h('span', { class: 'disc-target-art' });
  const line = h('span', { class: 'disc-target-eyebrow' });
  const name = h('strong', { class: 'disc-target-name' });
  const sub = h('span', { class: 'dim disc-target-sub' });
  const button = h('button', { class: 'disc-target', type: 'button' }, art, h('span', { class: 'disc-target-text' }, line, name, sub), chevron());
  const note = h('div', { class: 'disc-target disc-target-note' }, h('span', { class: 'disc-target-art' }, icon('package', 24)),
    h('span', { class: 'disc-target-text' }, h('strong', { class: 'disc-target-name' }, t('discover.modpacks_create_a_new_instance')), h('span', { class: 'dim disc-target-sub' }, t('discover.a_modpack_sets_up_its_own'))));
  const el = h('div', { class: 'disc-target-host' }, button);
  const items = () => [
    { label: t('discover_filters.no_instance_browse_only'), radio: true, checked: !current(), onSelect: () => onPick(BROWSE) },
    { separator: true },
    ...targets.map((i) => ({ label: i.name, meta: instanceLabel(i), radio: true, checked: current()?.id === i.id, onSelect: () => onPick(i.id) })),
  ];
  const menu = menuButton(button, items, { label: t('discover_filters.install_to'), search: targets.length > 7 });

  function draw(kind) {
    const i = current();
    el.replaceChildren(kind === 'modpack' ? note : button);
    line.textContent = t('discover_filters.install_to');
    name.textContent = i ? i.name : targets.length ? t('discover.pick_an_instance') : t('discover.create_an_instance_to_install_content');
    sub.textContent = i ? instanceLabel(i) : t('discover.you_can_browse_now_to_install');
    art.replaceChildren(i ? skyline(i.id) : icon('box', 24));
    art.classList.toggle('is-empty', !i);
  }
  return { el, draw, open: () => button.click(), menu };
}
