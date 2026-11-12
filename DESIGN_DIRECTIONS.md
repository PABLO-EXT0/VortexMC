# Two design directions

Both keep the bridge, routes, themes-as-token-sets, accent system, Lite / reduced-motion presets and the VortexMC layout. Both replace today's three-layer token sprawl (184 custom properties, neutrals duplicated in `color_core.js`) with **one `tokens.css`** that every stylesheet reads; themes become small override sets plus per-page accent (`[data-page="x"] { --accent: ... }`).

## A. "Deep water" refined (evolution)
Keep the approved P0 idea (cold dark neutrals, amber as the one warm light), but make it calmer and denser: fewer cards, hairline separators, Settings as a two-pane preferences window.
- Character: quiet, tool-like, amber only for the primary action and the current place.
- Settings: left index, right page of grouped rows (label left, control right, fixed 280 px control column); Appearance becomes a preview + token groups.
- Cost: lowest risk, reuses components, glass stays optional.
```css
:root {
  --bg: #081116;  --surface-1: #0f1920;  --surface-2: #172229;  --border: #2c3941;
  --text-1: #e8eef1; --text-2: #b1bcc4;
  --accent: #f7a830; --on-accent: #081116;
  --radius-md: 10px; --space-3: 12px;
  --fs-md: 14px; --font-ui: "Onest", system-ui;
  --shadow-1: 0 1px 0 rgb(0 0 0 / .4);
  --dur-2: 150ms; --ease-out: cubic-bezier(.2,.8,.2,1);
  --blur-glass: 0px;           /* glass is a theme, not the default */
}
[data-theme="light"] { --bg: #f1f5f8; --surface-1: #fbfdfe; --text-1: #162026; --accent: #aa5f04; }
[data-page="discover"] { --accent: #52db9c; }   /* per-page accent override */
```

## B. "Console glass" (bolder)
A crisper, higher-contrast identity: larger type scale, flat solid surfaces with a single glass layer (the top bar and dialogs only), accent applied as a left edge/underline instead of filled chips, and one large visual per page (Home figure, instance skyline).
- Character: confident and game-like, closer to a modern native app; more visible change for users.
- Settings: single scrolling page with sticky section tabs and live preview strip; presets as a visual card grid.
- Cost: more restyling and more risk to glass/blur performance; needs new components (preview strip, card grid).
```css
:root {
  --bg: #0b0d12;  --surface-1: #12151c;  --surface-2: #1a1e28;  --border: #262b38;
  --text-1: #f4f6fb; --text-2: #aab2c5;
  --accent: oklch(0.78 0.16 60); --on-accent: #0b0d12;
  --radius-md: 14px; --space-3: 16px;
  --fs-md: 15px; --fs-xl: 24px; --font-ui: "Inter", system-ui;
  --shadow-1: 0 8px 24px rgb(0 0 0 / .35);
  --edge-accent: inset 2px 0 0 var(--accent);
  --blur-glass: 16px;          /* only .topbar and dialogs */
}
```

| | A Deep water | B Console glass |
|---|---|---|
| Risk to saved themes | none (same values) | accents/colours remapped, migration needed |
| Performance | best (no blur by default) | blur on 2 layers, pause when hidden |
| Effort | medium | high |
| Recommendation | **A**: smallest diff that still fixes the audit's top items | choose B if you want a visible rebrand |
