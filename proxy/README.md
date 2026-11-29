# CurseForge proxy (Cloudflare Worker)

The launcher no longer contains a CurseForge API key. It calls this Worker, which adds the key and forwards only the
endpoints the launcher uses (GET `/v1/mods/search`, `/v1/mods/{id}`, `/v1/mods/{id}/files`, `/v1/mods/{id}/files/{id}`,
`/v1/categories`; POST `/v1/mods`, `/v1/mods/files`). Everything else returns 403. Successful GETs are cached for 5 minutes.
File downloads are not proxied: they go directly to `edge.forgecdn.net` / `mediafilez.forgecdn.net`.

## Deploy

```bash
cd proxy
npx wrangler login
npx wrangler secret put CF_API_KEY      # paste the (new) CurseForge key when asked
npx wrangler deploy                     # prints https://cf-proxy.<your-subdomain>.workers.dev
```

## Test

```bash
curl -s "https://cf-proxy.<your-subdomain>.workers.dev/v1/mods/search?gameId=432&classId=6&searchFilter=sodium&pageSize=2" | head -c 400
curl -s -o /dev/null -w "%{http_code}\n" "https://cf-proxy.<your-subdomain>.workers.dev/v1/games"   # 403
```

## Point the launcher at it

- Release build (CI), only for another Worker: the repository variable `CURSEFORGE_PROXY_URL` (Settings > Variables).
  It is optional and not a secret.
- Development: `CURSEFORGE_PROXY_URL=https://cf-proxy.<your-subdomain>.workers.dev vortexmc`, or put the same name in `.env`
  or `config.local.json` (`curseforge_proxy_url`).
- The default is built in (`crates/vx-core/src/release_info.rs`, `https://cf-proxy.vortexmc.workers.dev`), so nothing needs to be set for the normal case.
