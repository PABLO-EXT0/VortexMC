// Regenerates data/layout_registry.json from the webview UI's registry (js/layouts/registry.js): `node data/gen_layout_registry.mjs <repo root> [out]`.
// The Rust test `registry_matches_the_js_source` runs it (when node is installed) and compares, so the two cannot drift
// while vortexmc/ui exists.
import fs from 'fs';
import path from 'path';
import { pathToFileURL } from 'url';
const repo = process.argv[2];
const { REGISTRY, validate, PIECES } = await import(pathToFileURL(path.join(repo, 'vortexmc/ui/js/layouts/registry.js')).href);
const entries = REGISTRY.map(({ shell, ...e }) => ({ ...e, hasShell: typeof shell === 'function' }));
const text = JSON.stringify({ pieces: PIECES, problems: validate(), entries });
if (process.argv[3]) fs.writeFileSync(process.argv[3], text); else process.stdout.write(text);
