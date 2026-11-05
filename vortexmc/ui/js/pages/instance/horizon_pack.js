// .hpack: the import review screen before anything is installed, and export when a set is worth sharing.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { banner } from '../../components/ui.js';
import { checkbox, formField } from '../../components/controls.js';
import { openDialog } from '../../components/dialog.js';
import { reviewDialog } from '../../components/packreview.js';
import { toast } from '../../components/toast.js';
import { waitTask } from '../../components/waittask.js';
import { t } from '../../i18n.js';

export async function runPackReview(instance, review, onChanged) {
  const answer = await reviewDialog(review);
  if (!answer) { api.horizon_pack_discard(review.handle).catch(() => {}); return; }
  try {
    const task = await api.horizon_pack_install(instance.id, review.handle, true);
    const end = await waitTask(task.id);
    if (end.state === 'done') toast.success(end.result.ready ? t('hmods.pack_done', { count: end.result.mods }) : t('hmods.pack_done_prepare', { count: end.result.mods }));
    else if (end.state === 'error') toast.error(end.error);
  } catch (e) { toast.error(e.message); }
  onChanged?.();
}

export async function installListedPack(instance, projectId, onChanged) {
  try {
    const task = await api.horizon_pack_review(instance.id, projectId);
    const end = await waitTask(task.id);
    if (end.state === 'done') await runPackReview(instance, end.result, onChanged);
    else if (end.state === 'error') toast.error(end.error);
  } catch (e) { toast.error(e.message); }
}

export async function exportPack(instance) {
  let plan;
  try { plan = await api.horizon_pack_export_plan(instance.id); } catch (e) { toast.error(e.message); return; }
  const st = { version: '1.0.0', settings: false };
  const input = h('input', { class: 'input', type: 'text', value: st.version, maxlength: '32', 'aria-label': t('hmods.version'), oninput: (e) => { st.version = e.target.value.trim(); } });
  const go = async () => {
    try {
      const done = await api.horizon_pack_export(instance.id, st.version, st.settings);
      dlg.close();
      toast.success(t('hmods.exported', { file: done.file }));
    } catch (e) { toast.error(e.message); }
  };
  const dlg = openDialog({ title: t('hmods.export_pack'), body: h('div', { class: 'stack' },
    h('p', { class: 'dim' }, t('hmods.export_counts', { count: plan.mods.length })),
    plan.left_out.length ? banner({ kind: 'warning', title: t('hmods.left_out', { count: plan.left_out.length }), body: plan.left_out.map((m) => m.name).join(', ') }) : null,
    formField({ label: t('hmods.version'), control: input, id: 'hpack-version' }),
    checkbox({ name: 'hpack-settings', label: t('hmods.include_settings'), checked: false, onChange: (on) => { st.settings = on; } })),
  actions: [h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, t('common.cancel')), h('button', { class: 'btn btn-primary', type: 'button', disabled: !plan.mods.length || null, onclick: go }, t('common.export'))] });
}
