# Greeting per game, and keeping the crash log

## Context

Two small changes before v2.0.0, each in its own branch and pull request:

1. The greeting at the top is the same in both games: "Good evening, {name}!". It should use a title that fits the game, and more games (Half-Life 2, Portal 2) should be easy to add later.
2. The app empties its logs on every start, so a crash message is lost when the app is reopened.

## Branch 1: `feature/greeting-per-game`

| Game | With a Steam name | Without one |
| --- | --- | --- |
| Left 4 Dead 2 | Evening, survivor {name}! | Evening, survivor! |
| Garry's Mod | Evening, modder {name}! | Evening, modder! |

Morning and afternoon work the same way. The greetings are casual in every language, and Arabic uses the Egyptian dialect. The greeting without a name is also shown until Steam answers.

- `i18n/*.json` (13 languages): add a `titles` group with one text per game id (`left4dead2`, `garrysmod`), and put `{title}` in the six `greetings` texts. Arabic keeps its direction marks around the name.
- `app/components/Navbar.svelte`: pass `title`, looked up with `titles.` + `AppData.game.id`, to both greetings.
- A new game later needs one title per language and no change to the greetings.

| Language | Left 4 Dead 2 | Garry's Mod |
| --- | --- | --- |
| en | survivor | modder |
| ar | ناجي (after يا) | مودر (after يا) |
| de | Überlebender | Modder |
| es | superviviente | modder |
| fr | survivant | moddeur |
| kr | 생존자 | 모더 |
| nl | overlevende | modmaker ("modder" means mud) |
| pl | ocalały | moderze |
| pt-BR | sobrevivente | modder |
| ru | выживший | модмейкер |
| tr | hayatta kalan | modcu |
| uk | вцілілий | модмейкере |
| zh-cn | 幸存者 | 模组作者 |

Some languages have only a masculine form here. A native speaker has not checked the translations.

Test first, in `app/locale.test.js`: every language has a title for every game id found in `src-tauri/src/game.rs`, and all six greetings contain `{title}`. A game added without a title then fails the tests.

## Branch 2: `fix/keep-crash-log`

Starts from `main` after branch 1 is merged. Only `src-tauri/src/logging.rs` changes.

- Add `open_log(folder, name)`: rename `<name>.log` to `<name>.previous.log`, replacing the older copy, then open `<name>.log` for appending. The log thread uses it for `stdout` and `stderr` in place of `File::create`.
- Appending also fixes a second way to lose the message. The crash text is added at the end of the file through another handle, and the log thread can then write over it, because it keeps its own position.

Limit: only one previous run is kept. Opening the app twice after a crash, or switching games twice, removes the message.

Tests first, in `logging.rs`, with a temporary folder:
- Opening a log keeps the text of the previous run, and the new file starts empty.
- Text added through another handle is still there after the log writes again.

## Verification, for each branch

- `npm test` and `cargo test --locked`: see the new tests fail first, then run everything.
- Release build, then all 215 app checks with the user's app closed. The settings must be unchanged afterwards.
- Branch 1: screenshots of both games in English, Arabic and the language with the longest greeting, at the smallest window size, to see that the bar still fits. The Steam name is hidden in the pictures.
- Branch 2: start the built app twice and check that the first run's log is in `stderr.previous.log` and `stdout.previous.log`.

This file is renamed to `greeting-and-crash-log.md` and committed with branch 1. No uploads to Steam, no new dependency. The v2.0.0 version change comes after both merges.
