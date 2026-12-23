# Vortex Client (Fabric mod)

The client half of Vortex: a Fabric mod for Minecraft Java 26.4.1 (unobfuscated, Java 25). It adds the Vortex
title screen, a movable HUD, the single-player speed test and single-player cheats.

## Build

```
JAVA_HOME=/usr/lib/jvm/java-25-openjdk-amd64 ./gradlew build
```

The jar lands in `build/libs/`. Unit tests run as part of `build`.

## Run

```
./gradlew runClient
```

The dev client starts in `run/`. Set `-Dvortexclient.wallpaper=tropical-cove` (or `lakeside`, `aurora`,
`windmill-dusk`) to pick a title wallpaper instead of today's.

## Packages

- `cheats`: the single-player cheats. `Cheat` lists them, `CheatSwitches` holds the on/off state (pure, unit-tested),
  `Cheats` is the game facade, `CheatsScreen` is the menu, `CheatKeys` the keys and the pause menu button, and
  `ActiveCheatsHudElement` the HUD list of cheats that are on.
- `config`: the JSON settings file (`config/vortexclient.json`), with defaults for anything missing or corrupt.
- `feature`: `FeatureGroup`, where a feature may run. Single-player-only tools use `FeatureGroup.OWN_WORLD_ONLY`.
- `hud`: the HUD parts (FPS, coordinates, keystrokes, active cheats), their placement and the drag editor.
- `speedtest`: the speed test. `SpeedTestSequence` holds the decision logic as a pure state machine, and
  `SpeedTestSession` performs its actions in the game.
- `mixin`: the few mixins; the rest goes through Fabric's API.
- `title`: the Vortex title screen, swapped in for vanilla's.
- `ui`: drawing helpers (`VxDraw`), buttons (`VxButton`) and colours and today's wallpaper (`VxTheme`).

Single-player-only tools must use `FeatureGroup.OWN_WORLD_ONLY`, so they never run on a remote server.

## Cheats

Cheats run only in the player's own single-player world: a world run by this game's own server, with a level loaded,
and not open to LAN. On a remote server, in Realms, as a LAN guest or host, and on the title screen they are off, with
no setting to change that. Every cheat starts off in every world. Their state lives in memory only: nothing is saved
to disk, and everything turns off when you leave the world.

Keys (rebindable under "Vortex Client" in the controls):

- Cheats menu: B. Opens the menu, and closes it again.
- Each cheat has its own key, unbound by default. Press it to switch that cheat on or off.

Outside your own single-player world the keys only show a message and do nothing else. The pause menu has a Cheats
button, and the HUD can show a list of the cheats that are on (top right by default).

## Tests

Pure logic (measurement, candidate planning, the speed test sequence, formatting, theme) is covered by unit tests in
`src/test`. Anything that touches the game is checked by running the client.
