// Gallery: the pieces Settings, Security, Trash, servers and the import wizard add.
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { badge, button, progressBar } from '../../components/ui.js';
import { field, toggle } from '../../components/controls.js';
import { serverSignal } from '../../components/server_signal.js';
import { t } from '../../i18n.js';
import { block, noop, states } from './kit.js';

const seal = (worst) => h('span', { class: 'sec-verdict', dataset: { worst } }, h('span', { class: 'sec-seal' }, icon(worst === 'ok' ? 'shield-check' : 'triangle-alert', 24)));
const track = (n) => h('ol', { class: 'import-track' }, [1, 2, 3, 4].map((i) => h('li', { class: i < n ? 'is-done' : i === n ? 'is-now' : '' }, h('span', { class: 'import-dot' }, i < n ? icon('check', 16) : String(i)))));

export default function () {
  return [
    block(t('gx_sys.settings_row'), h('div', { class: 'settings-body' },
      field(t('gx_sys.row_label'), toggle({ name: 'gx-row', label: t('gx_sys.row_label'), checked: true, onChange: noop }), t('gx_sys.row_hint')),
      field(t('gx_sys.row_label_2'), button({ label: t('common.open'), size: 'sm' })))),
    block(t('gx_sys.verdict'), states([[t('security.active'), seal('ok')], [t('security.check'), seal('warn')], [t('security.problem'), seal('bad')]])),
    block(t('gx_sys.signal'), states([[20, serverSignal(20)], [90, serverSignal(90)], [180, serverSignal(180)], [400, serverSignal(400)]])),
    block(t('gx_sys.track'), states([[1, track(1)], [3, track(3)]])),
    block(t('gx_sys.trash'), h('div', { class: 'stack' }, progressBar(0.3, t('trash.used')), h('div', { class: 'row' }, badge(t('trash.leaving_soon'), 'warn', { dot: true })))),
  ];
}
