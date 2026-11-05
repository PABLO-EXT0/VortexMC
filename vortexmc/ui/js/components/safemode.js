// Safe mode: start an instance with every mod off and default JVM settings. Offered from the issues panel, the
// "will not start" dialog and after a crash.
import { api } from '../api.js';
import { confirmDialog } from './dialog.js';
import { toast } from './toast.js';
import { t } from '../i18n.js';

export async function startSafeMode(instance) {
  const ok = await confirmDialog({ title: t('safemode.start_name_in_safe_mode', { name: instance.name }), confirm: t('common.start_in_safe_mode'),
    body: t(instance.type === 'horizon' ? 'safemode.horizon_body' : 'safemode.every_mod_is_turned_off_for') });
  if (!ok) return false;
  try {
    await api.launch_safe_mode(instance.id);
    toast.info(t('safemode.starting_in_safe_mode'));
    return true;
  } catch (e) {
    toast.error(e.message);
    return false;
  }
}
