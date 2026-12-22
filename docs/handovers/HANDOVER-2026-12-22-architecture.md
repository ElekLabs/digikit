# Handover: extensible architecture, 2026-12-22

Plan: [extensible architecture](../plans/extensible-architecture.md), section 7 "Where it stands". Rules agreed with Em on the way are in the plan and the designs; this file is what a session needs to continue.

## Lanes (under /Users/em/src/digi/lanes)

| Lane | What | Next |
| --- | --- | --- |
| arch-services | fx, lfo, project restructured, the standard service suite; main merged at fea0213595; all host checks and test-assembly green | after #1377 is on main: merge main, build both trees, `mise run test:plan`, list and estimate to Em, one device run, one review of the whole diff, then the PR (Em decides one or several) |
| arch-start-check | this plan, designs, findings 229 and 230 | docs PR |
| arch-probe-declaration, arch-probe-store | prototypes with uncommitted work | keep for 3d and 3e |

Merged and removable: arch-fx, arch-lfo, arch-project, arch-service-standard (all in arch-services), arch-same-code-same-file (#1373), arch-object-origin (#1378), arch-fini-offset (#1379), arch-lean-tests (#1362), arch-visible-failures (#1353).

## Open PRs and sessions

- #1378 and #1379 in the merge queue (Em's OK given). Then tell "Agent orchestration and implementation review": its #1377 and #1370 follow.
- That session also adds test-assembly to the merge check and will move device-test records out of project.json after the lean tests.
- "Emulator DSP mode defaults and agent sessions" prepares three emulator fixes (most of a day); do not wait for them.

## How to work here

- A design and Em's OK before any code (memory `show-design-first`). Briefs name the lane, the checks and what must not change.
- A reviewer that did not write the code at each milestone and before each PR; fixes that change behaviour are reviewed again.
- Rust tests run under nextest as the gate does; plain cargo test shares statics and flakes.
- Before a merge: `mise run test:all` (or the agreed static proof), plus `pnpm nx:pilot run-many -t test-assembly -p core/runtime`, which the merge check skips today.
- After merging main into a lane with rebuilt objects: `pnpm nx:pilot run patchkit:cli`, `dist/patchkit/patchkit --root . build --tree runtime` and `--tree services`, commit the sidecars.
- Disk: emulator tests refuse below 5 GB free; clear the dist of merged lanes.
- Every PR updates this plan.
