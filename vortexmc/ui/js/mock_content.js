// Mock Modrinth/CurseForge data for UI work (?mock=1). Names are invented.
const KINDS = ['mod', 'shader', 'resourcepack', 'datapack', 'modpack'];
const NAMES = {
  mod: ['Lumen Tweaks', 'Gearbox', 'Quiet Caves', 'Tidy Inventory', 'Skyline Maps', 'Hearth & Home', 'Pathfinder Lib', 'Ember Forge'],
  shader: ['Soft Dawn', 'Crisp Light', 'Dusk Glow'], resourcepack: ['Pastel Blocks', 'Pixel Meadow', 'Clean UI'],
  datapack: ['More Recipes', 'Tidy Loot'], modpack: ['Quiet Adventure', 'Tech Garden'],
};
const WORLDS = ['New World', 'Creative Test'];
const installed = {};  // instance id -> entries

const hits = [];
for (const kind of KINDS) {
  NAMES[kind].forEach((title, n) => {
    const source = n % 3 === 2 ? 'curseforge' : 'modrinth';
    hits.push({ source, id: `${kind}-${n}`, slug: title.toLowerCase().replace(/\W+/g, '-'), kind, title,
      summary: `${title} is a made-up ${kind} used to preview the Discover page. It has a deliberately long description so the two-line clamp can be checked on narrow windows.`,
      author: ['mira', 'oakley', 'pine'][n % 3], icon: '', downloads: 1_200_000 - n * 143_000, categories: ['utility'], loaders: kind === 'mod' ? (n % 2 ? ['fabric'] : ['fabric', 'quilt']) : [],
      mc_versions: n % 4 === 3 ? ['1.20.1'] : ['26.3', '1.21.11', '1.21.1'], updated: '2026-10-20T10:00:00Z', page: 'https://modrinth.com/mod/example',
      manual: source === 'curseforge' && n === 5 });
  });
}

const fits = (h, mc, loader) => (!mc || h.mc_versions.includes(mc)) && (!loader || !h.loaders.length || h.loaders.includes(loader) || (loader === 'quilt' && h.loaders.includes('fabric')));

export function mockSearch(p) {
  const strict = p.show_incompatible !== true;
  const q = (p.query || '').toLowerCase();
  let rows = hits.filter((h) => h.kind === p.kind && p.sources.includes(h.source) && (!q || h.title.toLowerCase().includes(q)))
    .map((h) => ({ ...h, compatible: strict && (p.mc_version || p.loader) ? true : (p.mc_version || p.loader) ? fits(h, p.mc_version, p.loader) : null }));
  if (strict) rows = rows.filter((h) => fits(h, p.mc_version, p.kind === 'mod' || p.kind === 'modpack' ? p.loader : ''));
  if (p.sort === 'downloads') rows.sort((a, b) => b.downloads - a.downloads);
  const start = p.page * 4;  // tiny pages so "Load more" can be tried
  return { hits: rows.slice(start, start + 4), page: p.page, total: rows.length, has_more: start + 4 < rows.length,
    errors: p.sources.includes('curseforge') && location.search.includes('cferror') ? [{ source: 'curseforge', code: 'network', message: 'Could not reach CurseForge: the connection timed out' }] : [], stale: false };
}

export const mockCategories = () => [{ slug: 'utility', name: 'Utility', sources: ['modrinth', 'curseforge'] }, { slug: 'adventure', name: 'Adventure', sources: ['modrinth'] }];

export function mockVersions(source, id, mc, loader) {
  return [['1.4.0', 'release'], ['1.4.0-beta.1', 'beta'], ['1.3.2', 'release']].map(([number, channel], n) => ({
    source, project_id: id, id: `${id}-v${n}`, name: `Version ${number}`, number, channel, date: `2026-0${9 - n}-12T10:00:00Z`, mc_versions: n === 2 ? ['1.20.1'] : ['26.3', '1.21.1'],
    loaders: ['fabric', 'quilt'], downloadable: !(source === 'curseforge' && n === 1), compatible: n !== 2 || !mc || mc === '1.20.1', file: { name: `${id}.jar`, url: 'https://cdn.modrinth.com/x.jar', size: 120_000, sha1: n === 3 ? null : 'a'.repeat(40) }, deps: [] }));
}

export function mockPlan(i, source, id, kind, versionId, world) {
  const hit = hits.find((h) => h.id === id) ?? { title: id };
  if (i.type === 'horizon') throw new Error('Horizon instances do not use Modrinth or CurseForge content');
  if (kind === 'mod' && !i.loader) throw new Error('Add a mod loader to this instance first');
  const item = (role, pid, title, extra = {}) => ({ role, source, project_id: pid, title, version_id: `${pid}-v0`, version: '1.4.0', channel: 'release', name: title,
    file: { name: `${pid}.jar`, url: 'https://cdn.modrinth.com/x.jar', size: 120_000, sha1: null }, path: `mods/${pid}.jar`, action: 'install', replaces: null, ...extra });
  const items = [item('main', id, hit.title)];
  if (kind === 'mod' && hit.title !== 'Pathfinder Lib') items.push(item('dependency', 'pathfinder-lib', 'Pathfinder Lib'));
  const problems = [];
  if (hit.title === 'Skyline Maps') problems.push({ level: 'warning', code: 'incompatible_version', message: `${hit.title} is not listed for Minecraft ${i.mc_version}. It may not load.`, project_id: id });
  if (hit.title === 'Gearbox') problems.push({ level: 'blocking', code: 'no_version', message: `This project has no build for Minecraft ${i.mc_version}.`, project_id: id });
  return { instance_id: i.id, kind, source, items, problems, ok: !problems.some((p) => p.level === 'blocking'), bytes: 240_000, world, versionId };
}

export const mockInstalled = (id) => installed[id] ?? [];
export const mockWorlds = () => [...WORLDS];
export function mockRecord(i, plan) {
  const list = (installed[i.id] ??= []);
  for (const it of plan.items) if (it.action !== 'skip') list.push({ path: it.path, present: true, source: it.source, project_id: it.project_id, version_id: it.version_id, title: it.title, kind: plan.kind });
}
