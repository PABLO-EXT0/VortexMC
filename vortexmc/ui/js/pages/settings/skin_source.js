// Settings > Skin on Home: the account's skin, a custom PNG (with an optional cape), or a flat cutout. A picked file is shown in
// the preview first; nothing is saved until Apply. Files go through the canvas, then into the data folder.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { field, segmented, toggle } from '../../components/controls.js';
import { dropzone } from '../../components/dropzone.js';
import { skinViewer } from '../../components/skinviewer.js';
import { toast } from '../../components/toast.js';
import { adopt, commit, currentUi } from '../../theme.js';
import { decode, encode, isPng, skinSizeOk } from '../../hero/picture_io.js';
import { t } from '../../i18n.js';

const MAX_BYTES = 1024 ** 2;
const MAX_FLAT = 2048;
const boxOf = (z) => z.el ?? z;
let draft = null;      // { kind, img, data }: picked, previewed, not applied

async function pick(kind, file) {
  if (file.size > MAX_BYTES) throw new Error(t('settings_skin.too_large'));
  const d = await decode(file).catch(() => null);
  if (!d || !isPng(d.bytes)) throw new Error(t('settings_skin.png_only'));
  if (kind === 'skin' && !skinSizeOk(d.width, d.height)) throw new Error(t('settings_skin.wrong_skin_size', { width: d.width, height: d.height }));
  if (kind === 'cape' && !(d.width === 64 && d.height === 32)) throw new Error(t('settings_skin.wrong_cape_size', { width: d.width, height: d.height }));
  if (kind === 'flat' && Math.max(d.width, d.height) > MAX_FLAT) throw new Error(t('settings_skin.flat_too_big', { side: MAX_FLAT }));
  return { kind, img: d.img, data: encode(d.img) };
}

// adopt() drops edits still waiting to be saved, so the source the player just chose is put back on top of the answer.
const keepSource = (config, source) => { adopt(config); if (config.ui.skin_source !== source) commit({ skin_source: source }); };
const send = (kind, data) => { const source = currentUi().skin_source; return api.set_custom_skin(kind, data).then((c) => keepSource(c, source)); };
const clear = (kind) => { const source = currentUi().skin_source; return api.clear_custom_skin(kind).then((c) => keepSource(c, source)); };

export async function renderSkinSource(host, redraw) {
  const ui = currentUi();
  const off = ui.lite || !ui.hero || !ui.hero_skin;
  const say = (e) => toast.error(e.message || String(e));
  const zone = (kind, title, hint) => boxOf(dropzone({ title, hint, accept: ['image/png'], maxBytes: MAX_BYTES, disabled: off,
    onFiles: ([f]) => pick(kind, f).then((d) => { draft = d; redraw(); }, say) }));
  const source = field(t('settings_skin.source'), segmented({ name: 'skin-source', label: t('settings_skin.source'), value: ui.skin_source, options: [['account', t('settings_skin.account')], ['custom', t('settings_skin.custom')], ['flat', t('settings_skin.flat')]],
    onChange: (skin_source) => { draft = null; commit({ skin_source }); redraw(); } }));
  const rows = [source];

  const applyRow = () => h('div', { class: 'row' },
    h('button', { class: 'btn btn-primary', type: 'button', onclick: () => send(draft.kind, draft.data).then(() => { draft = null; redraw(); }, say) }, t('skin.apply')),
    h('button', { class: 'btn btn-ghost', type: 'button', onclick: () => { draft = null; redraw(); } }, t('skin.discard')));

  if (ui.skin_source === 'custom') {
    const viewer = skinViewer();
    const shown = draft?.kind === 'skin' ? draft.img : null;
    const box = h('div', { class: 'skin-source-preview' }, viewer.el);
    rows.push(box);
    if (shown) viewer.show(shown, ui.skin_variant);
    else if (ui.skin_file) { const i = new Image(); i.onload = () => viewer.show(i, ui.skin_variant); i.src = window.__vxTheme.mediaUrl(ui.skin_file); }
    rows.push(field(t('skin.arms'), segmented({ name: 'skin-arms', label: t('skin.arms'), value: ui.skin_variant, options: [['classic', t('skin.classic')], ['slim', t('skin.slim')]], onChange: (skin_variant) => { commit({ skin_variant }); redraw(); } })));
    rows.push(zone('skin', t('settings_skin.drop_skin'), t('settings_skin.skin_hint')));
    rows.push(zone('cape', t('settings_skin.drop_cape'), t('settings_skin.cape_hint')));
    if (draft) rows.push(h('p', { class: 'dim' }, draft.kind === 'cape' ? t('settings_skin.cape_ready') : t('settings_skin.preview_note')), applyRow());
    if (ui.skin_file || ui.cape_file) {
      rows.push(h('div', { class: 'row' }, ui.skin_file ? h('button', { class: 'btn btn-ghost', type: 'button', onclick: () => clear('skin').then(redraw, say) }, icon('rotate-ccw', 16), t('settings_skin.reset_skin')) : null,
        ui.cape_file ? h('button', { class: 'btn btn-ghost', type: 'button', onclick: () => clear('cape').then(redraw, say) }, t('settings_skin.remove_cape')) : null));
    }
  }
  if (ui.skin_source === 'flat') {
    const src = draft?.kind === 'flat' ? `data:image/png;base64,${draft.data}` : ui.flat_file ? window.__vxTheme.mediaUrl(ui.flat_file) : '';
    if (src) rows.push(h('div', { class: 'skin-source-preview' }, h('img', { class: 'skin-source-flat', src, alt: t('settings_skin.flat_preview') })));
    rows.push(zone('flat', t('settings_skin.drop_flat'), t('settings_skin.flat_hint')));
    if (draft) rows.push(applyRow());
    if (ui.flat_file) rows.push(h('button', { class: 'btn btn-ghost', type: 'button', onclick: () => clear('flat').then(redraw, say) }, t('common.remove')));
  }
  if (ui.skin_source === 'account') rows.push(h('p', { class: 'dim' }, t('settings_skin.account_note')));
  rows.push(h('a', { class: 'btn btn-sm btn-ghost', href: '#/accounts' }, t('settings_skin.manage_account_skins')));

  const support = await api.get_cursor_support().catch(() => ({ supported: false }));
  if (support.supported) rows.push(field(t('settings_skin.track_outside'), toggle({ name: 'track_outside', label: t('settings_skin.track_outside'), checked: ui.track_outside, disabled: off, onChange: (track_outside) => commit({ track_outside }) }), t('settings_skin.track_outside_hint')));
  rows.push(field(t('settings_skin.community_link'), communityInput(ui), t('settings_skin.community_hint')));
  host.replaceChildren(...rows);
}

function communityInput(ui) {
  const input = h('input', { class: 'input', type: 'url', value: ui.community_url, placeholder: 'https://', 'aria-label': t('settings_skin.community_link'), spellcheck: 'false' });   // i18n-ok: a URL scheme
  input.addEventListener('change', () => {
    const value = input.value.trim();
    if (value && !/^https:\/\/[^\s]+$/.test(value)) { toast.error(t('settings_skin.community_https')); return; }
    commit({ community_url: value });
  });
  return input;
}
