// Open a web page in the player's browser. Modrinth and CurseForge pages open at once; any other address asks first
// (the backend decides and refuses without the confirmation, so this cannot be skipped from the page).
import { api } from '../api.js';
import { confirmDialog } from './dialog.js';
import { toast } from './toast.js';
import { t } from '../i18n.js';

export async function openPage(url) {
  try {
    await api.open_content_page(url);
  } catch (e) {
    if (e.code !== 'confirm_required') { toast.error(e.message); return; }
    const ok = await confirmDialog({ title: t('external.open_host', { host: e.details?.host ?? t('external.this_site') }), body: t('external.message_it_opens_in_your_browser', { message: e.message }), confirm: t('external.open_in_browser') });
    if (!ok) return;
    try { await api.open_content_page(url, true); } catch (err) { toast.error(err.message); }
  }
}
