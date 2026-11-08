// The trust gate: names, versions, sha256, signature and source of every mod, and an explicit yes. Never default on.
// Nothing here can start a build alone: the backend hands out a one-use token only for the review shown here.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { openDialog } from '../../components/dialog.js';
import { banner, badge } from '../../components/ui.js';
import { checkbox } from '../../components/controls.js';
import { formatBytes } from '../../components/format.js';
import { t } from '../../i18n.js';

const SIGNATURE = {
  minisign: () => [t('horizon_native.sig_minisign'), 'ok'],
  registry: () => [t('horizon_native.sig_registry'), ''],
  unsigned: () => [t('horizon_native.sig_unsigned'), 'warn'],
};
const PROFILE_NAME = { performance: 'horizon_native.profile_performance', dev: 'horizon_native.profile_dev', release: 'horizon_native.profile_release' };
const SOURCE = { registry: 'horizon_native.source_registry', local: 'horizon_native.source_local', unverified: 'horizon_native.source_unverified' };

export function estimateText(est) {
  if (!est || !est.minutes_high) return t('horizon_native.estimate_none');
  return t('horizon_native.estimate', { low: est.minutes_low, high: est.minutes_high, size: formatBytes(est.bytes), free: formatBytes(est.free_bytes) });
}

function modRow(mod) {
  const [label, kind] = SIGNATURE[mod.signature]?.() ?? SIGNATURE.unsigned();
  return h('li', { class: 'trust-row' },
    h('div', { class: 'trust-head' }, h('strong', {}, mod.id), h('span', { class: 'dim' }, mod.version), badge(label, kind)),
    h('div', { class: 'dim trust-source' }, t(SOURCE[mod.source] ?? SOURCE.local)),
    h('code', { class: 'trust-hash' }, mod.sha256));
}

// Resolves with a confirmation token, or null when the player backs out.
export function trustDialog(review) {
  return new Promise((resolve) => {
    let answered = null;
    let accepted = false;
    const go = h('button', { class: 'btn btn-danger', type: 'button', disabled: true }, t('horizon_native.trust_build'));
    const dlg = openDialog({ title: t('horizon_native.trust_title'), wide: true, body: h('div', { class: 'stack' },
      banner({ kind: 'warning', title: review.sentence, body: t('horizon_native.trust_body') }),
      review.warning ? banner({ kind: 'danger', title: t('horizon_native.trust_unsigned_title'), body: review.warning }) : null,
      review.foreign?.length ? banner({ kind: 'danger', title: t('horizon_native.trust_try_title'), body: review.try_warning }) : null,
      review.foreign?.length ? h('ul', { class: 'trust-list' }, review.foreign.map((f) => h('li', { class: 'dim' }, t('horizon_native.trust_foreign', { id: f.id, commit: f.commit })))) : null,
      h('ul', { class: 'trust-list' }, review.mods.map(modRow)),
      h('p', { class: 'dim' }, t('horizon_native.trust_target', { commit: review.commit, base: review.base })),
      h('p', { class: 'dim' }, t('horizon_native.trust_profile', { profile: t(PROFILE_NAME[review.profile] ?? PROFILE_NAME.performance) })),
      review.isolate ? h('p', { class: 'dim' }, t('horizon_native.trust_isolate')) : null,
      h('p', { class: 'dim' }, estimateText(review.estimate)),
      h('p', { class: 'dim' }, t('horizon_native.trust_hosts')),
      review.note ? h('p', { class: 'dim' }, review.note) : null,
      checkbox({ name: 'trust-accept', label: t('horizon_native.trust_accept'), checked: false, onChange: (v) => { accepted = v; go.disabled = !v; } })),
    actions: [h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, t('common.cancel')), go] });
    go.addEventListener('click', async () => {
      go.disabled = true;
      try {
        answered = await api.horizon_native_confirm(review.review_id, review.fingerprint, accepted);
        dlg.close();
      } catch (e) {
        go.textContent = e.message;
      }
    });
    dlg.el.addEventListener('close', () => resolve(answered));
  });
}
