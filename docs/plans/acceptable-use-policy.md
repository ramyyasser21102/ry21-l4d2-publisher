# Acceptable Use Policy

Branch `feature/acceptable-use-policy`, from an up-to-date `origin/main`. The untracked `CLAUDE.md`, `docs/agents/` and `docs/plans/agent-skills-setup.md` stay out of it. This file is renamed to `acceptable-use-policy.md`. Nothing is committed until you ask.

## Context

Workshop Publisher has no written rules about what it may be used for. This adds a policy against publishing pornographic, sexually explicit or illegal content. It is shown once at first launch, stays readable from the About dialog, and is mentioned where items are published. It is a statement of conditions, not a filter: nothing scans, tracks or blocks content.

## Licence finding

The app is GPL-3.0 and built on gmpublisher.

| GPL-3.0 | What it says | Effect |
| --- | --- | --- |
| Section 2 | Affirms "unlimited permission to run the unmodified Program" | An agree-or-exit step can be read as limiting this |
| Section 10 | "You may not impose any further restrictions" | "Users must not..." can be read as one |
| Section 7 | Anyone may remove a further restriction | A fork may drop the policy |

**Your decision:** keep the text, checkbox and Decline & Exit, and add this section at the end of the policy:

> ## Relationship to the Software License
>
> This policy is separate from the software license. Workshop Publisher is free software under the GNU General Public License, version 3. This policy is not part of that license and does not limit any right it grants, including the rights to run, copy, modify and share the software. If this policy and the license conflict, the license applies.

What remains: agree-or-exit still has some tension with section 2. This is my reading, not legal advice. `LICENSE`, `License.rtf` and the copyright notices are not touched.

## Changes

### 1. Documents
- `ACCEPTABLE_USE_POLICY.md`: your text plus the section above.
- `ACCEPTABLE_USE_POLICY.ar.md`: full Arabic translation, for you to check.
- `README.md`: an "Acceptable Use Policy" section with your text, just before "License".

### 2. Stored acknowledgement
- `src-tauri/src/appdata.rs`: add `accepted_policy_version: Option<u32>` to `Settings`, default `None`. `#[serde(default)]` already makes old settings files load, so existing users are asked too.
- It is saved in the existing `settings.json` through the existing `update_settings` command. Only the version number is stored: no date, name or network request.
- New `app/policy.js`:
  - `POLICY_VERSION = 1`, independent of the app version. Raise it when the meaning of the policy changes.
  - `needsAcknowledgement(settings)`: true when the stored version is not the current one.
  - `policyBlocks(markdown)`: splits the policy into headings, paragraphs and lists. The file only uses those three, so no Markdown package is needed.

### 3. Components (`app/components/`)

| New | Purpose |
| --- | --- |
| `PolicyText.svelte` | Scrollable full policy. Imports the `.md` files with Vite's `?raw`, so the app and repository texts cannot differ. Arabic for Arabic users, English for everyone else, with the right `lang` and `dir`. |
| `PolicyDialog.svelte` | Read-only: `Modal`, title, `PolicyText`, close button. |
| `PolicyGate.svelte` | First launch: `Modal` without `cancel` (Escape and backdrop clicks do nothing), `/img/logo.png`, title, purpose, prohibition with `WarningIcon`, `PolicyText`, checkbox and two buttons. |

| Changed | How |
| --- | --- |
| `App.svelte` | Renders `PolicyGate` beside `<main>`, and makes `<main>` `inert` until accepted. `Modal` does not trap focus, so without this the Tab key would reach the app behind the dialog. |
| `About.svelte` | A full-width `.btn` with a new `ShieldIcon` opens `PolicyDialog`. Everything already there stays. |
| `AddonEditor.svelte` | One notice across the top of the footer, for both new items and updates, visible in every section. The policy name is a button that opens `PolicyDialog`. No checkbox. |
| `icons.js` | `ShieldIcon`, from the installed Material pack. |

- Accept saves the version and closes the dialog. Decline calls `getCurrentWindow().destroy()`, which the editor already uses and the app already has permission for.
- Styles use only the existing variables, so both game themes and colour-blind mode work without extra rules. The policy area scales with the window height, and the dialog itself scrolls if a small window needs it.

### 4. Texts
A new `policy` group in all 13 `i18n/*.json` files: `title`, `purpose`, `prohibited`, `acknowledge`, `accept`, `decline`, `notice`. The notice marks its link as `...Workshop Publisher |Acceptable Use Policy| and...`, so each language can put the link where its grammar needs it.

## Tests first (red, then green)
- `app/policy.test.js`: never accepted, older version and current version; headings, lists and paragraphs, including Windows line endings; both policy files have the same structure; README links to a file that exists.
- `app/locale.test.js`: every language has all `policy` texts, none left in English, and each notice splits into exactly three parts.
- `appdata.rs`: settings from before the policy load as not accepted; an accepted version survives saving and loading.

## Verification
1. `npm test`, `npm run build`, and `cargo test --locked` in `src-tauri`. The project has no lint script, so I will report that as not available.
2. Playwright on the Vite page with fake app data: gate, About and editor notice in both themes and colour-blind mode, in English, Arabic and German, at 800x600 and larger, at 150% scaling, using only the keyboard.
3. The real app (`npm run tauri dev`, Steam running): dialog on first launch, Decline closes it and asks again next time, Accept is remembered after a restart, and a different stored version asks again. I copy your `settings.json` first and restore it afterwards.
4. I will not publish a real Workshop item. The upload code is unchanged; a real publish is yours to try.

## Not included
- **Command line:** `publish` and `update` show no policy and need no acknowledgement. Blocking them would break existing scripts, and your spec does not mention them.
- No sidebar item, content checks, version bump or change to uploads.
- The translations other than English are mine and unchecked.
