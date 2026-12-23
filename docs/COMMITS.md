# Commit messages

Commits follow [Conventional Commits](https://www.conventionalcommits.org/). The changelogs
([releasing](RELEASING.md)) are generated from them.

```text
type(scope)!: subject
```

- `type` is one of `feat`, `fix`, `perf`, `refactor`, `docs`, `test`, `build`, `ci`, `chore`, `revert`.
- `scope` is optional, lower-case, the area touched: `sdk`, `machines`, `dkglyph`, `runtime`, `tools`, `docs`.
  It may contain `/`.
- `subject` is imperative, does not end with a period; the whole header is at most 100 characters.
- Footers are free (`Co-Authored-By:` is fine).

## What shows in changelogs

| Type | Changelog |
| --- | --- |
| `feat` | shown, "Features" |
| `fix` | shown, "Fixes" |
| `perf` | shown, "Performance" |
| `refactor`, `docs`, `test`, `build`, `ci`, `chore` | hidden |

Merge, `fixup!`, `squash!` and revert commits are not checked.

## Breaking changes

Mark one with `!` after the type or scope, or a `BREAKING CHANGE:` footer. It shows in the changelog
whatever its type. Bumps stay manual and literal (see [releasing](RELEASING.md)): in 0.x a breaking
change in a service needs a `minor` bump of that service. The `service-versions` gate enforces the ABI
part; the commit mark is for readers.

## Hook and CI

`mise run setup` runs `lefthook install`; the hooks sit in the shared git dir, so every worktree has them
(`lefthook.yml` is the one config, see [development](DEVELOPMENT.md#git-hooks)). The `commit-msg` hook runs
commitlint locally, but only once lefthook is installed (`mise run setup`); CI always checks every commit of a pull
request and the pull request title. A title edit does not rerun the
check, and the merge queue does not look at the title: after an edit, push a commit or close and reopen the pull
request. On a first-time contributor's fork, CI starts only when a maintainer approves it, so check the title in
review before that: `echo "TITLE" | pnpm exec commitlint`.

## Examples

```text
feat(machines): add a ring-mod voice
fix(runtime): reset the loader state on a failed load
perf(dkglyph): cache glyph bounds
feat(sdk)!: remove the v1 sample callback
docs: describe the release flow
```
