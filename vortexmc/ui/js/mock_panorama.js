// Mock panorama library, custom skin files, stats and the cursor bridge for UI work (?mock=1). Same checks as the backend.
// Mock only: &cursor=1 pretends this desktop can report the cursor outside the window.
const q = new URLSearchParams(location.search);
const MAX = 24;
const pngSize = (b64) => { try { const s = atob(String(b64).slice(0, 44)); return s.startsWith('\x89PNG') && s.slice(12, 16) === 'IHDR' ? [16, 20].map((o) => [...s.slice(o, o + 4)].reduce((n, c) => n * 256 + c.charCodeAt(0), 0)) : null; } catch { return null; } };
const asData = (b64) => `data:image/${String(b64).startsWith('/9j/') ? 'jpeg' : 'png'};base64,${b64}`;

export function mockPanorama({ ok, fail, config, instances }) {
  let seq = 0;
  const view = () => ok(structuredClone(config()));
  const ui = () => config().ui;
  return {
    add_panorama: (name, kind, files, thumb) => {
      if (ui().panoramas.length >= MAX) return fail('validation', `The library holds ${MAX} panoramas. Remove one first.`);
      if (!Array.isArray(files) || files.length !== (kind === 'cube' ? 6 : 1)) return fail('validation', 'A six-face panorama needs six pictures; the others need one');
      const record = { id: `p${++seq}`, name: String(name).trim(), kind, files: files.map(asData), thumb: asData(thumb) };
      Object.assign(ui(), { panoramas: [...ui().panoramas, record], pano_id: record.id, backdrop: 'panorama' });
      return view();
    },
    remove_panorama: (id) => {
      ui().panoramas = ui().panoramas.filter((r) => r.id !== id);
      if (ui().pano_id === id) { ui().pano_id = ''; if (ui().backdrop === 'panorama') ui().backdrop = 'auto'; }
      return view();
    },
    list_game_panoramas: () => ok(['1.21.11', '26.3']),
    read_game_panorama: () => ok(null),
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
    get_cursor_support: () => ok({ supported: q.get('cursor') === '1' }),
    get_cursor_position: () => ok(null),
  };
}
