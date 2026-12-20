# VortexMC mockup brief (shared by all mockup workers)

VortexMC is a desktop Minecraft launcher (Rust + Slint). The owner says the UI is "starting to look good" but still feels lazy / vibe-coded / missing "something", and wants THREE distinct mockup directions for one main page so he can pick one. Your job: one page, three mockups, as one self-contained HTML file.

## Reference: what the app looks like today
Look at the current screenshots with the Read tool (they are images): /mnt/project-files/screenshots/round4/<name>.png (home.png, discover.png, instances.png, accounts.png, horizon.png, skin.png, servers-detail.png, instance-horizon-7f3a21-*.png). Also /mnt/project-files/screenshots/1180/ has older ones with the same names.
Today's look: 1920x1080 window; full-bleed Minecraft-render wallpaper behind everything; a dark frosted-glass header bar (vortex swirl logo + "VortexMC", tabs Home / Discover / Instances / Accounts / Horizon / Skin / My servers, then icon buttons settings / refresh / downloads / bell, then the account chip with skin head + name + chevron, then window buttons). Pages are dark translucent glass panels (rgba(20,18,22,.55-.75) with backdrop blur), 14-18px radii, Inter-like font, warm amber accent #FFBC79 (themeable; other themes exist), off-white ink.

## What to make
Write ONE file: /mnt/project-files/mockups/<page>.html (complete HTML document, <!DOCTYPE html>, <title>, inline CSS/JS only; Google Fonts allowed; NO remote images). Images: only these local files via relative path "assets/<file>": aurora.jpg, cherry-dusk.jpg, cherry-grove.jpg, lakeside.jpg, tropical-cove.jpg, windmill-dusk.jpg (Minecraft renders, 1280px), vortex-swirl.png (logo, white on transparent: tint it with CSS mask or filter), skin-*.png (64x64 Minecraft skin textures: birch, copper, endman, frost, nightfall, raven, scout; the head face is the 8x8 square at x8,y8 — show it with a div using background-image, background-size 800%/ 800% scaled, background-position for that square and image-rendering: pixelated). Use inline SVG for icons (simple line icons, 1.75px stroke). No emoji.

Layout of the file: a short header line "<Page> — three directions", then three sections A, B, C stacked. Each section has:
- a title (e.g. "A · Cinematic shelf") and 3-5 short bullets: what changes vs today and why it looks less generic; plus 1-2 bullets naming the motion/animation it adds (hover, entrance, transitions) — and actually implement those motions in CSS so hovering the mockup shows them (respect prefers-reduced-motion).
- the mockup itself: a 16:9 frame (width 100%, max 1280px, aspect-ratio 16/9, container-type: inline-size; size everything inside in cqw units so it scales) that shows the WHOLE window: wallpaper, header bar (identical across the three so only the page body differs — copy today's header layout; mark the current tab active), and the page body.
The three directions must be genuinely different (layout and personality), not colour swaps. All three stay buildable in Slint (no 3D WebGL, no video): glass panels, gradients, images, shadows, simple transforms are fine. Keep the amber accent and dark glass base so it is clearly the same app, but push quality: clear hierarchy, one hero focal point, generous spacing on an 8px grid, consistent radii, real-looking sample data (instance names like "Horizon 26.3", "Fabric 26.3", "Cherry SMP", "Skyblock Plus"; mod counts, playtime, versions), subtle 1px light outlines on controls, refined typography (one display weight for titles, tabular numbers), depth via layered shadows. Avoid: generic bordered card grids with nothing else, purple gradients, neon, emoji, giant empty areas, lorem ipsum.

The page is shown inside an iframe on a dark page; use a dark body background #0e0c10, page text off-white, body text 15px+.

Shared folder rules: /mnt/project-files is a network mount. Write only your one file, use the exact path, never search the whole folder.

Report in under 80 words: file path, the three direction names in one line each.
