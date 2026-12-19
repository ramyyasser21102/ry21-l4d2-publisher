# L4D2 Publisher: UI revamp

Repo: `~/Projects/ry21-l4d2-publisher`, branch `feature/l4d2-support`. Paths below are relative to it.

## Context

The app still looks like gmpublisher: gray panels, five different hardcoded blues, Garry's Mod tag colors. You want a compact, industrial L4D2 look in charcoal and muted olive, with your own app icon and placeholder image. Publishing, VPK handling and the Rust code stay as they are.

**Why it needs more than a palette swap:** almost every component has its own hex values, so there is no theme to change. The fix is **design tokens**: colors named by purpose (`--surface`, `--accent`) and defined once, with components using only the names.

## What I found

| Finding | Effect on the plan |
| --- | --- |
| Tauri 2, Svelte 4, plain JS, scoped styles plus `public/global.css`. | Tokens go in `:root` of `global.css`. No new framework. |
| `app/main.js` puts the saved Neutral/Success/Error colors over the CSS. Your saved values are exactly the old defaults. | New CSS defaults alone would never show. See decision 1. |
| `public/img/default_icon.png` is compiled into the Rust code and **uploaded to Steam** as the default preview of new items. | It stays. Your image becomes a separate file. |
| Both PNGs are square with real transparency: app icon 1000x1000, placeholder 1254x1254. | Usable as they are. The placeholder has almost no fully opaque pixels, so I check how it looks on the card color and report it, without editing it. |
| `#A63830` on the surface color has 2.2:1 contrast, and `#656B60` has 2.6:1. Normal text needs 4.5:1. | Danger is for fills and borders only, with white text (6.5:1). Error text uses a lighter `#E5877D` (5.4:1). Disabled text never carries needed information. |
| 136 changed or new files are uncommitted. | Git cannot separate my edits from yours. See step 0. |
| There is no lint or type-check script. | I will report those two as not available. |

## Decisions (approving the plan accepts these)

1. **Saved colors:** a saved color equal to an old default counts as "never customized" and becomes the new default. Any other saved color is kept. This is frontend only. Limit: someone who deliberately picks the exact old blue gets olive.
2. **Custom colors keep their current job** (task messages, progress bars). Navigation, focus and primary buttons use the fixed olive accent. Text on custom colors switches between dark and light for contrast.
3. **Fonts:** Oswald for headings instead of Barlow Condensed, because Barlow Condensed has no Cyrillic and the app ships Russian and Ukrainian. JetBrains Mono for technical text, and the Inter already in the repo for body text. I download the two font files and their OFL licenses from the official `google/fonts` repo into `public/fonts/`. No npm package. Korean and Chinese use system fonts, as they do now.
4. **In-app logo:** the sidebar logo and `favicon.png` also use your app icon, so the old red logo does not remain beside it.
5. **Tags:** the Garry's Mod tag colors are removed and all tags get one muted style. The size analyzer reads its group colors from these tags, so its groups become one color, told apart by label and spacing.
6. **"Remove all" in the downloader** asks for confirmation, using the existing `Modal.svelte`. Today it cancels everything at once.

## Steps

**0. Protect your work.** Copy all tracked and untracked project files (not ignored ones, so no `node_modules`, `target` or environment files) to `~/ry21-l4d2-publisher-before-revamp`. Run the existing tests and build first, so old failures are not blamed on the revamp.

**1. Tokens and global styles**, in `public/global.css`:
- Your full palette, plus lighter text variants for danger, warning and success, radii 2/4/6px, spacing 4 to 32px, and three font variables.
- Shared styles for buttons (primary, secondary, destructive), inputs, tags, tooltips, scrollbars and `:focus-visible`. These replace the copies inside components.
- Scrollbars become thin and muted where content scrolls. They are hidden today.

**2. Saved colors**, test first: new `app/theme.js` and `app/theme.test.js` hold the old-default mapping and the dark/light text choice. `main.js` calls it, and the Settings pickers then show the new colors.

**3. Navigation and layout:** `App`, `Navbar`, `NavSidebar`, `Sidebar`, `SidebarItem`. Olive marker on the active item, separated groups, same size and behavior.

**4. Shared components:** `Modal`, `ContextMenu*`, `Setting(s)`, `Switch`, `Search`, `Task`, `Loading`, `Dead`. Remove the modal blur and the bouncing task animation. Steam status keeps its icon and text as well as color.

**5. Listings and placeholder:**
- New `app/components/AddonThumbnail.svelte` shows the preview, or `/img/addon-placeholder.png` if it is missing or fails to load. A failed flag, reset when the URL changes, switches once, so there is no error loop.
- Used in `Addon.svelte`, `Search.svelte` and for existing items in `PreparePublish.svelte`. All card thumbnails become square with `object-fit: contain`, so nothing is stretched or cropped.
- The size analyzer draws on a canvas, so it loads the same image there and reads its colors from the tokens.
- `Dead` stays for real errors and empty lists.

**6. Publishing, inspector and downloader:** `PreparePublish`, `PreviewVPK`, `FileBrowser`, `DestinationSelect`, `Downloader`, `DownloaderJob`, `AddonSizeAnalyzer`. Compact rows, mono for IDs, paths, file names and sizes, and the confirmation from decision 6.

**7. Keyboard access:** action controls that are clickable `<div>`s (publish, browse, extract, remove, page and nav items) become `<button>`s with the same handlers, because a `<div>` cannot show a focus state. Add-on cards and file rows stay as they are.

**8. Images and icons:**
- Copy `l4d2publisher.png` to `src-tauri/app-icon.png` and `addon_icon.png` to `public/img/addon-placeholder.png`, byte for byte. The originals stay in Downloads.
- Run `npm run tauri icon -- src-tauri/app-icon.png` into a temporary folder, then copy only the desktop files already present in `src-tauri/icons/`. This avoids unused iOS and Android files.
- `tauri.conf.json`: add `icon.icns` to the bundle icons, which the macOS build needs.

No comments in code, no new npm packages, no Rust source changes, no commits.

## Verification

1. `npm test`, `npm run build`, and `cargo test --manifest-path src-tauri/Cargo.toml`, because the icons are compiled in.
2. `grep` for hex and `rgb()` colors in `app/`: none left outside the tokens, or listed with a reason.
3. `npm run tauri dev`: open every page, dialog and context menu at 800x600 and at a large size. Check hover, active, focus and disabled states with mouse and keyboard, and one Cyrillic language.
4. Placeholder: missing URL, broken URL and invalid image. Confirm there is one fallback and no repeated requests.
5. Saved colors: old defaults become the new ones, and a custom color survives a restart.
6. `npm run tauri build`: check the installer, window and taskbar icons, and that fonts and placeholder load in the built app.
7. Nothing is published to Steam. I check the publish form up to the last button, and you do a real upload if you want one.

macOS and Linux icons are generated but cannot be tested on this PC. The final report follows your spec: changes, files, assets, real command results, limits and assumptions.

On approval, this plan is copied to `docs/plans/ui-revamp.md` in the repo.
