// Every build of one project, so a specific version can be installed.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { openDialog } from '../../components/dialog.js';
import { virtualList } from '../../components/vlist.js';
import { projectIcon, projectMeta } from '../../components/contentcard.js';
import { chip } from '../../components/ui.js';
import { formatDate } from '../../components/format.js';
import { emptyState, inlineError } from '../../components/states.js';
import { t } from '../../i18n.js';

const CHANNEL = { release: '', beta: t('discover_versions.beta'), alpha: t('discover_versions.alpha') };

// Why a build cannot be installed from here, or '' when it can. Used by the modal rows and mirrored on the cards.
export function blockedReason(v, { canInstall, target }) {
  if (!canInstall) return target ? t('discover_versions.this_instance_cannot_take_this_kind') : t('discover_versions.pick_an_instance_first');
  if (!v.compatible) return t('discover_versions.not_listed_for_target', { target: target || t('discover_versions.this_instance') });
  return '';
}

const VERSION_PX = 88;

// Whether the site published a hash VortexMC can check the download against. Without one the file is still size-checked.
function hashBadge(v) {
  const has = Boolean(v.file?.sha1);
  const label = has ? t('discover_versions.hash_checked_on_install') : t('discover_versions.no_hash_published');
  const tip = has ? t('discover_versions.the_download_is_compared_with_the') : t('discover_versions.the_site_published_no_hash_so');
  if (has) return h('span', { class: 'mod-verified', role: 'img', title: tip, 'aria-label': `${label}. ${tip}` }, icon('circle-check', 16));   // the good result is a mark, a list of words helps nobody
  return Object.assign(h('span', { class: 'badge' }, label), { title: tip });
}

function row(v, { canInstall, target, onInstall, action = t('common.install'), isCurrent = false }) {
  const mc = v.mc_versions.length > 3 ? `${v.mc_versions.slice(0, 3).join(', ')} +${v.mc_versions.length - 3}` : v.mc_versions.join(', ');
  const date = v.date ? formatDate(new Date(v.date)) : '';
  const reason = isCurrent ? t('discover_versions.this_is_the_installed_version') : blockedReason(v, { canInstall, target });
  return h('div', { class: 'version-row' },
    h('div', { class: 'version-main' },
      h('strong', {}, v.name || v.number),
      h('span', { class: 'dim' }, [mc && t('discover_versions.minecraft_mc', { mc }), v.loaders.join(', '), date].filter(Boolean).join(' · ')),
      reason && v.downloadable && !isCurrent ? h('span', { class: 'version-note' }, reason) : null),
    h('div', { class: 'version-side' },
      v.downloadable ? hashBadge(v) : null,
      CHANNEL[v.channel] ? h('span', { class: 'badge badge-warn' }, CHANNEL[v.channel]) : null,
      v.downloadable
        // A disabled button shows no tooltip in some browsers, so the reason sits on a wrapper too.
        ? h('span', { title: reason }, h('button', { class: `btn btn-sm${isCurrent ? ' btn-ghost' : ''}`, type: 'button', disabled: Boolean(reason),
          'aria-label': reason ? t('discover_versions.action_name_unavailable_reason', { action, name: v.name || v.number, reason }) : null, onclick: () => onInstall(v) }, action))
        : h('span', { class: 'badge' }, t('discover_versions.manual_download'))));
}

const FILTERS = { all: () => true, release: (v) => v.channel === 'release', beta: (v) => v.channel !== 'release', fits: (v) => v.compatible };
const FILTER_LABEL = { all: t('discover_versions.filter_all'), release: t('discover_versions.filter_release'), beta: t('discover_versions.filter_beta'), fits: t('discover_versions.filter_fits') };

// A drawer, so the search or list it came from stays in sight behind it.
export async function versionsDialog({ hit, mc, loader, canInstall, target, onInstall, action = t('common.install'), current = '', from }) {
  const summary = projectMeta(hit);
  const head = h('div', { class: 'version-project' }, projectIcon(hit, 'plan-icon'), h('div', { class: 'list-main' }, summary ? h('span', { class: 'dim mod-sub' }, summary) : null, hit.summary ? h('span', { class: 'dim version-summary' }, hit.summary) : null,
    target ? h('span', { class: 'mod-sub' }, t('discover_versions.for_target', { target })) : null));
  const chips = h('div', { class: 'inst-filters', role: 'group', 'aria-label': t('discover_versions.filter_label') });
  const body = h('div', { class: 'version-list' }, h('div', { class: 'skeleton dialog-sk' }));
  const dlg = openDialog({ title: t('discover_versions.title_versions', { title: hit.title }), body: h('div', { class: 'version-drawer' }, head, chips, body), shape: 'drawer', from,
    actions: [h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, t('common.close'))] });
  try {
    const versions = await api.list_content_versions(hit.source, hit.id, hit.kind, mc, loader, true);
    if (!versions.length) { body.replaceChildren(emptyState({ flat: true, iconName: 'layers', title: t('discover_versions.no_versions_title'), body: t('discover_versions.no_versions_are_listed_for_this') })); return; }
    const list = virtualList({ className: 'version-rows', label: t('discover_versions.title_versions', { title: hit.title }), estimate: VERSION_PX, key: (v) => v.id,
      render: (v) => row(v, { canInstall, target, action: v.id === current ? t('common.installed') : action, isCurrent: v.id === current, onInstall: (x) => { dlg.close(); onInstall(x); } }) });
    let show = 'all';
    const drawChips = () => chips.replaceChildren(...Object.keys(FILTERS).filter((id) => id === 'all' || versions.some(FILTERS[id])).map((id) => chip({ label: FILTER_LABEL[id], pressed: show === id, onclick: () => { show = id; drawChips(); list.setItems(versions.filter(FILTERS[id])); } })));
    drawChips();
    body.replaceChildren(list.el);
    list.setItems(versions);
    list.attach();
    dlg.el.addEventListener('close', list.stop);
  } catch (e) {
    body.replaceChildren(inlineError(e, null));
  }
}
