# Integration tests in CI

Status: parked (2026-12-16). Nothing here is built yet. Pick it up from "Order".

## Why

CI runs unit, host and lint checks today; `test:integration` runs only on developers' machines. Several main breaks in one week were
integration-level and reached main because CI could not see them: stale boot-effects goldens, stale object sidecars, assembly-test
failures after a main merge. Running integration in CI would catch them on the pull request.

Integration tests use real built artifacts across a seam and never firmware ([testing](../TESTING.md) "Test levels"), so CI may run
them. Until #1214, CI could not build the artifacts: the module and fixture objects need the m68k GCC, the Rust runtime and services
need the pinned nightly with the GCC back end, and the packed images come from those. The toolchain image `ghcr.io/eleklabs/digikit-toolchain`
that #1214 added for the object publish holds exactly those compilers, so a CI job running inside it can build what integration needs.
Device tests stay local: they need the stock firmware, which CI must never hold.

## What each integration test needs

Declared in the Nx task graph: each integration target's `inputs` and `dependsOn` name the crates, objects and build outputs it uses
(`pnpm nx show project <name> --json`, `pnpm nx graph`). A CI run of the affected integration targets builds only their dependencies.

Known gaps: some targets read things they do not declare (the device tests spawning the `wb` CLI, fixed in #1203; `core/runtime:test-assembly`
reading service objects, suspected). A report of every integration target's declared needs, checked against what it reads, finds the rest.

Not yet checked: whether any integration target needs something the image lacks, such as the generated SHARC core library.

## Caching

1. Core objects: done. CI builds and publishes them to the `objects` branch (#1214); integration tests fetch them (`fetch-objects`)
   instead of rebuilding.
2. Rust crates: kache supports OCI remotes, so CI could share compiled crates through the container registry, with developers' machines
   too. The simpler alternative is the standard GitHub Rust cache action.
3. Nx task results: a remote Nx cache shared by CI runs replays an integration task whose inputs did not change. The switch exists
   (`DIGI_NX_REMOTE`); CI sets it to `0` today. Most pull requests touch few integration targets, so this is the largest saving.

## Cost

Unmeasured. Locally (16 cores) an affected integration run took 8 to 33 minutes this week, cached to cold. A standard runner has 4 cores
and CI starts cold today, so a guess is 15 to 60 minutes per pull request, over an hour for a runtime change; with the caches above, a few
minutes for most.

## Order

1. One measurement run of the full integration suite in CI inside the toolchain image, on main: the real time, and which targets cannot
   run there.
2. The declared-needs report; fix undeclared inputs.
3. The remote caches: Nx results first, then Rust crates.
4. Decide the trigger: every pull request, or only those whose affected set includes integration targets.
