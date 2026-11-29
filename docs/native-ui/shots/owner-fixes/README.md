# Owner fixes check (2026-11-29)

`01` to `07` are the live preview (mock data). `10` to `15` are the real `fastrel` build on a headless Hyprland output,
synthetic data (fake accounts, memory token store, Discord presence off), with no pointer or keyboard input.

| Measured at 1280x800, Home | Result |
|---|---|
| Walking figure, 3 to 95 s | 8 of 8 sampled frames differ every time; about 22 % of a core |
| Window on a hidden workspace | about 0.4 % of a core |
| Shown again, up to 70 s | walking, same cost |
| Reduced motion, Lite | still (1 of 8), 0.1 to 0.5 % of a core |

Not checked in a real window (they need clicks): the four account dialogs, the Add mods menu, the file picker, the
Content tab of an instance, other layouts, light theme.

One launch during this check used a relative `--home` and started an empty profile in `~/data/home`. It held no accounts
or instances; the folder and two log files beside it were moved to the session's scratch folder. The real data folder was
not opened by the app.
