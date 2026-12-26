# Workshop Publisher

Publish and manage Steam Workshop addons for Left 4 Dead 2, Garry's Mod and Source Filmmaker, from a window or the command line.

This is a modified version of [gmpublisher](https://github.com/WilliamVenner/gmpublisher) by William Venner, changed in 2026 to work with Left 4 Dead 2 and Source Filmmaker as well as Garry's Mod. It is not affiliated with the original project or with Valve.

## Features

- Switch between Left 4 Dead 2, Garry's Mod and Source Filmmaker in the sidebar. The app restarts for the other game
- Publish and update Workshop items from an addon folder or a finished `.vpk`, `.gma` or `.zip` file
- Updates send only the fields you changed
- Add, replace, remove and reorder the images and YouTube videos of an addon's page
- Reuse the description of another addon and your earlier change notes
- Browse, search and extract installed addons, `.vpk`, `.gma` and `.zip` files
- Download and extract Workshop items and collections
- See which addons take the most disk space
- 13 languages, with colour-blind and reduced motion modes

## Requirements

Windows, with Steam running and signed in to an account that owns the game. The Linux and macOS code from gmpublisher is still here, but it is not tested.

The app window needs Microsoft Edge WebView2. The installer downloads it when it is missing. If it was removed later, install the app again.

## Command line

```
"C:\Program Files\Workshop Publisher\workshop-publisher.exe" publish --path <folder|file> --title "My Mod" --description-file description.txt --tags "Scripts,Weapons" --preview icon.jpg
"C:\Program Files\Workshop Publisher\workshop-publisher.exe" update --id <id> --path <folder|file> --changes "What changed"
"C:\Program Files\Workshop Publisher\workshop-publisher.exe" --extract addon.vpk --out folder
"C:\Program Files\Workshop Publisher\workshop-publisher.exe" publish --game garrysmod --path <folder|file> --title "My Tool" --description "What it does" --tags "tool,fun"
```

- The program is not on the `PATH`, so use its full path. In PowerShell, put `&` before it.
- The program was renamed in version 2. Scripts written for version 1 need the new path.
- Commands are for Left 4 Dead 2 unless you add `--game garrysmod` or `--game sourcefilmmaker`.
- New items are private unless `--visibility` says otherwise.
- `publish` and `update` print the item ID. Everything else goes to the error output.
- A failure returns a non-zero exit code.
- `cmd` and PowerShell do not wait for a windowed program. Use `start /wait ""` before the path in `cmd`, `Start-Process -Wait` in PowerShell, or call it from a script.

A Left 4 Dead 2 addon folder needs `addoninfo.txt` at its top level, and file names are stored in lower case. A Garry's Mod addon folder may only hold the file types that Garry's Mod allows. The `ignore` list of its `addon.json` is followed.

A Source Filmmaker addon folder needs at least one of `elements`, `maps`, `models`, `particles`, `sound`, `scripts` or `materials` at its top level. File names are stored in lower case. A finished `.zip` must not be compressed, so choosing the folder is easier.

## Limits

- Left 4 Dead 2 uploads go through Steam Cloud, so an addon must fit in the free cloud space of the Left 4 Dead 2 Authoring Tools, about 2 GB.
- An upload cannot be stopped once Steam has started sending it. If you cancel a new item at that point, it is deleted as soon as Steam confirms it. An update goes through.
- `.vpk` files split into several parts are not supported.
- Source Filmmaker support follows the files that Source Filmmaker itself uploads, but published items have not been tested inside Source Filmmaker yet.
- Source Filmmaker unpacks every Workshop item into one shared folder, so its installed addons and their sizes are not listed.

## Build

Needs [Node.js](https://nodejs.org), [Rust](https://rustup.rs) and the Visual Studio C++ Build Tools.

```
npm ci
npm run tauri dev
npm run tauri build
npm test
cd src-tauri && cargo test
```

## Acceptable Use Policy

Workshop Publisher is intended for legitimate Steam Workshop publishing and management activities. The use of this application to publish, distribute, or promote pornographic, sexually explicit, or illegal content is prohibited.

Please review the [Acceptable Use Policy](./ACCEPTABLE_USE_POLICY.md) before using the application.

## License

[GPL-3.0](LICENSE), the same as gmpublisher.
