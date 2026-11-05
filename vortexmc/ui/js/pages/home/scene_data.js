// Everything the hero needs before it can paint without a jump: the picture (decoded), the accent, the player's skin.
// Runs once while the splash is still up; Home reuses the same promise.
import { api } from '../../api.js';
import { MAX_CYCLE, pickBackdrop, preloadImage } from '../../hero/backdrop.js';
import { extractAccent } from '../../hero/accent.js';
import { sceneFor } from '../../hero/scene.js';
import { resolveSkin } from '../../hero/stage.js';

export async function prepareScene(instance, prefs, ui, account) {
  const look = sceneFor(instance);
  let shots = [];
  let pinned = null;
  if (prefs.hero) {
    pinned = await api.get_screenshot_wallpaper(instance.id).catch(() => null);
    if (pinned) shots = [pinned];     // the player's own pick beats the newest picture
    else if (prefs.cycle) shots = await api.list_screenshots(instance.id, MAX_CYCLE).catch(() => []);
    else shots = await api.latest_screenshot(instance.id).then((s) => (s ? [s] : []), () => []);
  }
  const userImage = ui.bg_image ? window.__vxTheme.mediaUrl(ui.bg_image) : '';
  let pick = pickBackdrop({ shots, userImage, cycle: prefs.cycle && !pinned });
  // A picture that cannot be loaded falls through to the next kind, so the hero never shows a broken image.
  if (pick.kind === 'screenshot' && !(await preloadImage(pick.urls[0]))) pick = pickBackdrop({ shots: [], userImage, cycle: false });
  if (pick.kind === 'image' && !(await preloadImage(pick.urls[0]))) pick = pickBackdrop({});
  const extracted = pick.urls.length ? await extractAccent(pick.urls[0]) : null;
  const accent = extracted ?? look.accent;
  if (prefs.skin !== 'off') await resolveSkin(account, accent).catch(() => null);
  return { instance, look, backdrop: pick, accent };
}
