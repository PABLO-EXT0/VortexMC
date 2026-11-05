// Mock screenshot methods (?mock=1). `&shots=empty` starts with none; window.__mockAddShot(id) acts as the game taking one.
export function mockShots({ ok, play, feel }) {
  window.__mockAddShot = (id) => play().addShot(id);
  const trash = async (id, shot) => {
    const gone = play().deleteShot(id, shot);
    const entry = await feel().trashed('screenshot', gone?.name ?? shot, id);
    return entry.data?.id ?? entry.id;
  };
  return {
    list_screenshots: (id, limit) => play().shots(id, limit),
    delete_screenshot: async (id, shot) => ok([await trash(id, shot)]),
    delete_screenshots: async (id, shots) => { const out = []; for (const s of shots) out.push(await trash(id, s)); return ok(out); },
    screenshots_signature: (id) => play().signature(id),
    latest_screenshot: (id) => play().latestShot(id),
    get_screenshot_wallpaper: (id) => play().wallpaper(id),
    set_screenshot_wallpaper: (id, shot) => play().wallpaper(id, shot).then(() => ok(true)),
    put_screenshot_thumb: () => ok(true),
    save_screenshot_as: () => ok(true),
    export_screenshots: (id, shots) => ok(shots.length),
  };
}
