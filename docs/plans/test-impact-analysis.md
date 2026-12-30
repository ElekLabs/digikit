# Test impact analysis for device rechecks

Status (2026-12-30, Em): kept, but it runs only by a mise command, never by itself: `mise run tia:record` records the map and `mise run tia:explain` judges a change; no gate records coverage or computes the shadow. Step 2 (shadow decision) built 2026-12-17; steps 3 to 5 not started. Decisions below are agreed with Em; his answers to the open questions are at the end.

## Background

- A full gate (`mise run test:all`) runs every selected device test. After main moves, [the overlap rule](../TESTING.md) says whether a
  PR must re-prove, and it names projects, not tests. A re-proof then reruns all device tasks of the overlapping projects, though most
  of them cannot reach the lines that main changed.
- Since the coverage map ([TESTING](../TESTING.md) "Coverage map") a recording gate (`mise run tia:record`) writes `out/coverage-map/<device>/<test id>.json`:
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
- **Type-only changes do not count (2026-12-17).** A changed `.ts`/`.tsx` file whose type-stripped JS is identical (Node's strip-only transform, `module.stripTypeScriptTypes`, with whitespace and comments normalised) is not a changed file for device selection. An enum or namespace the strip refuses counts as changed. Unit and type tasks are unaffected.
- **A test marked `incomplete` in the map is always selected**: it cannot be judged.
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

- The gate's `--explain` cache lines answer whether to re-prove: a selected device task whose Nx key changed reruns ([reprove by inputs](reprove-by-inputs.md); `overlap.mjs` and its shared-interface list are gone). They stay the first gate.
- TIA answers which tests, only when the cache lines say re-prove. The changed set is the diff from the gated head to the merged head
  (what main added, plus the branch's own changes since the gate), taken with `git diff -M --name-status`.
- A shared-interface hit that is data or a header selects wide (see decisions); TIA never narrows below the key rule's verdict.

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
| 1 | Map reader and the decision (`tools/nx/tia/`: `map-files.ts`, `select.ts`, `diff-parse.ts`, `type-strip.ts`, `wide-class.ts`) | built |
| 2 | Shadow mode: the decision, not acted on, computed only by `mise run tia:explain`; the gate neither computes nor records it (2026-12-30) | built; see [TESTING](../TESTING.md) "Test impact analysis" |
| 3 | Recheck mode of the gate acts on file level, basic check always, always-wide classes | 1 to 2 days |
| 4 | HTML per-line "which tests run this line" view on the reader | 1 day |
| 5 | Line-level selection, enabled by a flag, after the shadow comparison clears it | 1 day plus data |
| 6 | Contract seams beyond the canvas pilot, as seams appear (separate plans) | not in this plan |

Steps 1 to 3 give the payoff. Steps 4 and 5 are independent of each other.

## Later, not in phase 1

- **Host coverage of test helper files** (`packages/test-support`, harness imports): a changed helper is in no map today, so it keeps every device run that imports it (the `unmapped` reason). Host coverage would let the map judge it.
- **Splitting the device-file select-wide rule per table**: a changed `devices/*.toml` or port file selects wide as a whole; per-table reach would narrow it.
- The shadow diff of a PR's first gate is not computed (no map yet in a new lane); the map is per lane (`out/coverage-map/<lane>`) because `out/` is shared and a map names its commit.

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

## Answers to the open questions (Em, 2026-12-16)

1. **Always-wide classes:** keep them (headers, data, generated tables, ports and device data, boot code).
2. **Shadow mode** runs on every recheck.
3. **No scheduled full run** on Em's machine. The safety net is a full device run on the first few narrowed merges and at milestones.

## Findings from the shadow samples (2026-12-17)

- **[D] The map reaches runs the project selection does not.** An edit to `services/fx/src/fxpage/tick.rs` line 14: Nx selects 30 device runs, and the map (the 04b4aef1b5 gate, `tick.rs` unchanged since) adds 7 whose entries ran that line: `machines-glyph-tests:glyph-set`, `digikit/shot:shot-dsp-link`, `runtime-capacity-tests:capacity` and `commit`, `digikit/debug:debug-dsp-stats`, `runtime-reload-tests:reload-fx`, `runtime-diag-tests:fault-trace` (dt2). They boot an image with the fx service loaded, so its tick runs in them, but their projects do not depend on `services/fx`. The graph under-selects what runs the code; whether those runs are worth running is a policy question (the shadow record lists them as `add`). Nx selection is unchanged here.
- **[D] A change to a committed-object source selects nothing in Nx** (`canvas_fw.c`: "feeds only committed objects, unchanged"), so the gate used to print no tia line either. It now prints the line for an empty selection too, because the map may name runs the selection misses.
- **[C] Modules with no line table** were dropped from the map without a mark; `coverage_map.ts` now marks the tests that ran them `incomplete`.

## Open questions

- A changed file no map names (host code, build files, helpers) keeps the device runs the selection picked for it, and narrows the rest (the plan's "safe default": one failed condition widens that change, not the whole PR). Em's answer "unmapped files select wide" may mean the whole selection; the shadow record shows how many runs each reading would skip.
