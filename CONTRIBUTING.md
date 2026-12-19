# Contributing

## Branches

Start every change from an up-to-date `main`, on its own branch named `<type>/<topic>`: `feature/`, `fix/`, `hotfix/`, `docs/` or `chore/`.

Make one signed commit for each meaningful change. Titles look like `fix: keep the window size when a setting changes`.

## Pull requests

- `main` only changes through a pull request, and only by squash merge. Each pull request becomes one commit there.
- The pull request title and description become that commit, so write them as `<type>: <what it does>` and Problem, Changes, Outcome.
- Add the `enhancement`, `bug` or `documentation` label. Release notes are grouped by label.
- Branches that join another branch use a normal merge.
- A squashed branch is finished. Start the next change from `main` again.

To undo a change, press **Revert** on its merged pull request and merge the pull request that opens.

## Tests

```
npm test
cd src-tauri && cargo test
```

## Releases

Versions follow [semantic versioning](https://semver.org): major for breaking changes, minor for features, patch for fixes.

1. In a pull request, set the new version in `package.json`, `src-tauri/tauri.conf.json` and `src-tauri/Cargo.toml`, then run `npm install` and `cargo check` to update both lockfiles.
2. After it is merged, tag `main` and push only that tag:

   ```
   git switch main
   git pull
   git tag -s v1.2.3 -m "v1.2.3"
   git push origin v1.2.3
   ```

3. GitHub builds the installer into a draft release. Check it, then publish it.

Version tags cannot be moved or deleted. If a release is wrong, fix it in a new version. Never push all tags at once, because clones may hold the old gmpublisher tags.
