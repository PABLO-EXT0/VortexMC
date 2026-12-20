# home-panels report (FIXER3)

Fixed
- Home instance dropdown (bug 1): the box position and size already match mockup 04 (x 113, y 463, 481x298 canvas px; rows 47px; check and gold selected row). The audit's "x~94 vs content edge x~72" compares against the content edge, but the mockup itself sits at x 113, so the position is left as is. The mockup also covers the "Recently played" heading, so the overlap is by design. Real mismatch fixed: row and "Create Workshop" text was 19px, about 10% wider than the mockup (measured "Cherry Grove" 117px vs 107px). Now 17.5px. home/instance_picker.slint.
- Downloads popover (bug 2): the title already matches the mockup (glyph rows 128-145 vs 129-145, columns 1022-1154 vs 1022-1155 at 1920 scale). The "clipped" look comes from the translucent panel fill (92%, the same as the mockup's fill) showing the About card edge behind it, so no change. "Resume all" was brown because a disabled PanelLink dimmed the accent to 44% opacity. Disabled links now keep full opacity and use PanelStyle.muted. parts.slint (PanelLink).
- Notifications (bug 3) and Downloads dividers: mockup dividers are inset 30px on both sides; the code ran them edge to edge. Header and row dividers now use x 30px, width minus 60px. notifications.slint, downloads.slint.

Skipped / Deferred
- Accent colour: mockup gold is about #FFD277 (Pause all, Mark all read, selected row); Tokens.accent is #FFBC79. Shared token, so not edited. Deferred change for ui/tokens.slint: `in-out property<color> accent: #FFD277FF;`, if the accent should match the mockup. This also explains the peach Launch button in the gallery note.
- Downloads row icons: the mockup shows per-item icons, and the code uses the generic download glyph. Needs assets, not a layout fix; left alone.

Checks
- slint-compiler ui/app.slint: exit 0. No errors in pages/home or pages/panels files (only other files' info and warnings).
- Animate lines intact (parts.slint `animate color` kept).
- Not committed, no cargo run.
