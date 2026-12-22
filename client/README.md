# Vortex Client (Fabric mod)

The client half of Vortex: a Fabric mod for Minecraft Java 26.4.1 (unobfuscated, Java 25). It adds the Vortex
title screen, a movable HUD, and the single-player speed test.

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

- `config`: the JSON settings file (`config/vortexclient.json`), with defaults for anything missing or corrupt.
- `feature`: `FeatureGroup`, where a feature may run. Single-player-only tools use `FeatureGroup.OWN_WORLD_ONLY`.
- `hud`: the HUD parts (FPS, coordinates, keystrokes), their placement and the drag editor.
- `speedtest`: the speed test. `SpeedTestSequence` holds the decision logic as a pure state machine, and
  `SpeedTestSession` performs its actions in the game.
- `mixin`: the few mixins; the rest goes through Fabric's API.
- `title`: the Vortex title screen, swapped in for vanilla's.
- `ui`: drawing helpers (`VxDraw`), buttons (`VxButton`) and colours and today's wallpaper (`VxTheme`).

Single-player-only tools must use `FeatureGroup.OWN_WORLD_ONLY`, so they never run on a remote server.

## Tests

Pure logic (measurement, candidate planning, the speed test sequence, formatting, theme) is covered by unit tests in
`src/test`. Anything that touches the game is checked by running the client.
