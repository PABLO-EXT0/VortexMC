// Dialogs under XMCL layout. Every dialog takes XMCL's shape (css: .xm-dialog). VortexMC's New instance dialog becomes
// XMCL's "Create Game": same fields and logic (pages/instances/new.js), with XMCL's header, loader tiles and footer.
// VortexMC's instance types (Minecraft, Fast, Horizon) are the tabs at its top.
import { h } from '../../components/dom.js';
import { importFromFile } from '../../pages/instances/lazy.js';
import { toast } from '../../components/toast.js';
import { t } from '../../i18n.js';
import { mi } from './index.js';

const fail = (e) => toast.error(e.message);
const otherLauncher = () => import('../../pages/instances/importwizard.js').then((m) => m.importWizard()).catch(fail);

function createGame(dlg) {
  const head = dlg.querySelector('.dialog-head');
  const close = () => head.querySelector('button:last-of-type').click();
  const then = (fn) => () => { close(); fn(); };
  dlg.classList.add('xm-create');
  head.querySelector('.section-title').textContent = t('xmcllayout.create_game');
  dlg.setAttribute('aria-label', t('xmcllayout.create_game'));
  head.prepend(h('span', { class: 'xm-dialog-mark' }, mi('add')));   // i18n-ok: icon name
  head.insertBefore(h('button', { class: 'btn btn-sm xm-pill xm-tonal', type: 'button', dataset: { key: 'import-launcher' }, onclick: then(otherLauncher) }, mi('local_shipping'), t('xmcllayout.import_other_launcher')), head.lastElementChild);   // i18n-ok: icon name
  const actions = dlg.querySelector('.dialog-actions');
  actions.insertBefore(h('span', { class: 'xm-spacer' }), actions.lastElementChild);
  actions.insertBefore(h('button', { class: 'btn xm-pill xm-tonal', type: 'button', dataset: { key: 'import-modpack' }, onclick: then(() => importFromFile().catch(fail)) }, mi('folder_zip'), t('xmcllayout.import_modpack')), actions.lastElementChild);   // i18n-ok: icon name
  actions.lastElementChild.classList.add('xm-pill');
}

function dress(dlg) {
  dlg.classList.add('xm-dialog');
  // shortcut: the New instance dialog is recognised by its two radio groups, not by an id; give new.js a marker if it gains a sibling with both.
  if (dlg.querySelector('input[name="type"]') && dlg.querySelector('input[name="loader"]')) createGame(dlg);
}

// Every dialog added to the page from now on.
export function watchDialogs() {
  new MutationObserver((records) => {
    for (const r of records) for (const n of r.addedNodes) if (n instanceof HTMLDialogElement) dress(n);
  }).observe(document.body, { childList: true });
}
