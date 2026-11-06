// Everything the hero needs before it can paint without a jump: the picture (decoded), the accent, the player's skin.
// Runs once while the splash is still up; Home reuses the same promise.
import { api } from '../../api.js';
import { MAX_CYCLE, pickBackdrop, preloadImage } from '../../hero/backdrop.js';
import { extractAccent } from '../../hero/accent.js';
import { sceneFor, tintFor } from '../../hero/scene.js';
import { resolveHeroSkin } from '../../hero/stage.js';
import { pickPanorama, timeOf } from '../../hero/panorama/index.js';

export async function prepareScene(instance, prefs, ui, account) {
  const look = sceneFor(instance ?? { id: 'first', loader: '' });
  let shots = [];
  let pinned = null;
  if (prefs.hero && instance) {
    pinned = await api.get_screenshot_wallpaper(instance.id).catch(() => null);
    if (pinned) shots = [pinned];     // the player's own pick beats the newest picture
    else if (prefs.cycle) shots = await api.list_screenshots(instance.id, MAX_CYCLE).catch(() => []);
    else shots = await api.latest_screenshot(instance.id).then((s) => (s ? [s] : []), () => []);
  }
  const userImage = ui.bg_image ? window.__vxTheme.mediaUrl(ui.bg_image) : '';
  const prefer = ui.backdrop;
  let pick = pickBackdrop({ shots, userImage, cycle: prefs.cycle && !pinned, prefer });
  // A picture that cannot be loaded falls through to the next kind, so the hero never shows a broken image.
  if (pick.kind === 'screenshot' && !(await preloadImage(pick.urls[0]))) pick = pickBackdrop({ shots: [], userImage, cycle: false, prefer });
  if (pick.kind === 'image' && !(await preloadImage(pick.urls[0]))) pick = pickBackdrop({});
  const extracted = pick.urls.length ? await extractAccent(pick.urls[0]) : null;
  // One accent ramp: the app's own, unless a picture suggests a colour (then the rim light and the button match it).
  const accent = extracted ?? ui.accent;
  if (prefs.skin !== 'off') await resolveHeroSkin(ui, account, accent).catch(() => null);
  const gameFaces = ui.backdrop === 'game' && ui.pano_game
    ? await api.read_game_panorama(ui.pano_game).then((f) => f?.map((b) => `data:image/png;base64,${b}`) ?? null, () => null) : null;
  const pano = pickPanorama({ backdrop: pick, ui, gameFaces, mediaUrl: window.__vxTheme.mediaUrl });
  return { instance, look, backdrop: pick, accent, pano, time: timeOf(ui.pano_time, tintFor, new Date().getHours()), seed: look.seed };
}
