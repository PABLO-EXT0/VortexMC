// Crit's Accounts modal body (a list of the players, Add in the head) and its "Add account" chooser (Ely.by, Microsoft, Offline).
// Sign-in, removal and the rest are VortexMC's own (pages/accounts/*, components/login.js); only the frame is Crit's.
import { api } from '../../api.js';
import { store } from '../../store.js';
import { toast } from '../../components/toast.js';
import { avatar } from '../../components/avatar.js';
import { banner } from '../../components/ui.js';
import { textInput } from '../../components/controls.js';
import { signIn } from '../../components/login.js';
import { signInElyby } from '../../components/elyby_login.js';
import { accountTypeName } from '../../components/accounttype.js';
import { accountBadges, canSignInAgain, canSignOut, removeAccount, signInAgain, signOutAccount } from '../../pages/accounts/rows.js';
import { storageNote } from '../../pages/accounts/microsoft.js';
import { t } from '../../i18n.js';
import { h, icon, button, iconButton, critModal } from './kit.js';

const apply = (accounts) => store.set({ accounts });
const fail = (e) => toast.error(e.message);

// Why Microsoft sign-in cannot start, or '' when it can (VortexMC's own states: switched off, or no client id in this build).
function microsoftReason() {
  const { info } = store.get();
  if (!info.features.microsoft_login) return t('accounts.microsoft_sign_in_is_coming_in');
  if (!info.configured.microsoft_client_id) return [info.microsoft_problem, t('accounts.ms_client_id_hint')].filter(Boolean).join(' ');
  return '';
}

const option = ({ glyph, name, text, disabled, onclick }) => h('button', { class: 'cr-opt', type: 'button', disabled: disabled || null, onclick },
  h('span', { class: 'cr-opt-tile', 'aria-hidden': 'true' }, glyph), h('span', { class: 'cr-opt-text' }, h('strong', {}, name), h('span', {}, text)),
  disabled ? null : icon('chevron-right', 16));

// Microsoft's mark is theirs: a plain four-square glyph in the text colour stands in for it.
const msGlyph = () => h('span', { class: 'cr-ms-glyph' }, h('i'), h('i'), h('i'), h('i'));

export function openAddAccount(from) {
  const body = h('div', { class: 'cr-opts' });
  const modal = critModal({ title: t('critlayout.add_account'), sub: t('critlayout.add_account_sub'), size: 'md', body, from });
  const then = (fn) => () => { modal.close(); fn(); };
  const reason = microsoftReason();
  const chooser = () => {
    body.replaceChildren(
      option({ glyph: icon('user', 20), name: t('accounts.elyby'), text: t('critlayout.ely_sub'), onclick: then(() => signInElyby()) }),
      option({ glyph: msGlyph(), name: t('accounts.microsoft'), text: reason || t('critlayout.ms_sub'), disabled: !!reason, onclick: then(() => signIn()) }),
      option({ glyph: icon('user', 20), name: t('common.offline'), text: t('critlayout.offline_sub'), onclick: offline }));
    modal.setSub(t('critlayout.add_account_sub'));
  };
  function offline() {
    const name = textInput({ name: 'acct-name', label: t('accounts.player_name'), placeholder: t('accounts.player_name'), maxlength: 16 });
    const input = name.querySelector('input');
    const form = h('form', { class: 'cr-offline', onsubmit: async (e) => {
      e.preventDefault();
      try { apply(await api.add_offline_account(input.value.trim())); modal.close(); } catch (err) { fail(err); }
    } }, name, h('p', { class: 'cr-hint' }, t('accounts.offline_profiles_play_singleplayer_and_offline')),
    h('div', { class: 'cr-row-end' }, button({ label: t('common.back'), ic: 'arrow-left', onclick: chooser }), h('button', { class: 'cr-btn cr-primary', type: 'submit' }, t('accounts.add_profile'))));
    body.replaceChildren(form);
    modal.setSub(t('critlayout.offline_sub'));
    input.focus();
  }
  chooser();
  return modal;
}

export const addButton = () => button({ label: t('critlayout.add'), ic: 'plus', kind: 'primary', onclick: (e) => openAddAccount(e.currentTarget) });

function row(a, active, leave) {
  return h('div', { class: `cr-acct${a.id === active ? ' is-active' : ''}`, dataset: { id: a.id } },
    h('span', { class: 'cr-acct-face' }, avatar(a, { size: 36, status: a.needs_login ? 'error' : null })),
    h('div', { class: 'cr-acct-main' }, h('strong', {}, a.name), h('span', { class: 'cr-acct-type' }, icon('user', 16), accountTypeName(a)), h('span', { class: 'acct-marks' }, accountBadges(a))),
    h('div', { class: 'cr-acct-acts' },
      canSignInAgain(a) ? button({ label: t('accounts.sign_in_again'), small: true, onclick: () => signInAgain(a) }) : null,
      a.id === active ? null : button({ label: t('accounts.use'), small: true, onclick: () => api.set_active_account(a.id).then(apply).catch(fail) }),
      button({ label: t('common.skin'), small: true, onclick: () => { leave(); location.hash = `#/skin?id=${encodeURIComponent(a.id)}`; } }),
      canSignOut(a) ? button({ label: t('accounts.sign_out'), small: true, onclick: () => signOutAccount(a) }) : null,
      iconButton({ ic: 'trash-2', label: t('common.remove_name_2', { name: a.name }), onclick: () => removeAccount(a) })));
}

export default async function mount(host, { modal }) {
  const list = h('div', { class: 'cr-acct-list' });
  const draw = () => {
    const data = store.get().accounts;
    const cur = data.accounts.find((a) => a.id === data.active);
    const note = storageNote(data);
    list.replaceChildren(
      ...(cur?.needs_login ? [banner({ kind: 'warning', title: t('accounts.expired_title'), body: t('accounts.expired_body') })] : []),
      ...(cur && cur.type === 'microsoft' && !cur.owner && !cur.needs_login ? [banner({ kind: 'warning', title: t('login.fail_no_license'), body: t('accounts.no_license_body') })] : []),
      ...(data.accounts.length ? data.accounts.map((a) => row(a, data.active, () => modal.close())) : [h('div', { class: 'cr-empty' }, t('accounts.no_player_body'))]),
      ...(note ? [h('p', { class: 'cr-hint' }, icon('lock', 16), note)] : []));
  };
  const stop = store.select((s) => s.accounts, draw);
  draw();
  host.append(list);
  if (window.__vxMockDev) import('../../pages/accounts/dev.js').then((m) => { if (list.isConnected) host.append(m.devPanel()); });
  return stop;
}
