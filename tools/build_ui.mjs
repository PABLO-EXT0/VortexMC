// Bundle the UI: one stylesheet and an entry module plus lazy chunks (one per page and heavy feature) in vortexmc/ui/dist.
// A port of tools/build_ui.py with the same output, byte for byte (the Python tool stays until cutover).
//
//     node tools/build_ui.mjs            build (esbuild is fetched by npx at a pinned version)
//     node tools/build_ui.mjs --stamp    print the hash of the sources the committed bundle must match
//     cargo xtask build-ui [--stamp]     the same, from the workspace
//
// index.dev.html is the page you edit; index.html is generated from it (dev page + bundle links). dist/ is committed so
// the app and the tests run without node. dist/STAMP holds the sources' hash.
import { createHash } from 'node:crypto';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, relative, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

export const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
export const UI = join(ROOT, 'vortexmc', 'ui');
export const DIST = join(UI, 'dist');
const ESBUILD = 'esbuild@0.28.2';

const posix = (p) => p.split(sep).join('/');

function walk(dir) {
  const out = [];
  for (const e of readdirSync(dir, { withFileTypes: true })) {
    const p = join(dir, e.name);
    if (e.isDirectory()) out.push(...walk(p));
    else if (e.isFile()) out.push(p);
  }
  return out;
}

/** Python's sorted(Path): compared part by part. */
function byParts(a, b) {
  const x = posix(a).split('/'), y = posix(b).split('/');
  for (let i = 0; i < Math.min(x.length, y.length); i++) {
    if (x[i] !== y[i]) return x[i] < y[i] ? -1 : 1;
  }
  return x.length - y.length;
}

export function sources() {
  const keep = walk(join(UI, 'js')).filter((p) => p.endsWith('.js') || p.endsWith('.json'));
  keep.push(...walk(join(UI, 'css')).filter((p) => p.endsWith('.css')));
  keep.push(join(UI, 'index.dev.html'));
  return keep.sort(byParts);
}

export function stamp() {
  const h = createHash('sha256');
  for (const p of sources()) {
    h.update(Buffer.from(posix(relative(UI, p)), 'utf8'));
    h.update(readFileSync(p));
  }
  return h.digest('hex');
}

/** The stylesheets in the order the unbundled page lists them. */
export function cssOrder() {
  const html = readFileSync(join(UI, 'index.dev.html'), 'utf8');
  return [...html.matchAll(/href="(css\/[^"]+)"/g)].map((m) => m[1]);
}

function esbuild(...args) {
  const res = spawnSync('npx', ['--yes', ESBUILD, ...args], { cwd: ROOT, encoding: 'utf8' });
  if (res.status !== 0) {
    process.stderr.write(res.stderr || res.stdout || 'esbuild failed\n');
    process.exit(1);
  }
}

export function build() {
  rmSync(DIST, { recursive: true, force: true });
  const tmp = mkdtempSync(join(tmpdir(), 'vx-ui-'));
  try {
    const entry = join(tmp, 'all.css');
    writeFileSync(entry, cssOrder().map((href) => `@import "${posix(join(UI, href))}";\n`).join(''), 'utf8');
    // Font, grain and mask urls stay as written: dist/ and css/ are siblings, so ../assets/ still resolves.
    esbuild(entry, '--bundle', '--minify', `--outfile=${join(DIST, 'app.css')}`, '--external:*.woff2', '--external:*.png',
      '--external:*.svg', '--external:*.webp', '--legal-comments=none');
  } finally {
    rmSync(tmp, { recursive: true, force: true });
  }
  esbuild(join(UI, 'js', 'app.js'), '--bundle', '--minify', '--splitting', '--format=esm', '--target=es2022', `--outdir=${DIST}`,
    '--entry-names=app', '--chunk-names=chunks/[name]-[hash]', '--out-extension:.js=.mjs', '--external:node:*', '--legal-comments=none');
  let page = readFileSync(join(UI, 'index.dev.html'), 'utf8');
  page = page.replace(/  <link rel="stylesheet" href="css\/[^"]+">\n/g, '');
  page = page.replace('</head>', '  <link rel="stylesheet" href="dist/app.css">\n</head>').replace('src="js/app.js"', 'src="dist/app.mjs"');
  writeFileSync(join(UI, 'index.html'), page, 'utf8');
  writeFileSync(join(DIST, 'STAMP'), stamp() + '\n', 'utf8');
  const files = walk(DIST);
  const size = files.reduce((n, p) => n + statSync(p).size, 0);
  console.log(`dist: ${files.filter((p) => p.endsWith('.mjs')).length} modules, ${Math.floor(size / 1024)} KB`);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  if (process.argv.includes('--stamp')) console.log(stamp());
  else build();
}
