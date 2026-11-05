// The Fast option of the New instance dialog: which performance mods exist for the chosen Minecraft version,
// and whether to set memory and Java tuning to the recommendation.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { checkbox } from '../../components/controls.js';
import { fastList } from '../../components/fastlist.js';
import { t } from '../../i18n.js';

const gb = (mb) => `${Math.round((mb / 1024) * 10) / 10} GB`;

export function fastPanel() {
  const selected = new Set();
  const st = { tune: true, memory: 0, ready: false };
  const el = h('div', { class: 'fast-box', hidden: true });
  const list = h('div', {});
  let seq = 0;
  const draw = (res) => {
    st.memory = res.memory_mb;
    list.replaceChildren(
      h('p', { class: 'dim' }, t('instances_fast.fabric_plus_well_known_performance_mods')),
      fastList(res.mods, selected, () => {}),
      checkbox({ name: 'fast-tune', label: t('instances_fast.set_memory_to_gb_and_a', { gb: gb(res.memory_mb) }), checked: st.tune, onChange: (v) => { st.tune = v; } }));
  };
  return {
    el: h('div', {}, el),
    show: (on) => { el.hidden = !on; },
    // Ask for the list for `mc`; `done(ok)` says whether the panel is usable (so Create can enable).
    async load(mc, done) {
      const mine = ++seq;
      st.ready = false; done(false);
      selected.clear();
      el.replaceChildren(h('div', { class: 'skeleton dialog-sk' }));
      try {
        const res = await api.fast_mode_catalog(mc);
        if (mine !== seq) return;
        el.replaceChildren(list);
        draw(res);
        st.ready = true; done(true);
      } catch (e) {
        if (mine !== seq) return;
        el.replaceChildren(h('p', { class: 'badge-bad' }, e.message), h('button', { class: 'btn btn-sm', type: 'button', onclick: () => this.load(mc, done) }, t('common.try_again')));
      }
    },
    values: () => ({ mods: [...selected], tune: st.tune }),
  };
}
