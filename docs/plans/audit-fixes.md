# Fix the 18 audit findings

## Context

The audit of the whole repo found 18 problems: the app can freeze, a published description can be cut short, extraction can overwrite your files, and the Rust tests crash. You asked to fix all of them. The outcome: a green test suite you can trust, no known freeze or data loss, and about 700 fewer lines.

Numbers in brackets are the audit finding numbers. Behavior changes are test-first. Nothing is committed or pushed until you ask.

## What planning changed

- **[6] Likely lead:** `src-tauri/rust-toolchain.toml` pins Rust 1.97.0, but it is only found when cargo runs from `src-tauri`. The crashing run started from the repo root, so it used 1.100.1. The README gives that same root command. This is a lead, not a proven cause.
- **[13] My first idea was wrong:** a limit of a few minutes could break a slow but healthy 2 GB upload, because Steam transfers the file during that wait. Instead, stop only when Steam itself is no longer running.
- **[2] needs one extra guard:** running requests in parallel makes more threads call Steam's callback loop at once, and the `steamworks` crate does not protect it. One lock fixes that.

## Phase 0: get the tests running [6]

1. Run the tests once from `src-tauri` (Rust 1.97.0) and once from the root (1.100.1), one after the other, with `--nocapture --test-threads=1`, to find the crashing test and whether the version matters.
2. Fix the cause. If it is only the version, change the README command to `cd src-tauri && cargo test`.
3. If the cause needs a dependency upgrade or a larger change, **stop and ask you**. No later Rust phase starts before the suite is green.

## Phase 1: freezes and lost data

| # | Change | Files | Test first |
| --- | --- | --- | --- |
| 1 | Sleep only `while` the state is `Discovering`, then check once more. Use `self`, not the global | `game_addons.rs` | A waiting thread returns after discovery ends |
| 18 | `num_cpus::get().saturating_sub(2)` | `util/macros.rs` | None, one-line change |
| 3 | Move the page range into a small `page_slice` function that caps the start | `game_addons.rs` | Page past the end is empty; last partial page is right |
| 2 | Start a thread per request. `update_settings` and `window_resized` stay in order on the current queue. In `Steam::run_callbacks`, skip the call when another thread already holds the new lock | `commands.rs`, `steam/mod.rs` | By hand: Cancel during a bulk extraction, settings with Steam closed |
| 4 | Add `.set_return_long_description(true)` to the item fetch | `steam/workshop.rs` | By hand: open a long description from search |
| 5 | New `app/extract-destination.js` picks `NamedDirectory` or `Directory`. Remove the two `sanitize` arms that swap them, which also flip a saved folder when its drive is missing | `DestinationSelect.svelte`, `appdata.rs` | Node test for every destination, box on and off |

## Phase 2: search [7, 12]

Replace the two lists, the `dirty` flag and all `unsafe` code in `search.rs` with one `RwLock<HashMap<SearchItemSource, Arc<SearchItem>>>`:

- The key is the item ID or path, so duplicates cannot exist.
- A new `rename_installed(id, title)` replaces the item under the lock. `steam/workshop.rs` calls it instead of editing text in place.
- A refresh replaces installed items, so addons from an old game folder disappear.
- `quick` scores everything, sorts by score then newest, and keeps 10.

The data sent to the window keeps its shape. Tests: an exact title wins among 50 partial matches, adding twice gives one result, a renamed item is found by both titles, and a refresh drops old items.

## Phase 3: settings, downloads, Steam

| # | Change | Files | Test first |
| --- | --- | --- | --- |
| 9 | Write `settings.json.tmp`, then rename it over the old file, with one save at a time | `appdata.rs` | A save replaces the old file and leaves no temporary file |
| 10 | `update_settings` keeps the current window size and maximized state | `appdata.rs` | Old values from the window do not win |
| 8 | One `fail_download` helper replaces the two existing copies. Use it for every ID dropped because Steam is disconnected or a lookup failed, with the existing `ERR_DOWNLOAD_FAILED` text | `steam/downloads.rs` | By hand: paste a link with Steam closed |
| 11 | New `app/page-cache.js`: a `null` or failed page is an error and is not stored. `AddonScroller` shows that error instead of "no addons" | `steam.js`, `AddonScroller.svelte`, `en.json`, `ar.json` (one new string) | Node test: failure, then a retry that works |
| 13 | In `wait_for`, return the existing `NoResponse` error when `SteamAPI_IsSteamRunning()` is false | `steam/remote_storage.rs` | By hand, see Verification |

## Phase 4: extraction and packing

- **[14]** Split the folder clearing out of `ExtractDestination::prepare` in `vpk/extract.rs` into a function that takes the path and the overwrite mode. Test Overwrite, Delete and the numbered fallback in temporary folders. Recycle is checked by hand, so tests do not fill your Recycle Bin. Also fix the fallback that uses the parent folder once 255 names are taken.
- **[17]** In `vpk/ignore.rs`, default patterns without `*` or `/` also match the file name in any subfolder. `LICENSE.*` does not, because `materials/license.vmt` can be a real game file. Test both cases.

## Phase 5: remove unused code [16]

Delete, after searching for each name once more:

- **Features:** content generator, Subscriptions page and command, `full_search`, `FileDrop.svelte`, Prism files and their tags in `index.html`.
- **Rust helpers:** `dedup_unsorted`, `write_tauri_settings`, `callback_once_with_data`, `progress_incr` with its message type, the `fetch_users*`, `fetch_user_async` and `fetch_collection_items*` functions, the `users` cache and `PromiseCache`, `AtomicRefMutSome`, `try_block!`, `check_file`, `file_size`.
- **JS:** `lockWorkshopAddons`, `getSubscribedAddons`, and strings nothing uses, in all 13 language files.
- **Dependencies:** `bincode`, `chrono`, `dirs` (`dirs-next` already has `download_dir`), `sirv-cli`, `rollup-plugin-svelte-svg`.

## Phase 6: Content-Security-Policy [15]

Set `app.security.csp` in `tauri.conf.json`, after checking the Tauri 2 docs with Context7. Starting point: only the app's own files by default, `https:` and `data:` images (Steam previews), inline styles (Svelte uses them), and connections to Tauri and `ws://localhost:*`. No inline scripts. This comes last, so a blocked request is not confused with another change.

## Not included

- The 16 npm alerts in build tools: fixing them means moving to Svelte 5.
- A "show more" button for search.
- Your existing uncommitted work stays as it is; these changes go on top of it.

## Verification

1. After each phase: `npm test` and `cargo test`, with the real output reported.
2. At the end: `npm run tauri build`. It must finish without new warnings.
3. In the app: open Installed Addons and search right after launch, cancel a bulk extraction, extract with the box on and off, change the game folder while scrolled down, resize then toggle a setting, and check previews, sounds and the size analyzer under the new policy.
4. Download a collection of more than 50 items. Steam's header sets 50 results per page and our lookup does not split larger lists. If it fails, I report it before changing anything.
5. **Needs your OK when we get there:** one private test upload on your Steam account, closing Steam halfway to check [13], then deleting the item.

