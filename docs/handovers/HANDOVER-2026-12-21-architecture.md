# Handover: extensible architecture, 2026-12-21

The plan is [extensible-architecture](../plans/extensible-architecture.md); "Where it stands" in section 7 is the short version. This page is for whoever picks the work up.

## How Em wants it done

- **Architecture before features.** A design for each piece is shown first, with the owners, the files before and after and real code. No code changes before the OK.
- Plain words and a worked example. Simple rules: an effect loads on its route or not at all. Work is safe to repeat.
- Host tests first, one shared device run, GitHub for the general checks (the test job took 14 minutes; the local queue takes hours).
- Nothing is merged without Em's OK. Other sessions are told before a shared change.

## Lanes

All under `~/src/digi/lanes`. Commits are local unless noted. Each restructure lane is based on `lane/arch-visible-failures` as it was BEFORE `copy_text` was taken out of that PR.

| Lane | What | State |
| --- | --- | --- |
| `arch-visible-failures` | PR 2a, #1353 (branch `fix/visible-failures`) | five DN2 device tests passed at 39f4e167e1; merged main and took out `copy_text` since; `mise run test:all` queued, 32 device runs. Then: mark ready, quote the selected and skipped lines, ask Em to merge |
| `arch-fx` | 3a | steps 1 to 3 done and checked; steps 4 to 7 (owners, one load path, planner) running |
| `arch-lfo` | 3f, the whole design | running |
| `arch-project` | 3g | step 1 done (safety tests, moves); step 2 (one root, browser apart, finding 228) running |
| `arch-service-standard` | T1 | running; also fixes a missing lock in the shared suite that made fx contract tests fail in about half the runs |
| `arch-same-code-same-file` | T2, from `origin/main` | running. HOLD the merge: it re-keys every device test once |
| `arch-plan-order` | this plan and the four designs | docs PR |
| `arch-probe-declaration`, `arch-probe-store` | prototypes of probes 1 and 2, uncommitted | keep until 3d and 3e |

## Next

1. Check each lane's report: read the diff, rerun its host tests, look at moved-lines, objdiff, size and loop counts. Then a reviewer on each whole diff.
2. When PR 2a is merged: merge `origin/main` into the three restructure lanes. `copy_text` is then missing in `services/rows` and has to come back with 3a or 3b.
3. `lfo` adopts the standard suite first, then `fx` and `project`.
4. One device run for `fx`, `lfo` and `project` together, with Em's OK and an estimate. Then one PR each.
5. T3 when the `lfo` lane is free: effect tests first, then the nine general ones. Confirm each test before changing it.
6. Designs to write for Em: 3b `machines` (after #1220), 3h `samples` and `sequencer`, 3i the start check, 2b settings when it starts.

## Agreed with the shortcuts session

It confirmed with Em that the shared binding list in the system package owns the user's key changes. It builds that list and `dk_module_bindings` (its milestone b, section 9 of `docs/plans/shortcuts.md`, branch `docs/shortcuts-manager`), after its page scopes (part D) merge and after PR 2b from here. The calls: `bindings_revision`, `bindings(kind, from, out)`, `action(target, out)`, `fire(target, index, down)`; a row is `{ source: [u8; 4], target, owner: ModuleOwner, layer }`. Tell it before PR 2b starts.

## Watch

- The files of `sequencer`, `shortcuts` and `mantra` belong to other sessions now. #1220 holds `machines`, and also changes `packages/patchkit-gen/src/devgen.rs`, as 3a does.
- Finding numbers 220 to 225 are used in other lanes. 226 and 227 are on main, 228 is being written.
- A project write of a setting also updates the card's copy. Bindings need a write to the project alone (PR 2b).
- `machines` objects before and after a move: `patchkit objdiff` says whether the code is identical.

## Open for Em

- Merge of PR 2a once its check passes, and the hardware check of #1220, which blocks the most.
- What to keep of #1058, before 3d.
