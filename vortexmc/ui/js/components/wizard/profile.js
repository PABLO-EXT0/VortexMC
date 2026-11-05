import { api } from '../../api.js';
import { store } from '../../store.js';
import { h } from '../dom.js';
import { formField } from '../controls.js';
import { playerHead } from '../skinhead.js';
import { t } from '../../i18n.js';

const NAME = /^[A-Za-z0-9_]{3,16}$/;

export function profileStep(root, ctx) {
  const head = h('div', { class: 'stack' }, h('h2', { class: 't-title', tabindex: '-1' }, t('wizard_profile.who_is_playing')),
    h('p', { class: 'dim' }, t('wizard_profile.an_offline_profile_is_just_a')));
  const existing = () => store.get().accounts.accounts.find((a) => a.id === store.get().accounts.active) ?? store.get().accounts.accounts[0];

  const have = existing();
  if (have) {
    root.append(head, h('div', { class: 'card row' }, playerHead(have, 36), h('div', {}, h('strong', {}, have.name), h('p', { class: 'dim' }, t('common.ready_to_play')))));
    ctx.footer({ primary: { label: t('common.continue'), onclick: ctx.next } });
    return;
  }

  let error = '';
  const input = h('input', { class: 'input', type: 'text', maxlength: 16, autocomplete: 'off', spellcheck: 'false', placeholder: t('wizard_profile.player_name'), 'aria-describedby': 'profile-note' });
  const form = h('form', { class: 'stack', novalidate: true });
  const draw = () => {
    form.replaceChildren(formField({ label: t('wizard_profile.player_name'), id: 'profile-name', control: input, error,
      hint: '3 to 16 letters, digits or underscores.' }));
  };
  let busy = false;
  const submit = async () => {
    const value = input.value.trim();
    if (!NAME.test(value)) { error = t('wizard_profile.use_3_to_16_letters_digits'); draw(); input.focus(); return; }
    error = ''; busy = true; sync();
    try {
      store.set({ accounts: await api.add_offline_account(value) });
      ctx.next();
    } catch (e) { error = e.message; busy = false; draw(); sync(); input.focus(); }
  };
  const sync = () => ctx.footer({ primary: { label: t('wizard_profile.create_profile'), busy, disabled: busy, onclick: submit } });
  form.addEventListener('submit', (e) => { e.preventDefault(); submit(); });
  draw();
  root.append(head, form);
  sync();
}
