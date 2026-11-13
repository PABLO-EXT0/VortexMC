// Crit's header (62 px): the page title with back and forward arrows, VortexMC's header tools, and the account chip.
// VortexMC's title element and tools are moved here, not rebuilt.
import { store } from '../../store.js';
import { menuButton } from '../../components/menu.js';
import { accountItems } from '../../components/accountmenu.js';
import { accountTypeName } from '../../components/accounttype.js';
import { playerHead } from '../../components/skinhead.js';
import { t } from '../../i18n.js';
import { h, icon } from './kit.js';

// Back and forward with their own enabled state. The browser does not say whether a step exists, so the visited hashes are kept.
function history_(back, fwd) {
  const stack = [location.hash];
  let pos = 0;
  const draw = () => { back.disabled = pos === 0; fwd.disabled = pos === stack.length - 1; };
  window.addEventListener('hashchange', () => {
    const now = location.hash;
    if (stack[pos - 1] === now) pos--;
    else if (stack[pos + 1] === now) pos++;
    else if (stack[pos] !== now) { stack.length = pos + 1; stack.push(now); pos++; }
    draw();
  });
  draw();
}

export function accountChip() {
  const face = h('span', { class: 'cr-face' });
  const type = h('span', { class: 'cr-chip-type' });
  const name = h('span', { class: 'cr-chip-name' });
  const chip = h('button', { class: 'cr-chip', type: 'button', dataset: { key: 'account-chip' } }, face, h('span', { class: 'cr-chip-text' }, type, name));
  const draw = () => {
    const data = store.get().accounts;
    const active = data.accounts.find((a) => a.id === data.active);
    face.replaceChildren(active ? playerHead(active, 26) : icon('user', 16));
    type.textContent = active ? accountTypeName(active) : t('accountmenu.account');
    name.textContent = active?.name ?? t('accountmenu.no_account');
    chip.setAttribute('aria-label', `${t('accountmenu.account')}: ${name.textContent}`);
  };
  menuButton(chip, accountItems, { label: t('accountmenu.account'), align: 'end', className: 'account-menu', search: false });
  store.select((s) => s.accounts, draw);
  draw();
  return chip;
}

export function mountHeader(main) {
  const slot = (id) => document.getElementById(id);
  const back = h('button', { class: 'cr-nav-btn', type: 'button', 'aria-label': t('common.back'), onclick: () => history.back() }, icon('chevron-left', 24));
  const fwd = h('button', { class: 'cr-nav-btn', type: 'button', 'aria-label': t('critlayout.forward'), onclick: () => history.forward() }, icon('chevron-right', 24));
  history_(back, fwd);
  const header = h('div', { class: 'cr-header pywebview-drag-region' },
    h('div', { class: 'cr-history' }, slot('page-title'), back, fwd),
    h('div', { class: 'cr-tools' }, slot('palette-button'), slot('preset-chip'), slot('notify'), slot('task-pill')),
    accountChip());
  main.prepend(header);
  return header;
}
