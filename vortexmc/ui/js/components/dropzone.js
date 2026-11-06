// File dropzone: click or press Enter to pick, or drop a file. It lights up while a file is held over it, says plainly
// when the file is the wrong kind or too big, shows progress while the caller works and then the result.
// The caller still checks every file it gets (type, size, contents); this only filters the obvious.
import { h } from './dom.js';
import { icon } from './icons.js';
import { formatBytes } from './format.js';
import { progressRing } from './ui.js';
import { t } from '../i18n.js';

// accept: list of MIME types or extensions ('.png'); maxBytes: refuse bigger files; onFiles(files) may return a promise.
export function dropzone({ title, hint, accept = [], maxBytes = Infinity, multiple = false, onFiles, disabled = false }) {
  const input = h('input', { type: 'file', hidden: true, accept: accept.join(',') || null, multiple: multiple || null });
  const iconHost = h('span', { class: 'dropzone-icon', 'aria-hidden': 'true' }, icon('upload'));
  const titleEl = h('span', { class: 'dropzone-title' }, title);
  const hintEl = h('span', { class: 'dropzone-hint' }, hint ?? '');
  const el = h('div', { class: 'dropzone', role: 'button', tabindex: disabled ? '-1' : '0', 'aria-disabled': disabled ? 'true' : null, 'aria-label': title },
    iconHost, titleEl, hintEl, input);
  const state = (name, text = null, iconName = 'upload') => {
    el.classList.remove('is-over', 'is-reject', 'is-busy', 'is-done', 'is-error');
    if (name) el.classList.add(`is-${name}`);
    el.setAttribute('aria-busy', name === 'busy' ? 'true' : 'false');
    iconHost.replaceChildren(name === 'busy' ? progressRing(null, { size: 'sm', label: t('dropzone.reading') }) : icon(iconName));
    hintEl.textContent = text ?? hint ?? '';
  };
  const fits = (f) => !accept.length || accept.some((a) => (a.startsWith('.') ? f.name.toLowerCase().endsWith(a.toLowerCase()) : a.endsWith('/*') ? f.type.startsWith(a.slice(0, -1)) : f.type === a));
  const take = async (list) => {
    const files = [...list].slice(0, multiple ? undefined : 1);
    if (!files.length) return;
    const wrong = files.find((f) => !fits(f));
    if (wrong) { state('error', t('dropzone.wrong_type', { name: wrong.name }), 'circle-x'); return; }
    const big = files.find((f) => f.size > maxBytes);
    if (big) { state('error', t('dropzone.too_big', { name: big.name, max: formatBytes(maxBytes) }), 'circle-x'); return; }
    state('busy', t('dropzone.reading'), 'upload');
    try { await onFiles(files); state('done', t('dropzone.done'), 'circle-check'); }
    catch (err) { state('error', err?.message || String(err), 'circle-x'); }
  };
  el.addEventListener('click', () => { if (!disabled) input.click(); });
  el.addEventListener('keydown', (e) => { if (!disabled && (e.key === 'Enter' || e.key === ' ')) { e.preventDefault(); input.click(); } });
  input.addEventListener('change', () => { take(input.files); input.value = ''; });
  // The type of a held file is known while dragging (not its name): say "wrong kind" before the drop.
  el.addEventListener('dragover', (e) => {
    if (disabled) return;
    e.preventDefault();
    const items = [...(e.dataTransfer?.items ?? [])];
    const ok = !accept.length || items.every((i) => i.kind === 'file' && accept.some((a) => a.startsWith('.') || (a.endsWith('/*') ? i.type.startsWith(a.slice(0, -1)) : i.type === a)));
    el.classList.toggle('is-over', ok);
    el.classList.toggle('is-reject', !ok);
    e.dataTransfer.dropEffect = ok ? 'copy' : 'none';
  });
  el.addEventListener('dragleave', (e) => { if (!el.contains(e.relatedTarget)) el.classList.remove('is-over', 'is-reject'); });
  el.addEventListener('drop', (e) => { e.preventDefault(); el.classList.remove('is-over', 'is-reject'); if (!disabled) take(e.dataTransfer.files); });
  return { el, state };
}
