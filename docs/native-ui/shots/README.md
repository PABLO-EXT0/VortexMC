# Screenshots (R0)

`cargo xtask uishot <home|instances|horizon|discover|accounts|settings|all> [--layout vortex|prismlayout|xmcllayout|critlayout|leatherlayout] [--size WxH] [--native-only|--web-only] [--bin PATH]`

- `native/`: the real `vortexmc --native` window (Slint software renderer, its own `take_snapshot`) on a **headless weston**
  (`weston --backend=headless --socket=vxw --width=2000 --height=2400 &`, or set `UISHOT_DISPLAY`); the desktop is never touched.
- `web/`: the webview UI (`vortexmc/ui`, `?mock=1`) in headless Chromium (python playwright). Mock data, so counts differ.
- `side/`: web (left) next to native (right). `native/ web/ side/` are git-ignored; `ref/` keeps reference pairs.
- Needs `magick` and `python3` with playwright (chromium installed).
- Dev hooks of the binary: `VORTEXMC_UI_TOUR`, `VORTEXMC_UI_CLICKS="x,y;x,y"` (Slint-level click path, 150 ms between events),
  `VORTEXMC_UI_SNAPSHOT`.
- `cargo test -p vx-ui --features gui --test live` draws every page switch as dirty regions on a reused buffer (as the real window
  does) and asserts it equals a full draw: no stale pixels.
