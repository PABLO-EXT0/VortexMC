# Horizon page: requests for files I do not own

- Wallpaper: mockup 25 shows the cottage/lake sunset; the Horizon tour render shows a windmill scene. Check the default wallpaper choice in the tour/settings path (shell or settings owners).
- Header account chip: mockup shows "Pablo" with an avatar; the render shows "Sign in" with a generic icon. Shell/accounts chrome (tokens/chrome owners).
- Glass card translucency: the mockup cards are darker and more opaque than GlassCard (#141A24D9) over the same wallpaper. Recheck once the wallpaper matches; if still off, change the GlassCard alpha in pages/horizon/glass_card.slint (mine) and note it in the findings.
- Header logo: the render keeps the vortex icon (owner asked to keep it). No action.

## Status (w2, shared-file pass)
- Wallpaper: the tour uses lakeside for 25 (mockup scene). Handled.
- Header chip: "Pablo" with a head. Handled in the tour.
- Glass card alpha: not changed this pass. The wallpaper now matches; recheck is left for the Horizon owner.
- Logo: vortex kept, no action.
