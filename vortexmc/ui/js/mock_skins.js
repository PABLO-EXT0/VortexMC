// Mock of the skin library: a few catalog skins and capes (their pictures are the test pattern) and the saved skins.
export function mockSkins({ ok, skin, local }) {
  const saved = [];
  return {
    skin_catalog: (source, offset = 0, search = '') => {
      const names = ['Steve Default', 'Alex Slim', 'Red Hoodie', 'Blue Cat', 'Ghost', 'Zuri'].filter((n) => !search || n.toLowerCase().includes(String(search).toLowerCase()));
      return ok({ skins: names.map((name, i) => ({ id: `${source}${offset + i}`, name, tags: '', slim: i % 2 === 1, uses: source === 'laby' ? 5_000_000 - i * 700_000 : 0, url: `https://mock.invalid/${source}/${offset + i}.png` })), has_more: offset < 6, next_offset: offset + 20 });
    },
    skin_capes: () => ok(['MINECON 2011', 'MINECON 2012', 'Mojang', 'Cherry Blossom'].map((name, i) => ({ id: `c${i}`, name, url: `https://mock.invalid/cape/${i}` }))),
    skin_texture: async () => ok(await skin()),
    set_offline_cape: (id, capeId) => local().setCape(id, capeId ?? null),
    list_saved_skins: () => ok(structuredClone(saved)),
    save_skin: (name, data, variant = 'classic') => { const row = { id: `s${saved.length}`.padEnd(12, '0'), name, variant, saved: 1.7e9 }; saved.push({ ...row, data }); return ok(row); },
    delete_saved_skin: (id) => { saved.splice(saved.findIndex((s) => s.id === id), 1); return ok(true); },
  };
}
