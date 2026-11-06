// Mock mode only (?mock=1): walks Accounts and Horizon through every Microsoft state without a real sign-in. The state lives
// in mock_login.js; nothing here exists for a real backend.
import { api } from '../../api.js';
import { store } from '../../store.js';
import { h } from '../../components/dom.js';
import { select, segmented, toggle, field } from '../../components/controls.js';
import { FAILURE_KINDS } from '../../components/login_views.js';
import { t } from '../../i18n.js';

export function devPanel() {
  const dev = window.__vxMockDev;
  const set = async (patch) => { dev.apply(patch); store.set({ info: await api.app_info() }); };
  return h('section', { class: 'card stack acct-dev', 'aria-label': t('dev.title') }, h('h3', {}, t('dev.title')), h('p', { class: 'dim' }, t('dev.body')),
    h('div', { class: 'settings-body' },
      field(t('dev.flag'), segmented({ name: 'dev-flag', label: t('dev.flag'), value: dev.state.flag, onChange: (flag) => set({ flag }),
        options: [['off', t('common.off')], ['on', t('dev.on')], ['unconfigured', t('dev.unconfigured')]] })),
      field(t('dev.accounts'), select({ name: 'dev-accounts', label: t('dev.accounts'), value: dev.state.accounts, onChange: (accounts) => set({ accounts }),
        options: [['keep', t('dev.keep')], ['none', t('dev.none')], ['offline', t('dev.offline_only')], ['owner', t('dev.owner')], ['no_license', t('dev.no_license')], ['expired', t('dev.expired')]] })),
      field(t('dev.outcome'), select({ name: 'dev-outcome', label: t('dev.outcome'), value: dev.state.outcome, onChange: (outcome) => set({ outcome }),
        options: [['', t('dev.success')], ['nolicence', t('dev.success_no_license')], ['early', t('dev.early')], ...FAILURE_KINDS.map((k) => [k, k])] })),
      field(t('dev.gate'), toggle({ name: 'dev-gate', label: t('dev.gate'), checked: dev.state.gate, onChange: (gate) => set({ gate }) }), t('dev.gate_hint')),
      field(t('dev.tokens'), toggle({ name: 'dev-tokens', label: t('dev.tokens'), checked: dev.state.memory, onChange: (memory) => set({ memory }) }))));
}
