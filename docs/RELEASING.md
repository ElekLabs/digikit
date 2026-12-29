# Releasing digikit

This guide covers version metadata with Nx's `release version` subcommand. It does not publish artifacts,
create tags or commit changes. For verification before release, follow [Testing](TESTING.md).

## Version ownership

Shipped non-core modules own independent `[module].version` values in `module.toml`, including raw
modules. Fixtures and patched-in core adapters are excluded. Nx derives their `release-module` tag
from the manifest category and shipped root; the `modules` release group uses those tags.

Each service (`role = "service"`, not a fixture) owns its `[module].version` in `services/<service>/dks/module.toml`
and is in the independent `services` group (tag `release-service`). Beside it, `surface.toml` is the committed baseline of what
the service provides (its imports with signatures and its record kinds); `nx release version` refreshes it with the version, and
the `service-versions` gate (run by `lint`) fails a change to the surface that the version does not cover.
A module's need for a service is the newest `since` among the imports it calls, and the loader accepts a provider only on the
need's MINOR (MAJOR from 1.0). So in 0.x a provided import's `since` in `sdk/decl` is on its service's current MINOR:
`nx release version` of a MINOR (or MAJOR) bump raises every `since` of that service below the new x.y.0 to x.y.0, and the gate
fails a `since` off that scale. Consequence: every module of that service rebuilds, as the bump already refuses the old ones.

The runtime release also defines the SDK release: `[runtime].version` in `sdk/decl/version.toml` is its only place.
`runtime/core/module.toml` has no `version` (patchkit refuses one; it fills the runtime's version in from `sdk/decl`), so a bump
changes `sdk/decl/version.toml` (with the `processor_part` and `module_exports` floors at a MINOR bump) and the files `patchkit gen`
writes from it, and nothing in the image manifest. What a bump selects is in [Testing](TESTING.md) "Runtime areas". The `runtime` group
versions that one identity. SDK contract numbers are a separate internal check.
Versioning one module or the runtime does not bump dependents or rewrite dependency declarations.

A call of the runtime that was added since the last release has `since = "next"` in `sdk/decl` ([add a call](../sdk/README.md#add-a-call)).
`nx release version` of the group `runtime` writes the new number in its place. Do this before you release or flash a build with new calls,
then run `mise run gen:modules`.

## Choose and preview a version

While experimental at `0.x`, choose minor for breaking changes and patch for features/fixes; `1.0.0`
is an explicit future milestone. Bump names are literal (`minor` changes `0.5.4` to `0.6.0`).
Packed versions must be plain `major.minor.patch`, each part at most 255; prerelease and build suffixes
are rejected.

Run from the repository root, replacing `MODULE_ID` with the module's manifest ID. Choose the bump
explicitly; these examples preview a module patch and a runtime minor:

```sh
pnpm nx:pilot release version patch --projects=MODULE_ID --dry-run
pnpm nx:pilot release version minor --groups=runtime --dry-run
pnpm nx:pilot release version minor --projects=core/services/machines --dry-run
```

An explicit version also works; for example, preview a future runtime milestone with:

```sh
pnpm nx:pilot release version 1.0.0 --groups=runtime --dry-run
```

## Apply reviewed metadata

After reviewing the preview and choosing the intended bump, omit `--dry-run`:

```sh
pnpm nx:pilot release version patch --projects=MODULE_ID
pnpm nx:pilot release version minor --groups=runtime
```

The adapter changes only quoted version values through Nx's Tree, preserving TOML comments and
formatting. For a service it also rewrites `surface.toml` at the new version; the diff of that file
is the review of what the bump covers. Inspect the resulting diff. Git commits, staging, tags, pushing and changelogs are disabled.
Use only `nx release version` for this workflow; combined release and publishing are not configured
or part of these commands. Generated SDK sources and core objects still need their normal
generation/build checks before release verification.

## Changelogs and tags

Changelogs come from the Conventional Commits since the last tag of the project or group ([commits](COMMITS.md)).
The flow:

One PR carries the version bump, the changelogs and the tags:

1. Branch from `main`, for example `release/<what>`.
2. `pnpm nx:pilot release version <bump> --projects=ID` (or `--groups=runtime|services`). Review the diff:
   `module.toml` / `sdk/decl` versions and, for services, `surface.toml` and the raised `since` values in `sdk/decl`.
3. `pnpm nx:pilot release changelog <version> --projects=ID` (same selection; the command needs the explicit
   version). The first release of a project has no tag: add `--first-release`, or `--from <ref>`.
   It writes the `CHANGELOG.md` files and creates the release tags on the branch's HEAD
   (`{projectName}@{version}`, `runtime@{version}`).
4. Commit everything as `chore(release): <projects and versions>`, push the branch and the tags
   (`git push --follow-tags`, or push the tags explicitly), and open the PR.
5. Merge the PR with a merge commit: the tagged commit stays in `main`'s history, so the next changelog
   starts after it.
6. If the PR changes before merge, move the tags to the new HEAD: `git tag -d <tag>`,
   `git push --delete origin <tag>`, then `git tag <tag>` by hand and push it.

Changelogs land at the repo root (runtime and SDK), in `services/<service>/dks/CHANGELOG.md`, and in each
shipped module's folder.

## Compatibility

How a module's version needs are checked at load (runtime word, per-service needs, the bump check) is in
[SDK versioning by service](plans/sdk-versioning-by-service.md).
