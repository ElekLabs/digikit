# Loading, unloading and memory: review (2026-12-28)

Static review of main with #1594, by an agent that wrote none of it; the freed-too-early fault (6) was read again by a second reader. Nothing was run. The design that follows from it is in [the plan](../plans/extensible-architecture.md), 4.6 "One owner for leaving".

## Verdict

Sound core with one structural gap that will keep producing faults. No rewrite is needed; two structural steps and two small ones close it.

Nothing was run. [V] = read in code, [I] = inferred. Search was not available, so "no test pins X" means not found by reading.

Prefixes: `L/` = `runtime/core/lifecycle/src/`, `P/` = `runtime/core/src/rs/src/package/`, `A/` = `runtime/core/`.

## 1. Model as built

```text
Manager (L/state.rs:7, L/manager/progress.rs):
 Absent>Placed>Linked>Started>Claimed>Installed>Activated>(Attaching)>Active
 Active>[Detaching]>vacate>deactivate>release>[RestorePending]>stop>[Retiring]>unbind>free>Absent
 [ ] can wait; one pending take-down, every other operation refused meanwhile
Behind seams typed as unable to wait (stop -> (), free -> ()):
 Session  stop_busy, retained, kept               P/lifecycle/session.rs:57-61
 Loader   torn bits TICK/DRAIN/FINI/UNDO, records.used, processor job   P/loader/release.rs:8-73
 Rt       DspDown None/Waiting/Abandoned; ReloadState Idle/Called/Retained/Restoring/Down
 Job      step, sweeping, torn, open       ReloadQueue  pending, tries
```

The real machine is the product of these. The model tests cover only the first block: the fake `free` cannot answer busy (`L/fake/package_memory.rs:22`), and `stop` has no return value (`L/package/code.rs:71`) [V]. That is why reviews and tests passed.

| Fact | Lives in |
|---|---|
| Package is up | Manager `live` + `Progress`; `records.used` (`Job::accept`, `ReloadQueue` `P/settings_reload.rs:239`); `provs[]`; boot rows |
| Memory still held | Session `retained`, `stop_busy`, `kept`; Loader `torn`; `records.used`; `report.retained` (means `kept`; `P/lifecycle/rt.rs:692` reads `retained`) |
| A take-down waits | `pending_take_down` + `Progress.pending` (`L/manager/bring_up.rs:135`); `Rt.dsp_down`; `ReloadState::Restoring`; `PendingWatch`; `Job.step` |
| Reload in progress | Job; ReloadState; PHASE word; `ReloadQueue.queued`; CarriedState |
| DSP down | `Rt.dsp_down`; `PH_RETAINED`; processor job; `Session.dsp_wanted` |

## 2. Resources

| Resource | Released | Guaranteed by |
|---|---|---|
| Hooks, slots | `installer.restore` under the task-park gate | construction |
| Table rows, ledger claims | `vacate`/`sweep`, `release_resources` | construction |
| Registrations, jobs | `drop_registrations` by address range, `retire_jobs` (`P/loader/unload.rs:57-75`) | construction |
| Arena block | inside `stop` (`P/loader/release.rs:65`, `:84`) | caller order |
| DSP range, processor | `release_record`, asynchronous | Rt and Job remembering |
| Stock firmware writing into service memory | `can_stop`/`can_detach` | convention, default "yes" (`A/abi/src/provider/contract.rs:30-44`) |

- **New fault found (6):** the block is freed in `stop` (`L/manager/take_down.rs:236`) before the rows' grace is asked (`L/manager/free_when_idle.rs:33`). `retain` only sets a flag (`P/lifecycle/package_memory.rs:31`), and `package_free` is a no-op once `used == 0` (`P/loader/package.rs:748`). Decision H of `extensibility.md` is not held [V].
- **Load failure:** one unwind through the take-down from the state reached (`L/manager/bring_up.rs:258-271`), fault-injected at every step. This is good.
- **Unload/reload failure:** a busy restore is resumable. A busy stop or free is not: the manager forgets the package (`L/manager/free_when_idle.rs:51-52`) while Session still holds it. That is fault 2.

## 3. Quiescence

There are six mechanisms: the task-park gate (hook sites), UI-pass grace (rows), two DSP blocks (`P/loader/quiesce.rs:7`), an in-flight count (commands), cancel-and-join (jobs), and polls (`can_stop`, `menus_held`, `dsp::quiesce`). The first five are legitimate, one per reader class.

The fitting pattern is kernel-module unload with RCU: states LIVE/GOING, unpublish, grace, reclaim, and an exit that cannot fail. We have that shape for rows and entries. We break it in three places:
- `release_record` answers busy after the point of no return;
- reclaim precedes the grace;
- there is no user count, so `can_stop` is polled instead.

## 4. Retry loops

1. `Manager::step` attaches: `L/manager/attach.rs:36-64`; 6000 passes; closure goes down.
2. `Manager::step` own take-down: `attach.rs:27`; unbounded.
3. `Rt::dsp_step` retry: `rt.rs:860`; `GUARD_TICKS`, then `Abandoned` and a silent retry forever.
4. `reload_closure` while waiting: `P/lifecycle/reload.rs:159-174`; bounded by the Job.
5. `retry_retained`: `rt.rs:514`, `:544`, `:892`, `reload.rs:104`; runs only when a job runs.
6. Job waits: `P/reload/job.rs:342`, `:383`, `:450`, `:480`, `:504`, `:518`; 1800 passes; abort or silent give-up.
7. ReloadQueue: `P/settings_reload.rs:192-201`; three tries, then dropped. Fault 5 is still in this lane.
8. Table `Wait` to `Stuck`: kept until restart.
9. Processor `Retired` re-emitted: `rt.rs:889-902`.

Nine loops, five bounds, five outcomes. Yes: one "leaving" state, owned by the manager and driven by `step()`.

## 5. Foot guns

- `can_stop`/`can_detach` default to "yes"; forgetting gives faults 1 and 4. The suite has no in-flight-work case (`A/service-suite/src/service_cases.rs:1-9`), though plan 4.6 names it.
- `dk_svc_stop` discards `Owner::stop`'s refusal (`A/svc-rt/src/service.rs:189-193`, `A/svc-rt/src/owner.rs:196`); the stop is skipped silently and the memory is then freed [V code, I effect].
- `Rt::unload` answers `E_BUSY` for both "nothing changed" (`rt.rs:504`) and "down, memory held" (`rt.rs:516`). The Job trusts a comment (`job.rs:481`) and gives the tick back.
- `retained`, `kept` and `report.retained` name two different facts.
- `contract.rs:46` says stop precedes restore; the manager restores first (`take_down.rs:221-236`).
- A service held after boot is retried only when a job sweeps [I].

## 6. Changes, in order

- **S1, the manager owns leaving.**
  - What: `stop` and `free` answer `Step`; add state `Stopping`; split `release_record` so the block is freed in `free`, after `quiet`; delete `stop_busy`, `retained`, `retry_retained` and `ReloadState::Retained`.
  - Makes impossible: faults 2 and 6, and the double `E_BUSY`.
  - Files: `L/package/{code,memory}.rs`, `L/manager/{take_down,free_when_idle}.rs`, `L/state.rs`, `L/fake/`, `P/lifecycle/{session,package_code,package_memory,rt,reload,reload_state}.rs`, `P/loader/{release,package}.rs`.
  - Size: card only, about -128 B bss, code about neutral [I, measure].
  - Risk: medium.
  - Proof: fakes answer Pending k times at detach, restore, stop, quiet and free. A model test runs every step × k∈{0,1,2} × an interleaved load/unload/reload, with invariants "absent holds nothing", "free is last and after quiet", "`step()` alone ends it". One assembly test with a job running at stop.
- **S2, `step()` is the only driver.**
  - What: Rt and Job read its report; delete `by_manager`, DspDown tries/`Abandoned`, the `is_waiting` guard, and the settle dedupe.
  - Makes impossible: fault 3's class and two drivers of one take-down.
  - Files: `L/manager/attach.rs`, `rt.rs`, `reload.rs`, `job.rs`.
  - Size: negative [I]. Risk: medium.
- **S3, ReloadQueue waits on a condition.**
  - What: refusals are classed wait or final; no try count for wait.
  - Makes impossible: fault 5.
  - Files: `settings_reload.rs` only. Unit tests.
- **S4, in-flight work cannot be forgotten.**
  - What: the suite's Recipe gets a required answer with no default, plus a case "after detach nothing writes; busy ends in N ticks".
  - Catches: faults 1 and 4. 0 B on the device.
- **S5, lint:** no raw `1 << rec`.

Do not change: graph, ledger, the seam split, the single unwind, the installer gate, the table grace, the `Owner` gate, range-based `drop_registrations`, one take-down at a time, the Job as sequencer.

## Order and conflicts

- Order: #1594, then S1, then S2. S3 and S4 can land any time.
- S1 deletes what #1594 adds.
- S2 collides with the DSP loader rework #1043.
- A lease API (below) needs an `SVC_ABI` bump; batch it with the next one.

## Needs Em

1. **Core-owned lease count** replacing the `can_stop` poll (a contract change). Recommend: after S4, and only if S4 proves insufficient.
2. **Deferred reload:** wait indefinitely, or drop with a notice. Recommend: wait, and drop only on final codes.
3. **Stuck leaving:** today it retries silently and every later operation is refused. Recommend: mark the package kept and show "restart needed" after a bound.
4. **`fini` returning a status,** so a refused stop is visible (ABI).

## What would change this

- A test that pins the block as held during `Retiring` removes fault 6, but not S1.
- S1 measuring above 1 KB goes to Em.
