// View addons: what an instance has installed, as Crit's modal shows it. Mods, Resource packs and Shaders are a segmented
// control; Filter narrows the list; each row opens the project's page or switches its version. VortexMC's fuller manager
// (updates, undo, turning mods off) is the instance's "Mods and modpack" and "Packs" modals.
import { api } from '../../api.js';
import { waitTask } from '../../components/waittask.js';
import { openPage } from '../../components/external.js';
import { projectIcon } from '../../components/contentcard.js';
import { toast } from '../../components/toast.js';
import { formatDate } from '../../components/format.js';
import { loaderName } from '../../components/loaderpicker.js';
import { t } from '../../i18n.js';
import { h, icon, iconButton, segmented, critModal, instanceFace } from './kit.js';

const KINDS = { mods: 'mod', resource: 'resourcepack', shader: 'shader' };
const URLS = { modrinth: (id) => `https://modrinth.com/project/${encodeURIComponent(id)}`, curseforge: (id) => `https://www.curseforge.com/projects/${encodeURIComponent(id)}` };
const COUNT = { mods: (count) => t('critlayout.count_mods', { count }), resource: (count) => t('critlayout.count_resource_packs', { count }), shader: (count) => t('critlayout.count_shaders', { count }) };
const CAP = 150;   // Crit lists the newest 150 builds of a project

// A row's data, whatever it came from (the mod list or the pack lists).
const norm = (m, kind) => ({ key: m.path ?? m.id, title: m.title, version: m.version, file: m.file, source: m.source, project_id: m.project_id, tracked: Boolean(m.tracked), version_id: m.version_id, icon: m.icon, kind, raw: m, enabled: m.enabled });

async function load(i, kind) {
  if (kind === 'mods') { const d = await api.list_mods(i.id); return { rows: d.mods.map((m) => norm(m, 'mods')), mc: d.mc_version, loader: d.loader }; }
  const v = await api.packs_view(i.id);
  return { rows: (v[kind] ?? []).map((p) => norm(p, kind)), mc: i.mc_version, loader: i.loader };
}

function modRow(r, { onVersions }) {
  const url = r.tracked && URLS[r.source] ? URLS[r.source](r.project_id) : '';
  return h('div', { class: 'cr-arow', dataset: { key: r.key } },
    projectIcon({ source: r.source, id: r.project_id || r.key, title: r.title, icon: r.icon }, 'cr-aicon'),
    h('div', { class: 'cr-amain' },
      h('div', { class: 'cr-aname' }, h('strong', {}, r.title), r.version ? h('span', { class: 'cr-chip-ver' }, r.version) : null, r.enabled === false ? h('span', { class: 'cr-chip-off' }, t('critlayout.off')) : null),
      h('div', { class: 'cr-ameta' }, r.file)),
    h('div', { class: 'cr-aacts' },
      url ? iconButton({ ic: 'external-link', label: t('critlayout.open_project_page', { title: r.title }), onclick: () => openPage(url), dataset: { key: 'open' } }) : null,
      r.tracked ? iconButton({ ic: 'arrow-up-down', label: t('instance_mods_row.change_version_of_title', { title: r.title }), onclick: () => onVersions(r), dataset: { key: 'versions' } }) : null));
}

// Why a build does not fit, in Crit's words, or '' when it does.
const why = (v, mc, loader) => (v.compatible ? '' : v.mc_versions.length && !v.mc_versions.includes(mc) ? t('critlayout.not_for_minecraft', { mc }) : t('critlayout.not_for_loader', { loader: loaderName(loader), mc }));

async function versionsView(i, r, { mc, loader }, { back, reload }) {
  const host = h('div', { class: 'cr-versions' }, h('p', { class: 'dim' }, t('critlayout.loading')));
  const head = h('div', { class: 'cr-vhead' }, iconButton({ ic: 'chevron-left', label: t('common.back'), onclick: back }),
    h('strong', {}, r.title), r.version ? h('span', { class: 'dim' }, t('critlayout.installed_version', { version: r.version })) : null);
  const fill = (all, only) => {
    const shown = all.slice(0, CAP);
    const fits = shown.filter((v) => v.compatible).length;
    const note = h('p', { class: 'cr-vnote' }, all.length > CAP ? t('critlayout.versions_compatible_capped', { count: fits, loader: loaderName(loader), mc, shown: shown.length, total: all.length }) : t('critlayout.versions_compatible', { count: fits, loader: loaderName(loader), mc }),
      ' · ', h('button', { class: 'cr-link', type: 'button', onclick: () => fill(all, !only) }, only ? t('critlayout.show_all') : t('critlayout.show_compatible_only')));
    const rows = shown.filter((v) => !only || v.compatible).map((v) => {
      const current = v.id === r.version_id;
      const bad = why(v, mc, loader);
      const date = v.date ? formatDate(new Date(v.date)) : '';
      const mcs = v.mc_versions.length ? `MC ${v.mc_versions.join(', ')}` : '';
      return h('div', { class: `cr-vrow${current ? ' is-current' : ''}${v.compatible ? '' : ' is-bad'}`, dataset: { id: v.id } },
        h('div', { class: 'cr-vmain' }, h('div', { class: 'cr-aname' }, h('strong', {}, v.name || v.number),
          current ? h('span', { class: 'cr-chip-tag' }, t('common.installed')) : null, v.compatible ? h('span', { class: 'cr-chip-tag' }, t('critlayout.compatible')) : h('span', { class: 'cr-chip-bad' }, bad),
          v.channel && v.channel !== 'release' ? h('span', { class: 'cr-chip-warn' }, v.channel) : null),
        h('div', { class: 'cr-ameta' }, [v.file?.name ?? v.file?.filename ?? '', mcs, date].filter(Boolean).join(' · '))),
        h('button', { class: 'cr-btn cr-switch', type: 'button', disabled: current || !v.downloadable || null, onclick: () => reload(async () => {
          const task = await (r.kind === 'mods' ? api.switch_mod_version(i.id, r.raw.path, v.id, !v.compatible) : api.switch_pack_version(i.id, r.raw.id, v.id, !v.compatible));
          const { state, error } = await waitTask(task.id);
          if (state === 'error') throw new Error(error || t('common.that_did_not_work'));
        }) }, current ? t('common.installed') : t('common.switch')));
    });
    host.replaceChildren(note, ...rows);
  };
  try {
    const all = await api.list_content_versions(r.source, r.project_id, KINDS[r.kind], mc, loader, true);
    fill(all, false);
  } catch (e) { host.replaceChildren(h('p', { class: 'dim' }, e.message)); }
  return { head, body: host };
}

export async function openAddons(i) {
  const st = { kind: 'mods', q: '', data: null };
  const list = h('div', { class: 'cr-alist', role: 'list' });
  const count = h('p', { class: 'cr-acount', role: 'status' });
  const filter = h('input', { class: 'cr-input cr-afilter', type: 'search', placeholder: t('critlayout.filter'), 'aria-label': t('critlayout.filter'), name: 'addons-filter', oninput: (e) => { st.q = e.target.value.trim().toLowerCase(); draw(); } });
  const seg = segmented({ name: 'addons-kind', label: t('critlayout.addon_kind'), items: [['mods', t('common.mods'), 'puzzle'], ['resource', t('critlayout.resource_packs'), 'image'], ['shader', t('critlayout.shaders'), 'sun']], value: 'mods',
    onChange: (v) => { st.kind = v; st.data = null; refresh(); } });
  const top = h('div', { class: 'cr-atop' }, seg.el, h('label', { class: 'cr-afilter-wrap' }, icon('search', 16), filter));
  const main = h('div', { class: 'cr-aview' }, top, count, list);
  const sub = [i.mc_version, i.loader ? `${loaderName(i.loader)} ${i.loader_version ?? ''}`.trim() : ''].filter(Boolean).join(' · ');
  const modal = critModal({ title: `${i.name} · ${t('critlayout.view_addons')}`, sub, face: instanceFace(i, 28), size: 'md', body: main, from: document.activeElement });

  function draw() {
    if (!st.data) { list.replaceChildren(h('p', { class: 'dim' }, t('critlayout.loading'))); count.textContent = ''; return; }
    const rows = st.data.rows.filter((r) => !st.q || `${r.title} ${r.file}`.toLowerCase().includes(st.q));
    count.textContent = COUNT[st.kind](rows.length);
    list.replaceChildren(...(rows.length ? rows.map((r) => modRow(r, { onVersions: openVersions })) : [h('div', { class: 'cr-aempty' }, icon('puzzle', 24), h('span', {}, t('critlayout.nothing_here'))) ]));
  }
  async function refresh() {
    draw();
    try { st.data = await load(i, st.kind); } catch (e) { st.data = { rows: [] }; toast.error(e.message); }
    draw();
  }
  async function openVersions(r) {
    const { head, body } = await versionsView(i, r, st.data, {
      back: () => { main.replaceChildren(top, count, list); modal.setSub(sub); },
      reload: async (fn) => { try { await fn(); await refresh(); main.replaceChildren(top, count, list); toast.success(t('critlayout.version_switched', { title: r.title })); } catch (e) { toast.error(e.message); } },
    });
    main.replaceChildren(head, body);
  }
  filter.blur();      // the dialog focuses its first field; the ring over the header is not wanted on open
  await refresh();
  return modal;
}
