# One publisher for several Workshop games

## Context

The app only works for Left 4 Dead 2. It becomes Workshop Publisher: the user picks a game, and the app uses that game's colors, addon picture, tags, file rules and Steam connection. The first two games are Left 4 Dead 2 and Garry's Mod.

| | Left 4 Dead 2 | Garry's Mod |
| --- | --- | --- |
| Addon file | VPK | GMA |
| Required in the folder | `addoninfo.txt` | Only file types the game allows |
| Steam upload | `ISteamRemoteStorage` | `ISteamUGC` |
| Tags | Free choice from the game's list | One type plus extra tags |

## Decisions

- Everything specific to a game lives in one game profile (`src-tauri/src/game.rs`). The window receives the parts it needs with the app data.
- Switching games restarts the app, because Steam ties a process to one game. Switching is blocked while a task runs.
- The GMA code follows gmpublisher and the official `gmad` tool, with credit. Both publishers use GPL-3.0.
- The list of files Garry's Mod allows is built in. It matched the official list on 2026-12-19. Compare it again before each release.
- The new name is Workshop Publisher. Every place that shows the old name changes.

## Branches

Each one is a pull request, merged before the next one starts.

1. `feature/game-profiles`: move the Left 4 Dead 2 values into a profile. Nothing looks different.
2. Garry's Mod files: read, create and extract GMA files.
3. Garry's Mod publishing: create and update items through `ISteamUGC`, and follow the `ignore` list of an existing `addon.json`.
4. Garry's Mod addons: installed addons, downloads, search and size map. Old Workshop items arrive as compressed `_legacy.bin` files, which need an LZMA decoder.
5. Game picker and looks: the switch, the colors, the pictures and the texts that say VPK.
6. New name: title, logo, README, translations and installer.

The release after the last branch is `v2.0.0`.

## Garry's Mod colors

| Use | Color |
| --- | --- |
| Background, sidebar, surface, hover | `#121820`, `#19222D`, `#222E3B`, `#2C3C4D` |
| Border | `#35495C` |
| Text, secondary, disabled | `#E5EDF5`, `#9CAFC1`, `#65788B` |
| Accent, hover, text on accent | `#00AEEF`, `#40C4FF`, `#121820` |
| Success, warning, danger, info | `#57B881`, `#E2B454`, `#D95353`, `#73B5E8` |
