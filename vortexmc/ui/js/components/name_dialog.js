// Ask for a name: saving a preset or theme, renaming one. Resolves with the trimmed name, or null when cancelled.
import { h } from './dom.js';
import { openDialog } from './dialog.js';
import { formField } from './controls.js';
import { t } from '../i18n.js';

const MAX = 60;   // NAME_MAX in core/appearance_schema.py
const BAD = /[<>{}]|:\/\/|url\(/i;

export function askName({ title, value = '', confirm }) {
  return new Promise((resolve) => {
    let answer = null;
    const input = h('input', { class: 'input', value, maxlength: MAX, spellcheck: 'false', dataset: { key: 'name-input' } });
    const error = h('div', { class: 'field-error', role: 'alert', hidden: true }, t('appearance.name_plain'));
    const save = () => {
      const name = input.value.trim();
      const ok = name !== '' && !BAD.test(name);
      error.hidden = ok;
      input.setAttribute('aria-invalid', String(!ok));
      if (ok) { answer = name; dlg.close(); }
    };
    input.addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); save(); } });
    const dlg = openDialog({ title, body: h('div', {}, formField({ label: t('common.name'), control: input, id: 'name-dialog-input' }), error), actions: [
      h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, t('common.cancel')),
      h('button', { class: 'btn btn-primary', type: 'button', dataset: { key: 'name-save' }, onclick: save }, confirm),
    ] });
    dlg.el.addEventListener('close', () => resolve(answer));
    input.select();
  });
}
