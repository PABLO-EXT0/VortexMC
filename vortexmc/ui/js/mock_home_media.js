// Mock custom skin files, stats and the cursor bridge for UI work (?mock=1). Same checks as the backend.
// Mock only: &cursor=1 pretends this desktop can report the cursor outside the window.
const q = new URLSearchParams(location.search);
const pngSize = (b64) => { try { const s = atob(String(b64).slice(0, 44)); return s.startsWith('\x89PNG') && s.slice(12, 16) === 'IHDR' ? [16, 20].map((o) => [...s.slice(o, o + 4)].reduce((n, c) => n * 256 + c.charCodeAt(0), 0)) : null; } catch { return null; } };
const asData = (b64) => `data:image/${String(b64).startsWith('/9j/') ? 'jpeg' : 'png'};base64,${b64}`;

export function mockHomeMedia({ ok, fail, config, instances }) {
  const view = () => ok(structuredClone(config()));
  const ui = () => config().ui;
  return {
    set_custom_skin: (kind, data) => {
      const size = pngSize(data);
      if (!size) return fail('validation', 'That picture is not a PNG image');
      if (kind === 'skin' && (size[0] !== 64 || (size[1] !== 64 && size[1] !== 32))) return fail('validation', `A skin must be 64x64 or 64x32 pixels; this one is ${size[0]}x${size[1]}`);
      if (kind === 'cape' && (size[0] !== 64 || size[1] !== 32)) return fail('validation', `A cape must be 64x32 pixels; this one is ${size[0]}x${size[1]}`);
      ui()[{ skin: 'skin_file', cape: 'cape_file', flat: 'flat_file' }[kind]] = asData(data);
      return view();
    },
    clear_custom_skin: (kind) => { ui()[{ skin: 'skin_file', cape: 'cape_file', flat: 'flat_file' }[kind]] = ''; return view(); },
    get_home_stats: () => {
      const list = instances();
      return ok({ playtime_s: list.reduce((n, i) => n + (i.playtime_s || 0), 0), instances: list.length, launches: list.length * 14, mods: list.filter((i) => i.loader).length * 37 });
    },
    // ?notes=github answers like GitHub does (long notes, in sections); otherwise nothing is published, so Home keeps its bundled text.
    get_release_notes: (version) => ok(q.get('notes') === 'github' ? { version, date: '2026-11-11', source: 'github', sections: [
      { title: 'Added', items: ['Eleven more app layouts in Settings > Layout: Prism Launcher, Modrinth App, CurseForge, Official Launcher, SKLauncher / TLauncher, Badlion Client, PCL2 / HMCL, ATLauncher, GDLauncher, Console and Minimal. Picking a layout now also sets its navigation (sidebar or top tabs) and density, next to its colours; all three stay editable.'] },
      { title: 'Fixed', items: ['Top tabs now work as well as the sidebar in every layout.', 'The Home hero no longer puts its heading on the character when it is narrow.', 'Light glass looked like a blank white wallpaper; it now has a mid-tone backdrop.', 'The Home changelog card shows the notes of the running release.', 'The tab bar of PCL2 / HMCL stays readable over a background picture.'] }] } : null),
    get_cursor_support: () => ok({ supported: q.get('cursor') === '1' }),
    get_cursor_position: () => ok(null),
  };
}
