# Fix the findings of the v1.0.0 audit

## Context

The audit of `main` at `560d1ed` (the v1.0.0 code) found two ways to lose data and some smaller problems. Finding 1 was reproduced in the real app: two rows finished, one folder on disk. This plan fixes findings 1 to 8 and 10, and updates the Rust packages with known security notices. The tag `v1.0.0` cannot move, so the fixes ship later as `v1.0.1`.

Not in this plan: finding 9 (refresh the installed list while the app runs) is a new feature, and finding 11 (remove the WebSocket) needs a speed measurement first.

## Branch and commits

Branch `fix/second-audit-findings` from an up-to-date `main`. Each step is one commit. Bug fixes start with a failing test. The user reads and merges the PR.

1. **Same title in one Extract All** (`src-tauri/src/game_addons.rs`)
   - In `downloader_extract_vpks`, load the entries first, so `extracted_name` has its final value.
   - Keep a `HashSet` of names used in this batch. A repeated name becomes `name (2)`, `name (3)`.
   - Put the naming in a small function and test it.
   - Limit: two separate clicks still replace the earlier folder, as the overwrite setting says.
2. **Damaged settings file** (`src-tauri/src/appdata.rs`, `src-tauri/src/change_notes.rs`)
   - Move the body of `change_notes::load` into one shared `load_json` next to `save_json`. It renames a damaged file to `<name>.damaged-<seconds>.json` and returns the default.
   - `Settings::init` and the change notes both use it. `Settings::load` and its unused `sanitize` option go away.
   - Test: a damaged settings file gives the defaults and its content is still on disk.
3. **Keep the old folder until the new one is complete** (`src-tauri/src/vpk/extract.rs`)
   - Unpack into a new, free folder name beside the destination. After success, call `clear_existing` and rename. After an error or a cancel, delete only that new folder.
   - `Directory` and the `Overwrite` mode with an existing folder keep writing in place, because there the files are meant to mix.
   - Tests: a VPK with a bad checksum and a cancelled extraction both leave the old folder untouched and no partial folder behind.
4. **Old details for a replaced VPK** (`src-tauri/src/game_addons.rs`, `app/pages/Downloader.svelte`)
   - Delete the `external` cache. The frontend already caches in `Steam.Addons`.
   - `addChosenVPKs` drops the cached entry of each chosen path before it asks again.
5. **Size analyzer** (`src-tauri/src/addon_size_analyzer.rs`)
   - First a test that records the current layout for a small list, then one with 20,000 addons that fails today.
   - Turn `squarify` into a loop with an index, without `remove(0)`.
6. **Delete leftovers** (finding 6 lists them), the broken link (7), the `steamid` package (8) and the preload lines (10)
   - The Steam2 text becomes a small tested function in `app/`.
   - Search the whole tree again before each deletion.
7. **Rust package updates** (`src-tauri/Cargo.lock` only)
   - `cargo update` for `serde_json` (1.0.157 or later), `anyhow` (1.0.103 or later), `url` (2.5.9) and `crossbeam-epoch` (0.9.20 or later). No new packages chosen by us and no change in `Cargo.toml`.
   - If one of them cannot move without a larger update, leave it and report it.
   - Not here: `steamworks` 0.11 to 0.13.1 changes its interface, so it gets its own branch. Its notice is about player login checks, which this app does not use.
   - Run the OSV lookup again afterwards.

## Reused code

`save_json` (`appdata.rs`), `change_notes::load`, `clear_existing` (`vpk/extract.rs`), the VPK builders in `src-tauri/src/vpk/tests.rs`, `addWaiting` (`app/downloader-list.js`).

## Verification

- `npm test` and `cd src-tauri && cargo test`: all existing tests (60 and 68) and the new ones pass.
- Release build in the scratch folder, then the existing app checks one after another, with the user's own app closed: downloader (40), general (10), cleanup (3), editor and showcase (93).
- By hand in the built app: extract two VPKs with the same title together and open both rows; open the size analyzer and compare it with v1.0.0; a local VPK row shows no Workshop link.
- No Steam upload and no real Workshop download.
- Never stage the ten files that only differ in line endings, nor `CLAUDE.md`, `docs/agents/`, `docs/plans/agent-skills-setup.md`.
