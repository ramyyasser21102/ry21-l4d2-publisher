# Set up the agent skills config

## Context

The engineering skills (`to-tickets`, `to-spec`, `triage`, `wayfinder`...) need to know where issues live, which labels to use and where domain docs are. This repo has none of that yet: no `CLAUDE.md`, `AGENTS.md`, `GLOSSARY.md`, `docs/adr/` or `docs/agents/`.

The only git remote is `upstream` (`WilliamVenner/gmpublisher`), so `gh` currently targets the original author's project. Tickets must go to a repo you own.

## Decisions

| Topic | Choice |
| --- | --- |
| Issue tracker | GitHub Issues in a new **public** repo, `ramyyasser21102/ry21-l4d2-publisher` |
| Triage labels | The five defaults, same as `ry21-l4d2` |
| Domain docs | Single-context (not a monorepo) |
| Agent file | New `CLAUDE.md` at the root |

## Steps

### 1. Create the GitHub repo and point `gh` at it

```bash
gh repo create ramyyasser21102/ry21-l4d2-publisher --public --description "Left 4 Dead 2 Workshop publisher, based on gmpublisher"
git remote add origin git@github.com:ramyyasser21102/ry21-l4d2-publisher.git
gh repo set-default ramyyasser21102/ry21-l4d2-publisher
```

The repo stays empty: **no code is pushed**. `set-default` is needed because `gh` prefers a remote named `upstream` over `origin`; without it, issues could still go to the original project.

### 2. Create the missing labels

`wontfix` comes with every new GitHub repo. Create the other four with `gh label create <name> -R ramyyasser21102/ry21-l4d2-publisher --description "<meaning>"`, using the meanings in the triage template: `needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`. If `wontfix` turns out to be missing, create it too.

### 3. Write four files

- `CLAUDE.md`: an `## Agent skills` section that summarises the three files below.
- `docs/agents/issue-tracker.md`: the skill's GitHub template, naming this repo and warning never to write to `upstream`.
- `docs/agents/triage-labels.md` and `docs/agents/domain.md`: the skill's templates, unchanged.

## Not included

- No commit and no push. Existing uncommitted work is not touched.
- No `GLOSSARY.md` or `docs/adr/`: `/domain-modeling` creates them when there is something to record.

## Verification

1. `gh repo set-default --view` prints `ramyyasser21102/ry21-l4d2-publisher`.
2. `gh repo view --json nameWithOwner,visibility,hasIssuesEnabled` shows that repo, public, with issues on.
3. `gh label list` shows all five triage labels.
4. `gh issue list` runs without error and is empty.
5. `git remote -v` shows `origin` and an unchanged `upstream`.
6. `git status --short CLAUDE.md docs/agents` shows the new files, so none are ignored by git.
