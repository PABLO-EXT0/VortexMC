// Every build of one project, so a specific version can be installed.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { openDialog } from '../../components/dialog.js';

const CHANNEL = { release: '', beta: 'Beta', alpha: 'Alpha' };

// Why a build cannot be installed from here, or '' when it can. Used by the modal rows and mirrored on the cards.
export function blockedReason(v, { canInstall, target }) {
  if (!canInstall) return target ? 'This instance cannot take this kind of content' : 'Pick an instance first';
  if (!v.compatible) return `Not listed for ${target || 'this instance'}`;
  return '';
}

function row(v, { canInstall, target, onInstall, action = 'Install', isCurrent = false }) {
  const mc = v.mc_versions.length > 3 ? `${v.mc_versions.slice(0, 3).join(', ')} +${v.mc_versions.length - 3}` : v.mc_versions.join(', ');
  const date = v.date ? new Date(v.date).toLocaleDateString() : '';
  const reason = isCurrent ? 'This is the installed version' : blockedReason(v, { canInstall, target });
  return h('div', { class: 'version-row' },
    h('div', { class: 'version-main' },
      h('strong', {}, v.name || v.number),
      h('span', { class: 'dim' }, [mc && `Minecraft ${mc}`, v.loaders.join(', '), date].filter(Boolean).join(' · ')),
      v.downloadable && reason ? h('span', { class: 'version-note' }, reason) : null),
    h('div', { class: 'version-side' },
      CHANNEL[v.channel] ? h('span', { class: 'badge badge-warn' }, CHANNEL[v.channel]) : null,
      v.compatible ? null : h('span', { class: 'badge badge-warn' }, 'Not for this instance'),
      v.downloadable
        // A disabled button shows no tooltip in some browsers, so the reason sits on a wrapper too.
        ? h('span', { title: reason }, h('button', { class: 'btn btn-sm', type: 'button', disabled: Boolean(reason),
          'aria-label': reason ? `${action} ${v.name || v.number} (unavailable: ${reason})` : null, onclick: () => onInstall(v) }, action))
        : h('span', { class: 'badge' }, 'Manual download')));
}

export async function versionsDialog({ hit, mc, loader, canInstall, target, onInstall, action = 'Install', current = '' }) {
  const body = h('div', { class: 'version-list' }, h('div', { class: 'skeleton dialog-sk' }));
  const dlg = openDialog({ title: `${hit.title}: versions`, body, wide: true,
    actions: [h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, 'Close')] });
  try {
    const versions = await api.list_content_versions(hit.source, hit.id, hit.kind, mc, loader, true);
    body.replaceChildren(...(versions.length ? versions.slice(0, 60).map((v) => row(v, { canInstall, target, action: v.id === current ? 'Installed' : action, isCurrent: v.id === current, onInstall: (x) => { dlg.close(); onInstall(x); } }))
      : [h('p', { class: 'dim' }, 'No versions are listed for this project.')]));
  } catch (e) {
    body.replaceChildren(h('p', { class: 'badge-bad' }, e.message));
  }
}
