// Cloudflare Worker: a thin, allowlisted proxy to the CurseForge API. The launcher never holds the API key; this Worker
// adds `x-api-key` from the secret CF_API_KEY. File downloads are NOT proxied (they go straight to forgecdn.net).
const UPSTREAM = "https://api.curseforge.com";
const CACHE_SECONDS = 300;

// Exactly the endpoints the launcher calls (crates/vx-content/src/content/curseforge.rs). Anything else is 403.
const ALLOWED = [
  ["GET", /^\/v1\/mods\/search$/],
  ["GET", /^\/v1\/mods\/\d+$/],
  ["GET", /^\/v1\/mods\/\d+\/files$/],
  ["GET", /^\/v1\/mods\/\d+\/files\/\d+$/],
  ["GET", /^\/v1\/categories$/],
  ["POST", /^\/v1\/mods$/],
  ["POST", /^\/v1\/mods\/files$/],
];
const MAX_BODY_BYTES = 64 * 1024;
// Query keys the launcher sends (the same file). Other keys are dropped before the upstream call and the cache lookup.
const ALLOWED_QUERY = new Set([
  "gameId", "classId", "index", "pageSize", "sortField", "sortOrder",
  "searchFilter", "gameVersion", "modLoaderType", "categoryId",
]);

function json(status, body) {
  return new Response(JSON.stringify(body), { status, headers: { "content-type": "application/json" } });
}

export default {
  async fetch(request, env, ctx) {
    const url = new URL(request.url);
    const method = request.method;
    if (!ALLOWED.some(([m, re]) => m === method && re.test(url.pathname))) {
      return json(403, { error: "forbidden" });
    }
    if (!env.CF_API_KEY) return json(500, { error: "proxy is not configured" });

    // Keep the raw (still encoded) pairs whose key is allowed, so nothing else about the query changes.
    const search = url.search.slice(1).split("&").filter((pair) => ALLOWED_QUERY.has(pair.split("=")[0]));
    const upstreamUrl = UPSTREAM + url.pathname + (search.length ? `?${search.join("&")}` : "");
    const cache = caches.default;
    // GET responses are cached for 5 minutes. The cache key is the plain URL: the API key never enters it.
    const cacheKey = new Request(upstreamUrl, { method: "GET" });
    // Cached GET answers are served before the rate limit, so they do not count against the per-IP budget.
    if (method === "GET") {
      const hit = await cache.match(cacheKey);
      if (hit) return hit;
    }

    // Per-IP rate limit (binding RATE_LIMITER in wrangler.toml). It counts only calls that go upstream.
    const ip = request.headers.get("CF-Connecting-IP") || "unknown";
    const { success } = await env.RATE_LIMITER.limit({ key: ip });
    if (!success) {
      const resp = json(429, { error: "rate limited" });
      resp.headers.set("retry-after", "60");
      return resp;
    }

    let body;
    if (method === "POST") {
      // Refuse on the declared length before reading anything, then count bytes (not UTF-16 units) after reading.
      if (Number(request.headers.get("content-length") || 0) > MAX_BODY_BYTES) {
        return json(413, { error: "body too large" });
      }
      body = await request.text();
      if (new TextEncoder().encode(body).length > MAX_BODY_BYTES) return json(413, { error: "body too large" });
    }

    let upstream;
    try {
      upstream = await fetch(upstreamUrl, {
        method,
        headers: {
          "x-api-key": env.CF_API_KEY,
          accept: "application/json",
          ...(method === "POST" ? { "content-type": "application/json" } : {}),
        },
        body,
      });
    } catch (e) {
      return json(502, { error: "upstream unreachable" });
    }

    // Pass status and body through unchanged; never forward upstream headers other than the content type.
    const resp = new Response(upstream.body, {
      status: upstream.status,
      headers: {
        "content-type": upstream.headers.get("content-type") || "application/json",
        ...(method === "GET" && upstream.ok ? { "cache-control": `public, max-age=${CACHE_SECONDS}` } : {}),
      },
    });
    if (method === "GET" && upstream.ok) ctx.waitUntil(cache.put(cacheKey, resp.clone()));
    return resp;
  },
};
