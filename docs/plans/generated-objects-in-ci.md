# Generated objects and sidecars in CI

Status: agreed by Em (2026-12-22); implemented on `build/objects-key-index` (see "8. As built").

## 1. The problem

`.gitattributes` gives `runtime/**/build/*.dko.prov.json` and `services/**/build/*.dko.prov.json` the merge driver `generated-object`. The driver
is local git config (`merge.generated-object.driver true`, set by `tools/devtools/worktree-setup.sh`). It keeps one side and lets `objects-check`
demand a rebuild. GitHub does not have the driver. When a merge to `main` rebuilds sidecars, every open PR that also changed a sidecar is DIRTY
on GitHub, cannot enter the merge queue, and stays so even with green CI.

The local fix (merge main, rebuild objects, `test:integration`, about 1 h) loses the race to the next main merge. #1304, #1220 and #1313 were
stuck this way.

Measured on `main` over the last week: 177 of 1122 commits touched a sidecar. There are 75 sidecars (50 under `runtime/platform`, 7 under
`runtime/core`, the rest under `services/`). A sidecar holds two fields, `cflags` (constant) and `source_sha256`. The hash covers the module's
manifest closure, the Cargo path dependencies, `rustc_wrapper::GENERATION` and the toolchain pins. So any change to a shared source (the runtime
core, the SDK, patchkit-build) changes dozens of sidecars at once.

## 2. What the committed files are for today

The `.dko.json` objects are already not committed (LAYOUT.md "The objects store"): they are ignored build output, supplied from the `objects`
branch by `source_sha256`. The only committed `.dko.json` is the fixture `packages/dksharc/tests/fixtures/pluck-dsp.dko.json` (no sidecar; leave
it). So option (b) of the brief is already the state for objects. Only the sidecars are committed.

The sidecar is the key that names an object. It is committed because the key cannot be computed everywhere. The hash of a Rust or SHARC object
is computable from files, but a ColdFire C or assembly object's hash reads the m68k preprocessor's dependency list and the compiler version.
CI jobs without the image, Pages, and a Mac without the m68k toolchain cannot compute it.

Readers:

- Build: `patchkit build` (`packages/patchkit-build`) writes the sidecar next to a new object. `adopt_stored` and the store
  (`packages/patchkit/src/objstore.rs`) read the committed sidecar, fetch `objects/<hash>/<name>.dko.json` and make the tree file equal to it.
  The module library (`module.rs`) is the one seam.
- Checks: `patchkit build --check-hash` (job `objects`, stable Rust only) compares sidecars with the sources for Rust and SHARC objects and skips
  ColdFire C and assembly. `patchkit:objects-check` rebuilds everything and runs in the gate. `tools/nx/check-objects-published.mjs` lists the
  sidecars whose object the store lacks. `object-state.mjs` fails the gate when a sidecar changes during the run. `tracked-objects.mjs`,
  `explain.mjs`, `gate-context.mjs` and `byte-manifest.mjs` use the sidecars as the inventory of core objects.
- Nx: the full device keys hold `**/build/*.dko.json` and the sidecars as outputs of `build-objects`. The key reads sources, not sidecar bytes.
- CI: `objects-build` (PR, merge group) builds in the toolchain image, fails if the sources give another sidecar, and hands the objects to
  `test`. `objects-publish` (main) publishes. Pages waits for the sidecars of its commit to be in the store.

If they are not committed: Pages and the CI jobs lose the inventory and the key. A Mac without toolchains cannot find the objects of a checkout.
`check-objects-published` has nothing to list. The merge-ref check has nothing to compare.

## 3. Options

**(a) Sidecars not committed; objects as today.** Sidecars become ignored build output. Main CI publishes, beside the objects, an index
`objects/index/<main-commit-sha>.json` (module path to `source_sha256` and `cflags`). Local readers without a toolchain take the index of the
merge-base with `origin/main`. PR jobs build in the image (they already do) and use the sidecars they produce.
Cost: medium (store reader, CI jobs, check tools, about 6 files in `tools/nx`). Risk: a PR that changes core sources has no stored objects until
CI builds them; a no-toolchain Mac then waits for the CI artifact. That is today's behaviour, since the objects of an unmerged sidecar are not
in the store either.

**(b) Neither committed.** Already true for objects; see section 2. Nothing to do beyond (a).

**(c) Committed, PRs must not change them, the merge group regenerates and commits them to main.** Needs a bot commit into `main` from the merge
queue (branch protection, a second commit per merge, the queue's ref can no longer be fast-forwarded). A check that refuses sidecar edits breaks
every local `patchkit build` flow and the gate's "sidecars must not change" rule. Cost: high. Risk: high (history writes by CI, the queue races
itself).

**(d) Keep the files, conflict-free by construction.** Not possible. Each sidecar already is one small file per object. The conflict is the
same file changing on both sides, and the changing field is `source_sha256`, which depends on shared sources. Two PRs that touch different
modules still both change every sidecar the shared source reaches, and the new value is a function of both edits, so a merge of the two text
sides is wrong and only a rebuild gives the right value. A driver on GitHub does not exist. Rejected.

**Recommendation: (a).** It removes the cause (a derived value in the diff), keeps one implementation of the store, and reuses what #1214 built
(reproducible objects, CI as sole builder and publisher). (c) adds a CI writer to `main`. (d) cannot work.

## 4. The design

Owners: the store (`objstore.rs`) owns where a key and an object come from; `patchkit build` owns producing both; CI owns publishing.

**Key.** The key of a module stays `source_sha256`. Two ways to get it, tried in order: compute it (Rust and SHARC objects, and ColdFire with
the toolchain present) or look it up in the index of a published commit. Never guess: no key means a loud failure naming the module and what to
do.

**Local flow.**

- With toolchains: `patchkit build` and `dk:dev` build as now. The sidecar is written but ignored by git. Nothing to commit.
- Without toolchains (Mac): checkout, `patchkit` finds the merge-base with `origin/main`, fetches `objects/index/<sha>.json` (once per process,
  as the store already does) and the objects it names. If the working tree changed a core source, the module is stale for the index: fail with
  "build locally (m68k toolchain) or take the CI artifact of this PR".
- `dk:dev` and tests read objects through the module library, so no caller changes.

**CI.**

- `objects` (PR and merge group): `build --check-hash` is replaced by a check that the objects computable without a compiler match the index
  of the base. It becomes a pre-filter that lists which modules need a build. It no longer compares with a committed file.
- `objects-build` (PR and merge group): runs always when a core source changed, in the image, with the sidecars written to the workspace. The
  artifact `ci-objects` carries objects and sidecars to `test`. The merge group does the same on the queue's ref (base plus all queued PRs), so
  two queued PRs are built together.
- `objects-publish` (main): publishes the objects and the index of the commit. The index is the file `check-objects-published` and Pages wait
  for (`--wait`). One publisher at a time, append only, as now.
- `toolchain-image-wait` is unchanged.

**What `build --check-hash` becomes.** It stops comparing with committed files. It prints the hash it computes per module. CI uses the output as
the cheap key, and the `objects` job compares it with the index of the base to find out what changed (replaces the "missing" listing). `build
--check` (full rebuild) is the gate check and compares with the sidecars the build just wrote.

**Device-test keys.** The keys keep their byte inputs: a built object is a function of the sources and pins (reproducible since #1214), so the
sources and pins in the key already name its bytes. The sidecars move from "committed outputs" to "ignored outputs" of `build-objects`
(restored from the Nx cache like the objects). `object-state.mjs` guards the objects instead of the sidecars. To prove it: before and after,
`mise run test:ledger` and `--diff`, and `trace_compare.mjs` on one DT2 and one DN2 device target (no new device run beyond that).

**Offline.** With the objects in `out/cache/objects/<hash>/` and the index of the merge-base cached beside them, everything works. Missing
cache and no network: fail loudly with the missing key, as today.

**Failure modes (all loud).**

- Index of the merge-base missing (publish in flight or failed): fail naming the commit; hint: wait for `objects-publish` or build locally.
- Computed hash differs from the index although the sources are unchanged: report both hashes. It means a non-reproducible build or a
  pin change.
- Object in the index but not in the store: fail naming the object and hash.
- A sidecar still tracked by git after migration: a lint fails (`git ls-files` over the glob must be empty).
- Merge group build fails: the PR leaves the queue with the module name in the error block.

## 5. Migration

1. PR 1 (one PR; tools and CI together): `.gitignore` the sidecars, `git rm --cached` all 75, remove the `merge=generated-object` lines
   and the driver setup in `worktree-setup.sh`. Add the index to publish, the index reader to `objstore.rs`, change `objects`,
   `objects-build`, `objects-publish`, `check-objects-published.mjs`, `object-state.mjs`, `tracked-objects.mjs`, `explain.mjs`,
   `gate-context.mjs`, `byte-manifest.mjs`. Update LAYOUT.md "The objects store", TESTING.md (Nx cache, objects-check) and
   `ci-integration.md`.
2. Seed: publish the index of the commit before PR 1 from `main` (one manual run of `objects-publish`), so the first merge-base after the
   migration has an index.
3. Other sessions: a notice and a script, `tools/devtools/drop-sidecars.sh`. It takes a branch, resets every sidecar path to the merge-base,
   and runs `git rm --cached` on the rest. In-flight PRs that changed sidecars: merge main (the driver resolves what it can), run the script, push;
   CI rebuilds. #1304, #1220 and #1313 are the first to do it, right after PR 1 merges.
4. Drop the local config key from the lanes (`git config --unset merge.generated-object.driver`), no other cleanup.

Estimate: one lane, about one day plus one `test:integration` and the ledger diff; the merge gate runs the device targets the selection prints.

## 6. The interim

Until PR 1 lands: merge main and push right before queueing, so the queue sees a clean merge. Rebuild only the sidecars the merge changed.

The rule that a main merge whose new commits only touch sidecars needs no integration rerun is **not written down in the repo** (I found no
"waive" text in AGENTS.md, TESTING.md, LANES.md or `tools/nx/README.md`). It exists only in agent memory ("byte manifest only waives device
runs"; the integration rerun is still demanded after a main merge). Em should say whether to write it, one line in TESTING.md "Test levels",
with the condition "`byte-manifest.mjs` shows the objects unchanged".

## 7. Decisions (Em, 2026-12-22)

1. Option (a): the sidecars are no longer committed.
2. One index per main commit (module → key), read at the merge base; no single "latest" index.
3. Only main publishes the index, after the merge; the merge group does not (its builds can be dropped).
4. No interim waiver rule is written: it becomes moot once this lands; stuck PRs merge main and push just before queueing.
5. The committed pluck-dsp fixture object stays (a deliberate fixture).

## 8. As built

- The index is `objects/index/<commit>.json` (object path to `source_sha256`, `cflags`, `object_blob`); the one reader is
  `packages/patchkit-object/src/objstore/index.rs` (`pick`: the commit's own index, else the nearest older one when no file that can change an
  object differs since, else a loud failure). Every main commit gets one: `objects-publish` (built) or `objects-index` (a copy, when `patchkit
  objects plan` says an older index stands).
- A builder that computes the key asks the store for that exact build (`adopt_computed`); only a reader without a computed key uses the index
  of the merge base, and refuses a tree whose sources changed since (the plan's "stale for the index" rule).
- Deviation: the three fixture sidecars under `tests/fixtures/modules/` stay tracked. No CI job builds them, so no index could name them, and
  they never had the merge driver (`.gitattributes` covered `runtime/` and `services/` only).
  Later correction: a sidecar in git goes stale, and the gate then fails when a run rewrites it. Only `storage-fault-proof` keeps its sidecar
  (patchkit's objects-store tests fetch its object by it); the other two are ignored like the core sidecars.
- The object-gated selection takes "changed object" from the built bytes against the index's `object_blob`, not from a changed sidecar.
- `tools/devtools/drop-sidecars.sh` is the fix-up for in-flight branches (LAYOUT.md "The objects store", LANES.md).
