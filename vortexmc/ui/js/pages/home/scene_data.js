// Everything the hero needs before it can paint without a jump: the instance's look and the player's skin (decoded).
// Runs once while the splash is still up; Home reuses the same promise. The picture behind the hero is the app's own
// static backdrop (shell.css), so nothing is loaded for it here.
import { sceneFor } from '../../hero/scene.js';
import { resolveHeroSkin } from '../../hero/stage.js';

export async function prepareScene(instance, prefs, ui, account) {
  const look = sceneFor(instance ?? { id: 'first', loader: '' });
  const accent = ui.accent;
  if (prefs.skin !== 'off') await resolveHeroSkin(ui, account, accent).catch(() => null);
  return { instance, look, accent };
}
