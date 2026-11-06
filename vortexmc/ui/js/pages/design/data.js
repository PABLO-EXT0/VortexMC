// Gallery > Data: cards in every state, stat tiles with odometer numbers, avatars, list rows, table, key-value, keys.
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { badge, button } from '../../components/ui.js';
import { avatar } from '../../components/avatar.js';
import { setOdometer, statTile } from '../../components/stat.js';
import { formatNumber } from '../../components/format.js';
import { flagBadges, timeLeft, worldRow } from '../../components/world_row.js';
import { block, caption, force, states } from './kit.js';
import { t } from '../../i18n.js';

function instanceCard(extra = {}) {
  return h('div', { class: 'card card-interactive gx-card', tabindex: '0', ...extra },
    h('div', { class: 'card-head' }, h('div', { class: 'stack gx-tight' }, h('strong', {}, t('gx.fabulous_survival')), h('span', { class: 'dim t-small' }, t('gx.fabric_1_21'))),
      badge(t('gx.ready'), 'ok', { dot: true })));
}

function cards() {
  return block(t('gx.cards'), t('gx.cards_note'),
    states([[t('gx.state_default'), instanceCard()], [t('gx.state_hover'), force(instanceCard(), 'is-hover')], [t('gx.state_pressed'), force(instanceCard(), 'is-active')],
      [t('gx.state_focus'), force(instanceCard(), 'is-focus')], [t('gx.state_selected'), instanceCard({ 'aria-selected': 'true' })],
      [t('gx.state_disabled'), instanceCard({ 'aria-disabled': 'true', tabindex: '-1' })]]));
}

const hours = (s) => t('gx.hours_short', { n: formatNumber(s / 3600, { maximumFractionDigits: 0 }) });

function stats() {
  const tiles = [
    statTile({ label: t('gx.time_played'), value: 456120, format: hours, iconName: 'clock', delta: 1, deltaText: t('gx.this_week', { n: 6 }) }),
    statTile({ label: t('common.instances'), value: 12, iconName: 'box' }),
    statTile({ label: t('gx.launches'), value: 1384, iconName: 'play', delta: -1, deltaText: t('gx.fewer_than_last_week') }),
    statTile({ label: t('gx.mods_installed'), value: 0, iconName: 'puzzle', loading: true }),
  ];
  const replay = () => {
    const [time, inst, launches] = tiles.map((tile) => tile.querySelector('.odo-wrap'));
    setOdometer(time, 456120 + Math.round(Math.random() * 90000));
    setOdometer(inst, 9 + Math.round(Math.random() * 6));
    setOdometer(launches, 1300 + Math.round(Math.random() * 400));
  };
  return block(t('gx.stats'), t('gx.stats_note'), h('div', { class: 'stat-tiles' }, tiles), h('div', {}, button({ label: t('gx.change_numbers'), size: 'sm', icon: 'refresh-cw', onclick: replay })));
}

function avatars() {
  const nobody = { id: 'gx-a', name: 'Pixelwright', skin_url: '' };   // i18n-ok: a player name
  const other = { id: 'gx-b', name: 'moss_tender', skin_url: '' };
  return block(t('gx.avatars'), t('gx.avatars_note'),
    states([[t('gx.size_n', { n: 24 }), avatar(nobody, { size: 24 })], [t('gx.size_n', { n: 32 }), avatar(other, { size: 32 })], [t('gx.size_n', { n: 40 }), avatar(nobody, { status: 'online' })],
      [t('gx.size_n', { n: 56 }), avatar(other, { size: 56, status: 'busy' })], [t('gx.active_account'), avatar(nobody, { ring: true, status: 'online' })],
      [t('gx.signed_out'), avatar(other, { status: 'error' })]]));
}

const MODS = () => [
  [t('gx.sodium'), '0.6.3', '1.2 MB', 'ok', t('gx.enabled')],
  [t('gx.lithium'), '0.14.3', '640 kB', 'ok', t('gx.enabled')],
  [t('gx.iris'), '1.8.1', '3.4 MB', 'warn', t('gx.update_available')],
  [t('gx.entity_culling'), '1.7.2', '210 kB', '', t('gx.disabled')],
];

function lists() {
  const rows = MODS();
  const row = ([name, ver, , kind, state], cls = '') => h('div', { class: `list-row ${cls}`.trim(), 'aria-selected': cls === 'is-selected' ? 'true' : null },
    h('span', { class: 'list-lead' }, icon('puzzle')), h('div', { class: 'list-main' }, h('span', {}, name), h('span', { class: 'dim t-small' }, ver)), badge(state, kind));
  return block(t('gx.lists'), t('gx.lists_note'),
    h('div', { class: 'list' }, row(rows[0]), row(rows[1], 'is-hover'), row(rows[2], 'is-selected'), row(rows[3], 'is-disabled'),
      h('div', { class: 'list-row is-error' }, h('span', { class: 'list-lead' }, icon('triangle-alert')),
        h('div', { class: 'list-main' }, h('span', {}, t('gx.broken_jar')), h('span', { class: 'dim t-small' }, t('gx.broken_jar_body'))), badge(t('gx.issues'), 'bad')),
      h('div', { class: 'list-row', 'aria-busy': 'true' }, h('span', { class: 'skeleton list-lead' }), h('div', { class: 'list-main gx-grow' }, h('div', { class: 'skeleton sk-line' }), h('div', { class: 'skeleton sk-line short' })))),
    caption(t('gx.table')),
    h('table', { class: 'table' },
      h('thead', {}, h('tr', {}, h('th', { 'aria-sort': 'ascending' }, t('gx.mod'), ' ', icon('arrow-up')), h('th', {}, t('common.version')), h('th', { class: 'num' }, t('gx.size')))),
      h('tbody', {}, rows.map(([a, b, c], i) => h('tr', { 'aria-selected': i === 1 ? 'true' : null }, h('td', {}, a), h('td', { class: 'dim' }, b), h('td', { class: 'num' }, c))))),
    h('div', { class: 'gx-form' },
      h('dl', { class: 'kv' }, h('dt', {}, t('gx.java')), h('dd', {}, '21.0.5+11'), h('dt', {}, t('common.memory')), h('dd', {}, '6144 MB'), h('dt', {}, t('gx.loader_version')), h('dd', {}, '0.16.9')),
      h('div', { class: 'row' }, h('span', { class: 'kbd' }, t('gx.ctrl')), h('span', { class: 'kbd' }, 'K'), h('span', { class: 'dim' }, t('gx.opens_palette')))));
}

// P10 composite: the world row of the Worlds tab, the Transfer sheet and Trash > Worlds.
function worlds() {
  const w = { title: t('gx.world_name'), folder: 'World',   // i18n-ok: a folder name
    mode: t('gx.survival'), version: '1.21.4', size: 184_000_000, last_played: Date.now() / 1000 - 3600 };
  const box = () => h('span', { class: 'check xfer-check' }, h('input', { type: 'checkbox', 'aria-label': t('gx.select_world') }), h('span', { class: 'check-box', 'aria-hidden': 'true' }));
  return block(t('gx.world_rows'), t('gx.world_rows_note'),
    h('div', { class: 'list' },
      worldRow(w, { lead: box() }),
      worldRow(w, { lead: box(), selected: true }),
      worldRow(w, { lead: box(), cls: 'is-dragging' }),
      worldRow(w, { tail: [h('div', { class: 'xfer-marks' }, flagBadges([{ level: 'red', code: 'newer' }, { level: 'blue', code: 'modded', loader: 'fabric' }]))] }),
      worldRow(w, { tail: [h('div', { class: 'xfer-marks' }, flagBadges([{ level: 'amber', code: 'older' }]))] }),
      worldRow(w, { cls: 'world-trash-row', meta: t('gx.world_trash_meta'), tail: [h('div', { class: 'xfer-marks' }, badge(timeLeft(5 * 3600), 'warn', { dot: true }))] }),
      worldRow({ ...w, damaged: true }, { tail: [badge(t('instance_worlds.cannot_read_level_dat'), 'warn')] })),
    h('div', { class: 'xfer-shelf' }, h('div', { class: 'xfer-shelf-list' }, h('div', { class: 'chip xfer-drop' }, icon('box', 16), t('gx.fabulous_survival')),
      h('div', { class: 'chip xfer-drop drop-target' }, icon('box', 16), t('gx.drop_target')))));
}

export default () => [cards(), stats(), avatars(), lists(), worlds()];
