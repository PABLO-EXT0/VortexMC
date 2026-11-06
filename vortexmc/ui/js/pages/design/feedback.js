// Gallery > Feedback: banners, badges, chips, progress bars and rings, skeletons, empty, error and offline states.
import { h } from '../../components/dom.js';
import { badge, banner, button, chip, progressBar, progressRing, setProgress, skeletonLines } from '../../components/ui.js';
import { emptyState } from '../../components/states.js';
import { formatBytes } from '../../components/format.js';
import { block, caption, states } from './kit.js';
import { t } from '../../i18n.js';

function banners() {
  return block(t('gx.banners'), t('gx.banners_note'),
    h('div', { class: 'stack' },
      banner({ kind: 'info', title: t('gx.java_download'), body: t('gx.java_download_body') }),
      banner({ kind: 'success', title: t('common.installed'), body: t('gx.installed_body') }),
      banner({ kind: 'warning', title: t('gx.wrong_version'), body: t('gx.wrong_version_body'), actions: [button({ label: t('gx.install_anyway'), size: 'sm' })] }),
      banner({ kind: 'danger', title: t('gx.modrinth_down'), body: t('gx.modrinth_down_body'), actions: [button({ label: t('common.try_again'), icon: 'refresh-cw', size: 'sm' })] }),
      banner({ kind: 'offline', title: t('gx.offline'), body: t('gx.offline_body'), onDismiss: () => {} })));
}

function badgesAndChips() {
  const toggleChip = (e) => e.currentTarget.setAttribute('aria-pressed', String(e.currentTarget.getAttribute('aria-pressed') !== 'true'));
  return block(t('gx.badges_chips'), t('gx.badges_chips_note'),
    caption(t('gx.status_badges')),
    h('div', { class: 'row' }, badge(t('gx.ready'), 'ok', { dot: true }), badge(t('common.running'), 'ok', { live: true }), badge(t('gx.updating'), 'info', { dot: true }),
      badge(t('gx.needs_repair'), 'warn', { dot: true }), badge(t('gx.issues'), 'bad', { dot: true }), badge(t('common.fabric'), 'accent'), badge(t('gx.vanilla')), badge('3', '', { count: true })),
    caption(t('gx.filter_chips')),
    h('div', { class: 'row' },
      chip({ label: t('common.fabric'), pressed: true, onclick: toggleChip }), chip({ label: t('gx.quilt'), onclick: toggleChip }), chip({ label: t('gx.optimization'), onclick: toggleChip }),
      h('button', { class: 'chip', type: 'button', disabled: true, 'aria-pressed': 'false' }, t('gx.state_disabled')),
      chip({ label: t('gx.version_1_21'), onRemove: (el) => el.remove() }), chip({ label: t('gx.client_side'), onRemove: (el) => el.remove() })));
}

function progress() {
  const done = progressBar(1); done.classList.add('is-done');
  const failed = progressBar(0.7); failed.classList.add('is-error');
  const paused = progressBar(0.48); paused.classList.add('is-paused');
  const live = progressBar(0.12);
  const meta = h('div', { class: 'progress-meta' }, h('span', {}, t('gx.downloading_assets')), h('span', {}, `${formatBytes(12.6e6)} / ${formatBytes(104e6)}`));
  const ringLive = progressRing(0.12, { size: 'lg', showValue: true });
  let p = 0.12;
  const step = () => { p = p >= 1 ? 0.05 : Math.min(1, p + 0.17); setProgress(live, p); setProgress(ringLive, p); };
  const ringDone = progressRing(1); ringDone.classList.add('is-done');
  const ringErr = progressRing(0.4); ringErr.classList.add('is-error');
  return block(t('gx.progress'), t('gx.progress_note'),
    h('div', { class: 'stack' }, meta, live, h('div', {}, button({ label: t('gx.advance'), size: 'sm', onclick: step }))),
    states([[t('gx.state_indeterminate'), progressBar(null)], [t('gx.state_paused'), paused], [t('gx.state_error'), failed], [t('gx.state_done'), done]]),
    caption(t('gx.rings')),
    states([[t('gx.state_progress'), ringLive], [t('gx.state_indeterminate'), progressRing(null)], [t('gx.small'), progressRing(0.66, { size: 'sm' })],
      [t('gx.state_done'), ringDone], [t('gx.state_error'), ringErr]]),
    caption(t('gx.busy_button')), h('div', { class: 'row' }, button({ label: t('gx.installing'), variant: 'primary', busy: true })),
    caption(t('gx.skeletons')),
    h('div', { class: 'row gx-skeletons' }, h('div', { class: 'skeleton sk-circle' }), h('div', { class: 'gx-grow' }, skeletonLines(3))));
}

function emptyStates() {
  return block(t('gx.states'), t('gx.states_note'),
    h('div', { class: 'gx-empties' },
      emptyState({ title: t('gx.no_instances'), body: t('gx.no_instances_body'), iconName: 'box', action: button({ label: t('common.new_instance'), icon: 'plus', variant: 'primary' }) }),
      emptyState({ title: t('gx.no_results'), body: t('gx.no_results_body'), iconName: 'search', tone: 'muted', action: button({ label: t('gx.clear_filters') }) }),
      emptyState({ title: t('gx.list_failed'), body: t('gx.list_failed_body'), iconName: 'triangle-alert', tone: 'danger', action: button({ label: t('common.try_again'), icon: 'refresh-cw' }) }),
      emptyState({ title: t('gx.offline'), body: t('gx.offline_state_body'), iconName: 'wifi-off', tone: 'muted', action: button({ label: t('gx.show_installed') }) })));
}

export default () => [banners(), badgesAndChips(), progress(), emptyStates()];
