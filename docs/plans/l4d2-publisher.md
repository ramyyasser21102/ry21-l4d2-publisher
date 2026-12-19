# L4D2 Workshop publisher: a fork of gmpublisher

## Context

Valve's `l4d2_workshop_manager.exe` is an old Qt 4 app with no bulk tools and no scripting. The goal is a copy of [gmpublisher](https://github.com/WilliamVenner/gmpublisher) for Left 4 Dead 2: publish and update, browse and extract VPKs, download from the Workshop, analyze addon sizes, and publish from the command line.

Decisions made: **fork gmpublisher** (Rust, Tauri 2, Svelte 4), in a **new repo**, with the toolchain installed through winget.

## What I checked

| Finding | Effect on the plan |
| --- | --- |
| Valve's manager and Crowbar upload to L4D2 with the old `ISteamRemoteStorage` API. 30 of 30 recent items are stored that way. gmpublisher uses `ISteamUGC`, which uploads folders. | Rewrite the upload code |
| `steamworks` 0.11, already used, has a `raw-bindings` feature. The current bindings include every call we need. | No new Steam library |
| 96 installed addons: all VPK version 1, single file, lower-case paths. 15 have no `addoninfo.txt`. | Simple format, tolerant reader |
| Items are created from app 563 (Authoring Tools) or 550 (the game). The item always belongs to 550. | Step 1 decides which one to sign in as |
| `drop-fists/build.py` merges two folders into one `.vpk`. | Publishing must accept a ready `.vpk`, not only a folder |
| [ldpublisher](https://github.com/Terapizma/ldpublisher) exists, but it has a custom EULA, uploads through `ISteamUGC` and is in Turkish inside. | Not a base to build on |

## Setup

1. Install `Rustlang.Rustup` and `Microsoft.VisualStudio.BuildTools` (C++ workload) with winget.
2. Clone gmpublisher to `~/Projects/ry21-l4d2-publisher`, keep the original as the `upstream` remote, and work on `feature/l4d2-support`.
3. Build and start it **unchanged**, so later failures are known to be ours.
4. Move this plan to the new repo as `docs/plans/l4d2-publisher.md`.

Nothing is pushed and no GitHub repo is created until you ask.

## Step 1: prove the upload first

This is the one part that can sink the project, so it comes before any other work.

- Write the new upload code in `src-tauri/src/steam/publishing.rs` and call it from a small temporary command.
- Publish a tiny test addon to **your Steam account as Private**, update it, download it, then delete it. I will tell you right before it runs.
- It must answer:
  1. Does signing in as 563 work, and can it update items made under 550? If not, use 550.
  2. Do upload results arrive reliably next to the `steamworks` callback loop, which may consume them first?
  3. Does the existing `ISteamUGC` download code fetch old-style items? If not, download from the item's file URL with `ureq`, already a dependency.

**If uploading fails, I stop and come back to you.**

## Step 2: VPK instead of GMA

Rename `src-tauri/src/gma/` to `vpk/` and keep its interface, so the browser, preview, search and analyzer mostly need renames.

- **Read**: versions 1 and 2, including preloaded bytes. Multi-part `_dir.vpk` files get a clear error. Keep `is_unsafe_entry_path`, which blocks files escaping the extract folder.
- **Write**: version 1, same layout as `pack_vpk.py`. Stream file contents instead of loading everything into memory, since campaigns are large. Refuse packages over the format's 4 GB limit.
- **Metadata**: a small `addoninfo.txt` parser replaces `addon.json`. It handles any key case, unquoted values and comments.
- **Remove**: the GMod file whitelist and LZMA unpacking with its `xz2` dependency. Keep the ignore patterns.

## Step 3: game folders, downloads and analyzer

- `globals.rs`, `appdata.rs`: app 550, and a valid game folder is one containing `left4dead2/addons`.
- `game_addons.rs`: scan `left4dead2/addons/*.vpk` and `addons/workshop/<id>.vpk`.
- `steam/downloads.rs`: accept `.vpk` and Steam's `_legacy.bin`.
- `steam/workshop.rs`: remove the required `addon` tag, which would hide every L4D2 item.
- `addon_size_analyzer.rs`: group by the `AddonContent_*` flags in `addoninfo.txt`.

## Step 4: publishing

**Backend**, for both new items and updates:

1. Check the folder or `.vpk`. Stop if `addoninfo.txt` is not at its root.
2. Check the Steam Cloud quota before writing anything.
3. Upload the `.vpk` and preview to the cloud in chunks, under our own folder name so files from Valve's manager are never overwritten.
4. Publish or commit the update, then delete our temporary cloud files, also after a failure.

An update sends **only the fields you changed**. Steam can return a shortened description, and sending that back would cut your real one.

**Form** (`PreparePublish.svelte`): add description, visibility (Private by default) and a `.vpk` picker. Replace the three GMod tag lists with Valve's 50 tags in their groups (survivors, infected, content, modes, weapons, items). Title becomes editable on updates.

## Step 5: command line

Extend `cli.rs`, keeping `--extract`:

```
l4d2-publisher publish --path <folder|vpk> --title ... --description-file ... --tags "Scripts,Weapons" --preview icon.jpg
l4d2-publisher update --id <id> --path <folder|vpk> --changes "..."
```

New items are Private unless `--visibility` says otherwise. Success prints the item ID. Failure prints the reason and returns a non-zero exit code.

## Step 6: make it its own app

- New name, app identifier, settings folder, logo and **installer upgrade code**. With the old code, our installer would replace a real gmpublisher install.
- Point or remove everything that contacts the original project: update check, error reports, GitHub star, GLua extension link.
- Do not register as the default app for `.vpk`. Other tools already use it.
- Keep `LICENSE` (GPL-3.0), credit William Venner, and state in the README that this is a modified version.
- English text is rewritten. The other 11 languages get the "GMA" and "Garry's Mod" wording replaced, and new text falls back to English.

## Testing

Test first, with `cargo test`:

- VPK: pack then read back, files at the root, no extension, empty files, version 2, preloaded bytes, corrupt and multi-part files, unsafe paths.
- `addoninfo.txt`: the two real styles found in your addons, missing file, broken file.
- Update requests contain only changed fields. Command line arguments are checked, including bad ones.

Then end to end:

1. Valve's `bin/vpk.exe` lists and extracts a package we built, and our reader opens all 96 installed addons.
2. Run the app: browse, search, preview, extract, size analyzer, and a small collection download.
3. Publish `ry21-vocalizer` as Private from the app and update it from the command line. Subscribe, load it in the game, then delete it.
4. `npm run tauri build` produces an installer that installs and starts.

## Limits and risks

- Windows only for now. The Linux and macOS code stays but is not tested.
- The form has no automated tests, because gmpublisher has no UI test setup. I check it by running the app.
- In `cmd` and PowerShell, a windowed program does not make the shell wait. Calling it from Python, as in your `build.py` flow, does wait.
- gmpublisher ships without a Content-Security-Policy while showing Workshop data. I will report what adding one takes, but it is not part of this plan.
