// Which picture sits behind the hero. Order: the instance's newest screenshot, then the picture the player chose in
// Settings > Background, then a generated scene (no picture; css draws it from the instance accent).
export const MAX_CYCLE = 8;

// `prefer` (the theme's backdrop setting) narrows that: scene, panorama, game = no picture here (hero/panorama decides), image = skip screenshots,
// screenshot = skip the chosen picture. A choice with nothing to show falls through to the generated scene.
export function pickBackdrop({ shots = [], userImage = '', cycle = false, prefer = 'auto' } = {}) {
  if (prefer === 'scene' || prefer === 'panorama' || prefer === 'game') return { kind: 'scene', urls: [] };
  const urls = prefer === 'image' ? [] : shots.map((s) => s?.url).filter((u) => typeof u === 'string' && u !== '');
  if (prefer === 'screenshot') userImage = '';
  if (urls.length) return { kind: 'screenshot', urls: cycle ? urls.slice(0, MAX_CYCLE) : urls.slice(0, 1) };
  if (userImage) return { kind: 'image', urls: [userImage] };
  return { kind: 'scene', urls: [] };
}

// Resolves with the url once the browser can paint it, or null (missing file, no permission): the caller then
// falls through to the next kind instead of showing a broken picture.
export function preloadImage(url) {
  return new Promise((resolve) => {
    const img = new Image();
    img.onload = () => resolve(img.decode ? img.decode().then(() => url, () => url) : url);
    img.onerror = () => resolve(null);
    img.src = url;
  });
}
