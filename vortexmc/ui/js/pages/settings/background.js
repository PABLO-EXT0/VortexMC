// Settings > Background: image picker with blur and dim.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { field, slider } from '../../components/controls.js';
import { toast } from '../../components/toast.js';
import { adopt, commit, currentUi, preview } from '../../theme.js';

const MAX_BYTES = 10 * 1024 * 1024; // matches services/appearance.py

function readBase64(file) {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result).split(',')[1] ?? '');
    reader.onerror = () => reject(new Error(`Could not read ${file.name}`));
    reader.readAsDataURL(file);
  });
}

export function renderBackground(host, redraw) {
  const ui = currentUi();
  const has = Boolean(ui.bg_image);
  const choose = h('button', { class: 'btn', type: 'button', dataset: { key: 'bg-choose' }, onclick: () => file.click() }, has ? 'Replace image' : 'Choose image');
  const file = h('input', { type: 'file', accept: 'image/png,image/jpeg,image/webp,image/gif', hidden: true, onchange: async (e) => {
    const picked = e.target.files[0];
    e.target.value = '';
    if (!picked) return;
    if (picked.size > MAX_BYTES) { toast.error('That image is too large (10 MB maximum)'); return; }
    choose.disabled = true;
    choose.textContent = 'Adding image';
    try {
      adopt(await api.set_background(await readBase64(picked)));
    } catch (err) { toast.error(err.message || String(err)); }
    redraw();
  } });
  const remove = async () => {
    try { adopt(await api.clear_background()); redraw(); } catch (e) { toast.error(e.message || String(e)); }
  };
  const thumb = has
    ? h('span', { class: 'bg-thumb', role: 'img', 'aria-label': 'Current background', style: { backgroundImage: `url("${window.__vxTheme.mediaUrl(ui.bg_image)}")` } })
    : null;
  host.replaceChildren(...[
    field('Image', h('div', { class: 'row' }, thumb, choose,
      has ? h('button', { class: 'btn btn-ghost', type: 'button', dataset: { key: 'bg-remove' }, onclick: remove }, 'Remove') : null, file),
    'PNG, JPEG, WebP or GIF, up to 10 MB.'),
    has ? field('Blur', slider({ name: 'blur', label: 'Background blur', min: 0, max: 30, value: ui.bg_blur, unit: ' px',
      onInput: (bg_blur) => preview({ bg_blur }), onCommit: (bg_blur) => commit({ bg_blur }) })) : null,
    has ? field('Dim', slider({ name: 'dim', label: 'Background dim', min: 0, max: 90, value: ui.bg_dim, unit: '%',
      onInput: (bg_dim) => preview({ bg_dim }), onCommit: (bg_dim) => commit({ bg_dim }) })) : null,
  ].filter(Boolean));
}
