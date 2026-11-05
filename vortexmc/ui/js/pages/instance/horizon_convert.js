// Convert to a new instance: the only way between channels. The original is never changed.
import { api } from '../../api.js';
import { confirmDialog } from '../../components/dialog.js';
import { toast } from '../../components/toast.js';
import { waitTask } from '../../components/waittask.js';
import { t } from '../../i18n.js';

export const convertLabel = (instance) => t(instance.horizon_channel === 'native' ? 'channel.convert_to_nightly' : 'channel.convert_to_native');

export async function convertInstance(instance) {
  const to = instance.horizon_channel === 'native' ? 'nightly' : 'native';
  const native = to === 'native';
  const yes = await confirmDialog({ title: t(native ? 'channel.convert_title_native' : 'channel.convert_title_nightly'), body: t(native ? 'channel.convert_body_native' : 'channel.convert_body_nightly'), confirm: t('channel.convert_go') });
  if (!yes) return;
  try {
    const task = await api.horizon_convert_instance(instance.id, true);
    const end = await waitTask(task.id);
    if (end.state === 'done') { toast.success(t('channel.converted')); location.hash = '#/instances'; } else if (end.state === 'error') toast.error(end.error);
  } catch (e) { toast.error(e.message); }
}
