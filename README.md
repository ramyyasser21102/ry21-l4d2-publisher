# L4D2 Publisher

Publish and manage Left 4 Dead 2 Workshop addons, from a window or the command line.

This is a modified version of [gmpublisher](https://github.com/WilliamVenner/gmpublisher) by William Venner, changed in 2026 to work with Left 4 Dead 2 instead of Garry's Mod. It is not affiliated with the original project or with Valve.

## Features

- Publish and update Workshop items from an addon folder or a finished `.vpk`
- Updates send only the fields you changed
- Add, replace, remove and reorder the images and YouTube videos of an addon's page
- Reuse the description of another addon and your earlier change notes
- Browse, search and extract installed addons and `.vpk` files
- Download and extract Workshop items and collections
- See which addons take the most disk space
- 13 languages, with colour-blind and reduced motion modes

## Requirements

Windows, with Steam running and signed in to an account that owns Left 4 Dead 2. The Linux and macOS code from gmpublisher is still here, but it is not tested.

## Command line

```
l4d2-publisher publish --path <folder|vpk> --title "My Mod" --description-file description.txt --tags "Scripts,Weapons" --preview icon.jpg
l4d2-publisher update --id <id> --path <folder|vpk> --changes "What changed"
l4d2-publisher --extract addon.vpk --out folder
```

- New items are private unless `--visibility` says otherwise.
- `publish` and `update` print the item ID. Everything else goes to the error output.
- A failure returns a non-zero exit code.
- `cmd` and PowerShell do not wait for a windowed program. Use `start /wait` in `cmd`, `Start-Process -Wait` in PowerShell, or call it from a script.

The addon folder needs `addoninfo.txt` at its top level. File names are stored in lower case.

## Limits

- Uploads go through Steam Cloud, so an addon must fit in the free cloud space of the Left 4 Dead 2 Authoring Tools, about 2 GB.
- An upload cannot be stopped once Steam has started sending it. If you cancel a new item at that point, it is deleted as soon as Steam confirms it. An update goes through.
- `.vpk` files split into several parts are not supported.

## Build

Needs [Node.js](https://nodejs.org), [Rust](https://rustup.rs) and the Visual Studio C++ Build Tools.

```
npm ci
npm run tauri dev
npm run tauri build
npm test
cd src-tauri && cargo test
```

## License

[GPL-3.0](LICENSE), the same as gmpublisher.
