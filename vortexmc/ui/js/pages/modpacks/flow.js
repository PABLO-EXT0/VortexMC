// Modpack install flows: from a file on this computer or from Modrinth/CurseForge. Download -> review -> install as a new instance.
import { api } from '../../api.js';
import { toast } from '../../components/toast.js';
import { waitTask } from '../../components/waittask.js';
import { reviewDialog } from '../../components/packreview.js';
import { t } from '../../i18n.js';

const forget = (handle) => api.discard_modpack(handle).catch(() => { /* already gone */ });

// Review a downloaded/picked archive, then install it. Returns true when an instance was created.
export async function reviewAndInstall(handle, kind = 'modpack', onTask) {
  const inst = kind === 'instance';
  let review;
  try {
    review = await (inst ? api.review_instance_import(handle) : api.review_modpack(handle));
  } catch (e) {
    await forget(handle);
    toast.error(e.message);
    return false;
  }
  const options = await reviewDialog(review);
  if (!options) { await forget(handle); return false; }
  try {
    const { instance, task } = await (inst ? api.install_instance_import(handle, options) : api.install_modpack(handle, options));
    toast.info(t('modpacks_flow.installing_name', { name: instance.name }));
    onTask?.(task.id);
    const { state, error } = await waitTask(task.id);
    if (state === 'done') {
      toast.success(t('modpacks_flow.name_is_ready', { name: instance.name }));
      location.hash = `#/instance?id=${encodeURIComponent(instance.id)}`;
      return true;
    }
    if (state === 'error') toast.error(error || (inst ? t('modpacks_flow.the_instance_could_not_be_imported') : t('modpacks_flow.the_modpack_could_not_be_installed')));
  } catch (e) {
    await forget(handle);
    toast.error(e.message);
  }
  return false;
}

// An instance exported as a .zip (VortexMC backup, Prism or MultiMC export, or a bare game folder): review, then import as a new instance.
export async function importInstanceZip() {
  try {
    const picked = await api.pick_instance_zip();
    if (picked) await reviewAndInstall(picked.handle, 'instance');
  } catch (e) { toast.error(e.message); }
}

export async function importFromFile() {
  try {
    const picked = await api.pick_modpack_file();
    if (picked) await reviewAndInstall(picked.handle);
  } catch (e) { toast.error(e.message); }
}

// versionId '' picks the newest release that can be downloaded from here.
export async function installFromSite(hit, versionId = '', onTask) {
  try {
    let id = versionId;
    if (!id) {
      const versions = await api.list_content_versions(hit.source, hit.id, 'modpack', '', '', true);
      const pick = versions.find((v) => v.downloadable && v.channel === 'release') ?? versions.find((v) => v.downloadable);
      if (!pick) { toast.error(t('modpacks_flow.title_can_only_be_downloaded_from', { title: hit.title })); return false; }
      id = pick.id;
    }
    const { handle, task } = await api.fetch_modpack(hit.source, hit.id, id);
    toast.info(t('modpacks_flow.downloading_title', { title: hit.title }));
    onTask?.(task.id);
    const { state, error } = await waitTask(task.id);
    if (state !== 'done') {
      await forget(handle);
      if (state === 'error') toast.error(error || t('modpacks_flow.the_modpack_could_not_be_downloaded'));
      return false;
    }
    return await reviewAndInstall(handle, 'modpack', onTask);
  } catch (e) {
    toast.error(e.message);
    return false;
  }
}
