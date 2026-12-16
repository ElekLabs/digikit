# Test impact analysis for device rechecks

Status: proposal (2026-12-16). The decisions below are agreed with Em; the build order is not started. Open questions are at the end.

## Background

- A full gate (`mise run test:all`) runs every selected device test. After main moves, [the overlap rule](../TESTING.md) says whether a
  PR must re-prove, and it names projects, not tests. A re-proof then reruns all device tasks of the overlapping projects, though most
  of them cannot reach the lines that main changed.
- Since the coverage map ([TESTING](../TESTING.md) "Coverage map") every full gate writes `out/coverage-map/<device>/<test id>.json`:
  `{test, device, commit, files: {path: {sha256, lines}}}`. It records which source files and lines each device test ran. That is
  the input test impact analysis (TIA) needs. Nothing reads it yet except the coverage report.
- Related plans: [merge workflow](merge-workflow.md) (overlap rule, queue), [CI integration](ci-integration.md).

## Evidence: the #1202 what-if

Replaying the changed files of #1202 against the maps of its gate (corrected after the earlier run read stale maps):

| Measure | Value |
| --- | --- |
| Maps | 203 |
| Tests that ran a changed line | 21 |
| Tests that touched a changed file | 85 |
| Changed files mapped | 26 of 104 |
| Changed lines executed | 136 of 589 |
| Maps incomplete | 16 |

The other changed files are host-side (unit tests, host C tests, build scripts, generated SDK glue) that no device test executes. So for this
PR, file level selects 85 of 203 tests (42 %) and line level 21 (10 %). The unmapped files must not select zero tests: they select wide
(see "Safe default").

## Decisions (agreed)

- **File level by default.** A device test is selected for a recheck when its map covers any file the change touches, at the change's
  base: the map entry's `sha256` equals the hash of the base version of that file.
- **The basic device check always runs** on a narrowed recheck.
- **Anything the map cannot vouch for selects wide**: an unmapped file, a hash mismatch (stale map), a new file, and changes to headers,
  data, generated tables, ports or device data, or boot-only code (the snapshot skips it, so no map records it).
- **Renames** follow git rename detection (the old path's tests are selected); **deletions** use the old side of the diff.
- **Line level comes later**, only after a shadow comparison on real PRs (compute both, act on file level) shows it never misses what a
  full gate catches.
- **Each PR's first gate stays full** and refreshes the map. TIA applies to rechecks only.
- **Contracts cover seams that device tests do not reach** (the canvas contract pilot). TIA and contracts stack; neither replaces the other.
- **The coverage HTML report gains a per-line "which tests run this line" view**, built from the same map files (one owner).

## Design

Idiomatic Nx: no new rules in the custom selection layer (`tools/nx/test-subset.mjs`, `device-test-keys.mjs`).

### Where selection plugs in

- A **recheck mode** of the gate, `node tools/nx/gate.mjs --tier merge --recheck <gated sha>`. It takes the same device target list that
  `test-subset` selects today and passes it through one filter, `selectByMap(changedFiles, maps)`, that returns the subset of those targets.
  The filter only narrows: it never adds a target the project selection did not pick, so wide selection stays the failure mode.
- The Nx command is unchanged (`nx run-many -t <targets>`), so task keys, cache hits and `--explain` work as they do today. A narrowed
  recheck is a smaller target list, not a new runner.
- The mode prints, per skipped target, why (`map covers none of the changed files`), and per selected target, the file that selected it.

### How it composes with overlap

- `overlap.mjs` answers whether to re-prove (shared interfaces touched, same project changed on both sides). It stays the first gate.
- TIA answers which tests, only when overlap says re-prove. The changed set is the diff from the gated head to the merged head
  (what main added, plus the branch's own changes since the gate), taken with `git diff -M --name-status`.
- A shared-interface hit that is data or a header selects wide (see decisions); TIA never narrows below overlap's verdict.

### The map: storage and staleness

- Maps live under `out/coverage-map/` only, written by the first full gate, never committed, never shared between lanes except through
  the lane's own run directory (the Nx cache is per worktree, so the map is too).
- Staleness is per file: the map entry holds the content hash of the file when the test ran. At recheck, TIA hashes each changed file at
  the base side (`git show <gated sha>:path`). Equal: the map is valid for it. Different: the map is stale for that file and the test set
  of the whole project (all tests that mapped the project's files) is selected.
- A test with no map, or a map whose `commit` is not an ancestor of the gated head, selects as wide.
- The map holds lines but selection reads only the file list; line data is for the later step and the report.

### The HTML drill-down

- `coverage_map.ts` stays the one writer of the files. `coverage_html.ts` reads the same files and, for each source line, lists the tests
  whose `lines` contain it, next to the existing hit counts. A click on a line shows the tests and the command to rerun one.
- The same reader (a small `coverage-map` module under `tools/devtools/coverage/`) serves `selectByMap`, so the report and the gate
  cannot disagree on what a map says.

## Safe default

Selection is wide unless the map proves a test cannot reach the change. The proof is positive: every changed file is mapped, its hash
matches, and no changed path is in the always-wide classes. One failed condition widens that change, not the whole PR; the rest still narrows.

## Build order

| Step | What | Size |
| --- | --- | --- |
| 1 | `coverage-map` reader module (load, validate, hash check, file-to-tests index) | 1 day |
| 2 | Shadow mode: `selectByMap` computed beside every recheck, printed and logged, not acted on | 1 day |
| 3 | Recheck mode of the gate acts on file level, basic check always, always-wide classes | 1 to 2 days |
| 4 | HTML per-line "which tests run this line" view on the reader | 1 day |
| 5 | Line-level selection, enabled by a flag, after the shadow comparison clears it | 1 day plus data |
| 6 | Contract seams beyond the canvas pilot, as seams appear (separate plans) | not in this plan |

Steps 1 to 3 give the payoff. Steps 4 and 5 are independent of each other.

## Proof for each step

Past merges are the test set. For N recent merged PRs with a recorded full gate and a later recheck:

- **Steps 1 and 2:** the reader indexes every map of a full gate; the shadow output for each PR lists the tests TIA would run. Compare to
  the tests the full gate reported red (none) and to the tests a past recheck reran. A miss is a test that failed in a later full gate on
  a change TIA's file level did not select. Target: zero misses over the replay.
- **Step 3:** replay main moving under about ten merged PRs; compare TIA's selection with what the rechecks ran. Record selected over
  full count and the minutes saved (median past durations from `--explain`). Then one live PR rechecks narrowed, and its merge head
  runs the full gate once as a control in the first week.
- **Step 4:** the report for a gate's maps, spot checks of five lines against the raw per-case files.
- **Step 5:** line level over file level in the shadow log across the same replay; enable only when line level misses nothing a file-level
  or full gate catches, and name the saving.

## Risks

- **Map completeness.** 16 of 203 maps in #1202 were incomplete, and most changed files were unmapped host-side files. An incomplete map
  hides a reach, so incomplete selects wide; the gate must report the count of incomplete maps each run.
- **Peer layout of Syntakt unverified.** The ST peer's code layout (what the ranges cover, which image the lines resolve against) is
  not proven; ST maps stay out of TIA, and ST rechecks select wide, until a peer map is checked against image bytes.
- **Load-dependent behaviour is not coverage.** A test that fails from timing, ordering or shared state does not show it as a line run.
  TIA cannot select on it; the first full gate and the control run are the guard, and a flaky test is fixed, not retried.
- **Boot-only code** is skipped by the snapshot, so maps never show it. Always-wide.
- **Shared data (ports, device data, generated tables)** change behaviour without a code line; always-wide.
- **Map drift.** A map older than a few merges of its project is mostly valid by hash but misses new call paths from added code; the
  hash rule covers changed files, not files that start calling them. New files select wide, and a refresh per first gate bounds this.

## Open questions for Em

- Are the always-wide classes right, or do generated tables with a stable generator (SDK glue) narrow by their generator's tests?
- Should the shadow comparison run on every recheck from step 2, or only on a sample of PRs, given the extra seconds per recheck?
- Is a control full gate on the first narrowed merges the right guard, or one control per week?
