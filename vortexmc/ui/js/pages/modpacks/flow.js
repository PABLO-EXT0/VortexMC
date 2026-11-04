// Modpack install flows: from a file on this computer or from Modrinth/CurseForge. Download -> review -> install as a new instance.
import { api } from '../../api.js';
import { toast } from '../../components/toast.js';
import { waitTask } from '../../components/waittask.js';
import { reviewDialog } from '../../components/packreview.js';

const forget = (handle) => api.discard_modpack(handle).catch(() => { /* already gone */ });

// Review a downloaded/picked archive, then install it. Returns true when an instance was created.
export async function reviewAndInstall(handle) {
  let review;
  try {
    review = await api.review_modpack(handle);
  } catch (e) {
    await forget(handle);
    toast.error(e.message);
    return false;
  }
  const options = await reviewDialog(review);
  if (!options) { await forget(handle); return false; }
  try {
    const { instance, task } = await api.install_modpack(handle, options);
    toast.info(`Installing ${instance.name}`);
    const { state, error } = await waitTask(task.id);
    if (state === 'done') {
      toast.success(`${instance.name} is ready`);
      location.hash = `#/instance?id=${encodeURIComponent(instance.id)}`;
      return true;
    }
    if (state === 'error') toast.error(error || 'The modpack could not be installed');
  } catch (e) {
    await forget(handle);
    toast.error(e.message);
  }
  return false;
}

export async function importFromFile() {
  try {
    const picked = await api.pick_modpack_file();
    if (picked) await reviewAndInstall(picked.handle);
  } catch (e) { toast.error(e.message); }
}

// versionId '' picks the newest release that can be downloaded from here.
export async function installFromSite(hit, versionId = '') {
  try {
    let id = versionId;
    if (!id) {
      const versions = await api.list_content_versions(hit.source, hit.id, 'modpack', '', '', true);
      const pick = versions.find((v) => v.downloadable && v.channel === 'release') ?? versions.find((v) => v.downloadable);
      if (!pick) { toast.error(`${hit.title} can only be downloaded from its website`); return false; }
      id = pick.id;
    }
    const { handle, task } = await api.fetch_modpack(hit.source, hit.id, id);
    toast.info(`Downloading ${hit.title}`);
    const { state, error } = await waitTask(task.id);
    if (state !== 'done') {
      await forget(handle);
      if (state === 'error') toast.error(error || 'The modpack could not be downloaded');
      return false;
    }
    return await reviewAndInstall(handle);
  } catch (e) {
    toast.error(e.message);
    return false;
  }
}
