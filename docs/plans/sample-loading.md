# Sample loading (design plan, revised 2026-12-21 after architect review)

Status: design agreed by Em on 2026-12-21, no code yet; phase 0 (probes) comes first. It replaces the plan of 2026-12-15, whose "all devices stall the UI" and "14 s measured" claims the research corrected (section 1). Decisions of 2026-12-21 are marked **Em**. Em's four decisions are in section 16; everything else open is an engineering note (section 17) or a probe (section 0a).

Marks: **[V]** verified here, **[D]** measured or read once, **[O]** open, **[C]** corrects an earlier claim. Code facts come from `origin/feat/st-second-page` (`services/samples`, `runtime/platform/sample-pool`, `runtime/core/sdk/src/sample_tracks.rs`, `sdk/src/sample/picker.c`, `runtime/platform/peer-audio/src/peer/pool_body.h`) and the research note of the same day; stock facts come from findings 80, 106, 109, 142, 196, 198. No new image byte was needed, so none is marked [V].

## 0. Goal

Samples load in the background, in the order the user cares about, never past the device's sample memory, and the waveform and state of every entry are visible from the moment the file header is known. A load that cannot start or fails keeps what plays now, except where a device cannot (section 4.2, stated plainly). PR 1 does this without unloading anything. PR 2 is an outline (section 8). Later items are in section 15.

### 0a. Phase 0: probes before PR 1

Four short measurements decide numbers and options the design uses. None changes product code; each is a probe in a lane and a finding.

| Probe | Question | Done when |
| --- | --- | --- |
| P1 Syntakt UI pass | How long is a UI pass while an 80 s sample loads, on the code as it is now (baseline for section 13) | pass time p50, p99 and max over the load, from emulated time, written to a finding |
| P2 SMP words | Can the service read every track's SMP word, not only the selected track's (finding 119 reads the selected track's Sound words) | the read path per device, or "not possible" |
| P3 DT2 gap reuse | After a record in the middle of the append log is released, does the stock allocator reuse the gap (section 8) | one emulator run: load A, B, C; release B; load D that fits B's gap; read the highest record end before and after. If it does not move, the gap is reused; if it moves, it is not |
| P4 DT2 stock finished | Is there an event for "ReloadAllSamples finished" (4.6)? Time-boxed to one day | an event named, or "none found" and PR 1 ships with the FIFO order |

## 1. Facts that shape the design

| Fact | Mark | Consequence |
| --- | --- | --- |
| Only Syntakt reads the card in the UI task (32 chunks of 224 frames per UI pass). DT2 and DN2 already load in the stock SampleLoader worker; the UI task only posts and delivers | D, C | The I/O move is a Syntakt change. DT2 and DN2 need ordering, memory checks and the header-first waveform |
| Syntakt load is step-driven (Clear, Reserve, Write..., Publish) and a step can stop at a chunk boundary | D | Stopping between steps is cheap on Syntakt, but PR 1 does not pause (6.3) |
| DT2: one stock-loader call per load, not interruptible; a started job cannot be cancelled, a queued one can (`dkpool_cancel`). DN2: one transfer at a time, 64 KiB reads, pages sent over LP0 | D | On DT2 and DN2 the order only decides what starts next |
| The waveform reads the card file on all three devices, never the loaded PCM, yet it is gated on READY (`table.rs` `window_entry`, `peak_info`, `info`; DT2 `dkpool_window_step` calls `dkpool_check`) | D | Header-first needs one new entry state and a window path that does not need a loaded handle |
| Restore at boot or project load selects all 16 `pool.N` keys in index order, eagerly (`picker.c`); a pick jumps ahead only between jobs (Syntakt: newest epoch first) | D | There is no notion of priority yet |
| Memory: DT2 400 MiB stock pool shared with stock samples, an append log (frees mid-log are not reused: gap reuse is probe P3), 16 adapter slots of all modules; DN2 255.5 MiB own DDR, pages, first fit; Syntakt 64.9 MB peer heap, mono, 64 extents | D (DN2 extent and Syntakt bounds not read back on hardware: O) | Room is a per-device fact, answered by `Backing` (section 5) |
| **[C]** The loss of the old sample on a replacement is on all three devices, not only Syntakt. Syntakt: the load's Clear and Reserve release the old extent before the new one is placed (`pool_body.h` reserve path: `pool_release`, `pool_free`, then `pool_place`; a failed place leaves the entry empty). DT2 and DN2: `Core` closes the old generation at the start of the replacement (`sample_tracks.rs` "CLOSE the old generation now"), and `step_bind` unrefs and reaps the old entry before the fit check `need > env.free_frames()` (about lines 816-857 and 881) | D | One fix in `Core` (check fit, load, then close, drain, publish, release) plus one on Syntakt (4.2). Until then a refused or failed replacement leaves the slot empty on every device |
| `picker.c` saves `pool.N` with `entry_keep` right after `dk_sample_pool_set` returns (about lines 231-234), before the load result is known | D | A refused or failed pick is saved as the slot's path. The save moves to READY (3, 11) |
| A Syntakt reserve on an occupied entry reuses that entry's space: one extent per entry, token and index (`pool_body.h` about 191-194) | D | There is no second extent for a replacement, and no swap at publish. PR 1 checks before it reserves (4.2) |
| The sequencer service reads trig bits and muted bits of a track (`dk_sequencer_trigs`, #1323). It reads no lock values. DT2 lock storage is documented: 80 lanes of 0x102 bytes (finding 196 section 6) | D; DN2 and Syntakt layouts O | Lock reads are a PR 2 matter (section 8) |
| Hardware rates are unmeasured: Syntakt pump ceiling 336k frames/s, emulated 288k (80 s in 13.3 s); DN2 model 0.7 to 2.4 M frames/s; DT2 stock loader unknown | D, O | The plan makes no promise of speed; it orders and bounds |

## 2. Owners

Every piece of state has one owner, private state, verb methods. Names are nouns. **One UI-task owner holds the state of every entry: `Entries`.** `PoolTable` stays what it is for the module calls and the UI: a mirror, rebuilt from `Entries` after each change, that answers `status`, `info`, `path` and the window calls. It owns no entry state of its own.

| Owner | Holds | Verbs (examples) | Lives in |
| --- | --- | --- | --- |
| `Entries` (new, one file; replaces the state now spread over `table.rs`, `StorePool` and `Tracks`) | per client and entry: path, key, `held` and `wanted` (section 3), `Header`, sticky error. The only writer of entry state, UI task only | `ask`, `clear`, `set_header`, `begin`, `publish`, `fail`, `snapshot` | services/samples |
| `PoolTable` (exists, `table.rs`) | a mirror of `Entries` for the calls of a module and the UI; no state of its own | `status`, `info`, `path`, `window_entry` | services/samples |
| `Header` (new type, one file) | frames, rate, channels, stamp (file content hash). The stamp names the file content for window reads and for the save token | built by `Probe` | services/samples |
| `Probe` (new) | the job that opens a file, reads sector 0 and returns a `Header`. No state between calls | `start(path)`, `poll()` | services/samples, runs on the executor |
| `Demand` (new) | the ordered list of asks "now": a pick, an SMP turn. Newest first, each with the UI pass it came in | `ask(entry)`, `settle(entry)`, `list()` | services/samples |
| `Interest` (new, input only) | per client: the entries the module's tracks are set to, selected track first. Published by the module (Q2) | `publish(client, tracks)`, `tracks()` | services/samples |
| `Backing` (the seam between `Loader` and a device; one impl each: `store_pool.rs`, `dt2/pool.c`, `dn2/pool.c`) | what the device can hold and do. Device differences are methods answered here, never `devices/*.toml` capabilities and never a branch in the scheduler | `free_run()`, `free_slots()`, `start(entry, need)`, `cancel(entry)`, `can_cancel(entry)`, `holds_for_stock()` | adapters and `store_pool.rs` |
| `Scheduler` (new, pure) | nothing: `decide(Inputs) -> Decision` (section 6). One rule for all three backings; the answers of `Backing` are its inputs | `decide` | `runtime/core/sdk`, beside `sample_tracks` |
| `Loader` (new; replaces the ad hoc starting in `Tracks::tick` and `StorePool::step`) | the one running job (entry, progress) and the calls into `Backing` | `start`, `cancel`, `step` | services/samples |
| `FillJob` (Syntakt, new) | one bounded fill of a buffer from the card, run on the runtime I/O task (4.1) | `step` | services/samples `store_pool/` |
| `Pump` (Syntakt, from `Load`) | the writes of a filled buffer into `SampleStore` in the UI task, at most `CHUNKS_PER_STEP` | `drain` | services/samples `store_pool/` |

Reuse: the existing `Tracks` / `Core` state machine (select, drain, publish) stays the owner of what a track's DSP record shows. `Entries` is the pool entry's state, one level below it. `peakwin.rs` already runs window jobs on the executor; `Probe` is one more job kind on the same executor (`core.job_post`: the I/O task on Syntakt, the stock SampleLoader worker on DT2 and DN2), with the `Handoff` it already uses.

Removed from PR 1 (they were in the first draft): `InUse`, `Unloader`, `Recency`, the `Unloaded` state and `run_if_released`. They return only if PR 2 is chosen after its probes (section 8).

Fakes for host tests: `FakeBacking` (free run, slots, scripted answers), `FakeReader` (scripted buffers, delays, errors), `FakeStore`, `FakeInterest`, and a pass counter. No hardware, no emulator.

## 3. The state of a pool entry

An entry has two sides. **`held`** is what plays now: empty, or a loaded sample with its path, header and DSP record. **`wanted`** is what is being loaded or has been asked for: empty, or a path with a state from the list below. The states describe `wanted`. A successful publish moves `wanted` to `held` in one `Entries` method (`publish`); nothing else writes `held`. A failure or refusal of `wanted` leaves `held` as it was, on the devices where the backing can keep it (4.2).

States of `wanted`: **Queued** (path stored, header not known), **HeaderKnown** (frames, channels, rate, stamp known; the waveform can be read; not in memory), **Loading** (the backing is filling it), **DoesNotFit**, **Failed(error)**, **Lost** (the backing lost the PCM; path and header kept; becomes HeaderKnown at once). `held` has only two states, empty and Ready. Sticky errors stay as now (`MISSING`, `READ ERROR`, `BAD FORMAT`, `TOO BIG`). PR 2's Unloaded is not in PR 1.

| From | To | Trigger | Who triggers |
| --- | --- | --- | --- |
| (none) | Queued | `dk_sample_pool_add` / `_set` with a path | module call, recorded by `Entries`, applied at the start of the owner's tick (as today) |
| Queued | HeaderKnown | `Probe` returned a header | `Loader` on the probe's completion |
| Queued | Failed(NOT_FOUND / READ / FORMAT) | `Probe` failed | `Loader` |
| HeaderKnown | Loading | `Scheduler` chose it and `Backing.free_run()` said it fits | `Loader.start` |
| HeaderKnown | DoesNotFit | `Scheduler` chose it and the backing said no | `Loader`, stores need and free |
| Loading | (published) | publish done and the backing's check passed: `wanted` moves to `held`, `wanted` is empty | `Entries.publish` on the backing's completion |
| Loading | Failed(error) | read error, bad data, backing refused after the check (a bug path: logged) | `Loader`; `held` is kept where the device can (4.2) |
| Loading | HeaderKnown | cancelled before publish (a higher class, a newer ask for the entry, module unloaded) | `Loader.cancel` |
| DoesNotFit | HeaderKnown | room may have grown (another entry cleared, replaced or lost) or the user asked for it again | `Entries` on those events |
| Failed | Queued | `set` again (sticky until loaded again, as now) | module call |
| held Ready | Lost (as `wanted`) | the backing lost it: Syntakt epoch change (peer restart), DT2 stock reset (`dkpool_lost`), a failed periodic check; `held` is cleared | adapter event |
| Lost | HeaderKnown | at once, then an ordinary candidate (replaces `reselect_all`, which selects again in slot order today) | `Entries` |
| any | empty | `dk_sample_pool_clear`, client closed, module unloaded | module call or lifecycle |
| HeaderKnown, Loading | Queued | the file's stamp changed on the card, found by a probe at the next ask | `Probe` |

Rules of the table: a transition happens in one owner method; the state a call leaves is the state the next `status` shows; repeating a call that matches the state changes nothing (`set` with the same path while it is wanted or held is a no-op, as the dedup by key does today).

DoesNotFit is not an error that hides the sample: it keeps the header, so the waveform shows and the entry can load later. The module-visible status for it is a new code (Q3, section 16). Today `pool.h` says "In this family TOO_BIG means 'does not fit the live pool'", so that code already means what the new one would; section 11 shows the mapping.

## 4. PR 1: what changes

### 4.1 Card reads leave the UI task on Syntakt (Em)

No shared ring. The fill is a sequence of bounded jobs on the runtime I/O task. A `FillJob` reads one buffer (about 64 KiB worth of sectors) from the file into a buffer it owns; its step answers more, done or error, and a "more" answer reruns the step at once (the job contract: a step returns more/done/error and a 'more' flight reruns at once; stated in the review, the exact encoding of the `JobStepFn` return is **[O]** until the code is read). Its `done` runs in the UI task and hands the buffer to `Pump`, which per pass moves at most `CHUNKS_PER_STEP` chunks into `SampleStore.write` and stops at LOADING; when the buffer is empty the next `FillJob` is posted. One buffer is in flight at a time, so nothing is shared between tasks while it is being written, and the existing `Handoff` (`PeakJob`, `StoreJob` are precedents) carries it. `SampleStore` stays a UI-task object, so no lock is needed. The job is idempotent: it restarts from the cursor kept in `Loader`, and a cancel makes the next `done` release the lease and drop the buffer.

The bounded step of the UI task is then the pump's write of at most 32 small chunks and no card access. How long that takes in a pass is the probe P1 baseline and the same measurement after the change; lower `CHUNKS_PER_STEP` if needed (one constant).

Card contention: window jobs and the fill jobs share the I/O task on Syntakt, so they run one after the other; a window step waits at most one fill step (`E_BUSY` retry as today).

### 4.2 Memory is checked before every load, and what plays is kept where it can be (Em)

The check happens in `Loader.start`, once, with the header already known: `need = frames * planes` against `Backing.free_run()` (section 5). Outcomes: fits, DoesNotFit (state change, no I/O), or the backing cannot answer yet (stay HeaderKnown).

**[C] Today all three devices lose the old sample on a failed replacement.** Per device in PR 1:

| | Today | PR 1 |
| --- | --- | --- |
| DT2, DN2 | `Core` closes the old generation first and unrefs and reaps it before the fit check (`sample_tracks.rs`, about 816-857 and 881); a refused or failed load leaves the slot empty | reorder `Core`: check fit, load, then close, drain, publish and release the old. The estimate of what the load needs is raised to cover the new block while the old is still held. The check is the one in `Loader.start` (section 5); the check in `Core` goes. A failure before the close leaves the old sample playing |
| Syntakt | the load clears the entry, then the peer's reserve releases the old extent and places the new one in the same space (one extent per entry; a failed place leaves the entry empty) | check `need <= free()` before the reserve, with the existing query. The old sample is **silent during a replacement load** and **lost if the load fails midway** (a read error), as today; this is stated on screen, not hidden. A peer that swaps at publish (a second extent per entry, the old one released at publish) is its own later PR; it is a shared interface, so the other sessions are told |

On Syntakt `free()` does not count the old extent of the same entry, so the check is the conservative one: a replacement is allowed only if the new sample fits next to the old one, which is the case Q1 asks about. Where a replacement fits only after the old extent is released, PR 1 refuses it (DoesNotFit) and the old sample stays; that avoids the data loss for the largest class of failures (a refused reserve) and leaves only the mid-load read error.

### 4.3 Order of loading (Em): the three classes

| Class | Entries | Order inside |
| --- | --- | --- |
| A, asked now | the entries in `Demand` | newest ask first |
| B, set on tracks | the entries `Interest.tracks` names | selected track first, then track order |
| C, the rest | every other entry with a path | client order, then slot order |

Class C starts only if the entry fits and what is left after it still covers the not yet loaded entries of class B (their sizes are known from headers). That is "only while memory allows". Without unloading (PR 1) a class A ask may still find the pool full; it then shows DoesNotFit and loads on request later if room appears (Em).

A pick creates a `Demand` entry. An SMP turn onto an entry that is not loaded needs the module to call `dk_sample_pool_use` (Q2); until then the module's existing `set` of the same path is the only ask. The call publishes the track entries, selected first; it is the one new public call in PR 1.

### 4.4 The waveform appears at HeaderKnown (Em)

`Probe` runs for every entry with a path, first in the queue, before any load, one sector each, on every device. (On DT2 and DN2 the adapters read sector 0 in the UI task today during `dkpool_load`; this moves it to the executor.) The token the waveform needs becomes the stamp (content hash), not the loaded handle. `table.rs` `window_entry` and `peak_info` accept HeaderKnown, Loading, Ready and DoesNotFit. On DT2 and DN2 `dkpool_window_step` takes a path and stamp instead of `dkpool_check(handle)`; it already reads the card file only **[O: confirm no pool state is used in the window step beyond the check]**. The overview (512 bins) is counted by a window job from the card for any entry with no loaded overview, as Syntakt does already when no load feeds it. DT2's second whole-file read for peaks stays for now; it can go once the window job covers it **[O]**.

### 4.5 DT2 and DN2: one job in the adapter at a time

Today both adapters keep up to 16 requests and start them in FIFO (DT2) or oldest-first (DN2) order. The scheduler owns the order, so `Loader` hands the adapter one load at a time and picks the next when the previous ends. Cost: one UI pass of latency between loads. Benefit: the order is exactly the scheduler's, and cancel (`dkpool_cancel` on DT2; an abort at a 64 KiB read boundary on DN2, own code, **[O]** confirm there is a check between reads) applies to a job that has not reached its point of no return. A started DT2 stock-loader call runs to the end; if its entry was cleared meanwhile, the result is released at completion (the existing drop path).

### 4.6 DT2 at project load: stock samples first (Em)

At project load, boot and kit receive the stock `ReloadAllSamples` clears all slots including ours, then loads its own on the same worker. Our adapter slots are cleared last (finding 109). Rule: after a Lost event from a stock reset the `Loader` holds all of our loads while `Backing.holds_for_stock()` says so, then runs the three classes against the room that remains. The event "stock reload finished" is not known **[O]**: candidates are the worker queue becoming empty, a read of the stock pool's highest record end, or an anchor at the return of `ReloadAllSamples` (0x4004e8be). It must be an event, not a settle time (AGENTS.md). Probe P4 (time-boxed to one day) looks for it. Until it is found, ours go through the same FIFO after stock's and the room check uses the live free figure: correct, but ours may fill the pool before a later stock load, and stock then shows its own "SAMPLE POOL FULL" for that load.

DN2 and Syntakt: stock does not touch our memory; no hold (`holds_for_stock()` is false).

## 5. Memory accounting per device

`Backing` gives two numbers: the largest free run in mono frames, and free slots. A sample needs `frames * planes` mono frames in one run (DT2 and DN2 stereo = two planes; Syntakt folds to mono: one plane) and one slot. Fit needs both. A refusal names the reason (no run long enough, no slot) for the UI.

| | DT2 1.17 | DN2 1.12 | Syntakt 1.42 |
| --- | --- | --- | --- |
| Free run | `(0x19000400 - highest record end - 8 KiB) / 2` (`sp_free_frames`) | largest contiguous run of free plus cached pages x 2048 | `SampleStore.free()`: largest run in the heap (E_BUSY until the peer answers) |
| Shared with | stock samples, appended before and after ours | nothing | nothing (stock uses its own bss) |
| Slots | 16 for all modules (floor 0x3f0, a placeholder) | up to 64 blocks | 64 extents, 16 entries per voice type |
| Reclaim by unload (PR 2 only) | none planned: bytes free only at the top, reloads append (section 8) | any block (first fit, cached) | any extent; the free run must be contiguous |
| Open | slot floor is a placeholder; stock loader rate | extent is a placeholder pending the soak; hardware rate | hardware read-back of the heap bounds; hardware pump rate |

Serialisation avoids a ledger of promises: the `Loader` runs one start at a time and does not check the room for the next entry until the previous one has reached the point where the backing's free figure reflects it (Syntakt: after `reserve`; DN2: after allocation; DT2: after the stock loader appended). The existing check `need > env.free_frames()` in `Core` (`step_bind`) becomes this one check and is removed there (one implementation).

Fragmentation is real on Syntakt and DN2: the sum of free space can exceed what one sample needs, so `free_run()` answers for one contiguous run.

## 6. The scheduler

### 6.1 Contract

`decide(inputs) -> Decision`, a plain function: no clock, no I/O, fixed arrays. `Loader` calls it once per UI pass and whenever an event changes an input (ask, probe done, load done, room event).

Inputs:
- `entries`: per `(client, entry)`: `wanted` state, class and rank in the class, `need` in mono frames (from the header; 0 if unknown)
- `running`: none, or `(entry, class)`
- `backing`: the answers of `Backing` copied in by `Loader`: `free_run`, `free_slots`, `can_cancel(running)`, `holds_for_stock`. A device difference is an answer here, not a flag on a device or a toml capability
- `pass`: the UI pass counter, only to break ties

Decision: `Idle`, `Probe(entry)`, `Start(entry)`, `Cancel(running)` with `Start(entry)`, `Refuse(entry, Reason)`, `Hold(Reason)` (stock first, or the backing is not ready).

### 6.2 Rules, in order

1. Entries without a header are probed first, in class order (cheap: one sector).
2. A running job whose entry was cleared or replaced, or whose owner is gone, is cancelled.
3. The best candidate is the first of class A, then B, then C that is not held Ready with nothing wanted, not Loading and not already refused for the current room.
4. If the candidate does not fit: `Refuse(candidate, DoesNotFit)` and the next candidate is considered in the same decision (a small sample can still fit behind a big one that does not).
5. If nothing runs: `Start(candidate)`.
6. If a job runs and the candidate's class is higher: `Cancel` the running job and `Start` the candidate if `can_cancel`; otherwise wait with the candidate at the head. A job of the same class is never cancelled. Exception, `supersede`: a newer ask for the very same entry cancels the running load and takes the new one.
7. A class C candidate is skipped if starting it would leave class B short (4.3).

The same inputs give the same decision, so repeating a tick is harmless. There is no pause in PR 1 (6.3).

### 6.3 Cancel and wait per device, no pause

| | Higher class arrives during a load | Cost of a cancel |
| --- | --- | --- |
| Syntakt | cancel: the next `done` releases the buffer and lease and the extent is cleared. The cancelled entry returns to HeaderKnown and loads again later from the start | the work done so far; if the entry was a replacement, its old sample is already gone (4.2) |
| DN2 | cancel at a 64 KiB read boundary **[O]** | the work done so far; the old sample is kept after the `Core` reorder (4.2) |
| DT2 | none: one stock call cannot be stopped; the candidate waits at the head | the wait |

Pausing a Syntakt load (stop filling, keep the extent) and running a second load meanwhile needs the peer to accept alternate writes for different entries **[O]**. It is not in PR 1; a measured cost of cancel in the hardware session decides whether it is worth a later step.

## 7. What is in use: probes for PR 2, not PR 1

PR 1 needs only the track words (class B, via `Interest`). "In use" matters for unloading, which is outline only (section 8). The sources and what is unknown:

| Source | Meaning | What is known | Probe |
| --- | --- | --- | --- |
| Track SMP words | each track's current SMP value | the module publishes it; finding 119 reads the selected track's Sound words by anchors; all tracks is unknown | P2 |
| Sample locks | a lock on SMP on a step of the current pattern's track | the service reads no lock values; DT2 lock storage is documented, DN2 and Syntakt layouts are not | a read path per device |
| Sounding | a voice reads the entry now | the drain ack (`Env::drained`, `DRAIN_GUARD` 6000 ticks) exists only on the card backing (DT2, DN2 modules). On Syntakt the peer has its own voices and no drained signal is read | an equivalent on the peer |
| Note-on | an entry played lately | SHOT's note-on is in the DSP; the service sees no note-on | a source of note-on |

## 8. PR 2: outline and probes (unload to make room)

PR 2 is not designed in detail. What is known, what stops it, and what a probe must settle first:

- **Idea (Em):** when class A or B does not fit, unload the least recently used entry that is not in use, protected by section 7, and load the asked one; load-ahead of neighbours of an SMP turn (n-1, n+1) as class B-low, only into free room.
- **Blockers found by the review:** `drained` only exists on the card backing; there is no note-on source; the sequencer service reads no lock values; the Syntakt peer has no extent query for "largest run if this entry were freed" (`free()` is the largest run now).
- **DT2: no unloading.** Bytes free only at the top of the append log and reloads append, so an unload there gains nothing for a newer entry. A class A or B ask that does not fit is refused with DoesNotFit. Whether a freed gap in the middle is reused is open **[O]**; probe P3 settles it with one emulator run, and only a "yes" would reopen unloading on DT2.
- **DN2 and Syntakt:** unloading makes sense. It needs a victim rule over recency (a play stamp and a select stamp counted in UI passes, not saved, published by the module with `Interest`) and over the protections of section 7. Until those sources exist, the safe fallback is "protect everything the module's tracks name", which refuses more often.
- **Decision before design:** after the probes of section 0a and 7, Em decides whether PR 2 is worth its 4 to 6 days.

## 9. Recency (PR 2 only)

Not in PR 1. When PR 2 starts, recency is two counters per entry in UI passes, owned by the unload rule and fed by the module through `Interest`; the note-on source is open (section 7).

## 10. Interaction with stock

| Event | What happens to our entries | What the design does |
| --- | --- | --- |
| DT2 project load, boot, kit receive (`ReloadAllSamples`) | all ours are cleared (`dkpool_lost`), stock loads its own | held to Lost to HeaderKnown, held until stock finishes (4.6), then the classes. A second full load of everything is avoided by the hold |
| DT2 stock sample loaded after ours | the free figure shrinks | the next room check sees it; a waiting class C entry may become DoesNotFit |
| Syntakt peer restart | the heap is empty (epoch change) | all Ready to Lost, then the classes; no stock interaction in time |
| DN2 | none known | none; what stock queues on the worker besides sample loads is not known **[O]** |
| A project change reloads the module's pool | all entries are selected again | same path as a first restore: empty, Queued, probe, classes |

## 11. What the UI shows

The row text is the chooser's (`sdk/src/chooser/logic.c`); the tail is the row's right part. **No percent**: no device reports a cursor to the UI in PR 1, so `LOADING` carries none.

### 11.1 Status mapping

`picker.c` reads `dk_sample_pool_status` in three places: `watch_tick` (about line 189: QUEUED and LOADING keep the watch running; a negative code is reported by `watch_report` and ends it), `pool_row` (about line 207: `info` is read only at READY) and `pool_busy` (about line 220: QUEUED or LOADING counts as busy). The new states map onto the existing codes, so those three places keep their meaning, plus the new negative code.

| Entry | `status` | Row tail | Waveform / info |
| --- | --- | --- | --- |
| nothing | UNUSED | `-` | none |
| Queued, HeaderKnown, Lost | QUEUED | `QUEUED` before the header, `WAITING` and the length (`S 1.2s`) from it | none before the header, then yes |
| Loading | LOADING | `LOADING` | yes |
| held Ready, nothing wanted | READY | `S 1.2s` / `M 0.4s` | yes |
| DoesNotFit | the new negative code (Q3) | `!NO MEMORY` (message INSUFFICIENT MEMORY) | yes; info text `NEED 3.2M FREE 1.1M` or `NO FREE SLOT`; the old sample, if any, plays and keeps its row; loads when room appears |
| Failed | the error as now | `!MISSING`, `!READ ERROR`, `!BAD FORMAT`, `!TOO LARGE` (E_TOO_BIG, message SAMPLE TOO LARGE) | none if the header is unknown |

The row's name is the held sample's when one is held, with the tail of `wanted` while something is wanted (a replacement that is QUEUED, LOADING or refused shows the old name, which still plays, and the new state); with nothing held, the name and tail are `wanted`'s. CURRENT (`>`) is a separate flag of the row, so it shows together with any state. The design system's chooser screen reads these through one pure function in `logic.c` (agreed with the design-system session, 2026-12-23).

`info` is returned from HeaderKnown on (a header exists), not only at READY; `pool_row` reads it whenever the status is QUEUED with a header, LOADING or READY. The `info` call also carries the stamp, which is the token of a window read and of the save below.

### 11.2 The save moves to READY

`entry_keep` (about lines 231-234) writes `pool.N` right after `set` returns, so a refused or failed pick is stored as the slot's path and returns at the next project load. It moves to the READY transition: `watch_tick` saves the key when the status first reads READY for the slot, using the path then held. A slot whose wanted load failed keeps its previous key. A repeat of the watch tick saves the same key again, which is harmless.

An SMP turn onto an entry that is not Ready plays silence today; with class A it loads at once and plays from the next note after READY. Play while loading is later (section 15).

## 12. Failure and repeat safety

| Case | Result |
| --- | --- |
| Power loss mid-load | a load saves nothing; the pool is empty at boot; the paths are in the module's settings. Safe |
| Card busy or read error | the `FillJob` returns the error; `wanted` is Failed(READ). The old sample is kept on DT2 and DN2 and lost on Syntakt (4.2). A retry is a new `set` |
| Card pulled | same for the running job; `Probe` fails to NOT_FOUND |
| A module is unloaded mid-load | `Loader.cancel` for the client's entries: Syntakt cancel plus `clear`; DT2 and DN2 flag it and discard the result at completion. The table frees the client; the cancel releases buffer and lease, so nothing leaks |
| The same ask twice | no change (rules under the state table) |
| Backing lost mid-load | the job fails; the entry is Lost, not Failed, and is scheduled again |
| The file changed between probe and load | the stamp is compared at load start; a mismatch goes back to Queued |
| The pump takes too long in a pass | `CHUNKS_PER_STEP` bounds it; the buffer answers LOADING and the same chunk is offered next pass |

## 13. Test plan

| Level | What | How |
| --- | --- | --- |
| Unit (host, fakes) | `Scheduler.decide`: class order, no same-class cancel, a higher class cancels only if `can_cancel` and otherwise waits, class C skipped when B would be short, same inputs same decision, DoesNotFit then the next candidate. **A pick during another load starts next on DN2 (a cancel point at a read boundary) is this logic, with `FakeBacking` answering `can_cancel`**, not a device test. `Entries`: every row of section 3 with `held` and `wanted`, repeats, failures leaving the state as it was, publish moves `wanted` to `held`. Fit by run and slots. `Pump` with a full buffer; `FillJob` cancel releases the lease. The save at READY and not before (the picker logic over a fake pool) | `FakeBacking`, `FakeReader`, `FakeStore`, `FakeInterest`, pass counter; a table test over (state, event) to next state |
| Integration (built artifacts, no firmware) | the samples service with the Syntakt store host on the rig: probe, then a waveform window before READY; a replacement that does not fit next to the old one is refused and the old sample stays (the check before reserve); a mid-load read error on a replacement. DT2 and DN2 adapters through the pool-core host tests: one job at a time, cancel before start, window without a handle; `Core` reorder keeps the old sample when the fit check refuses | `pool-core.test.ts` and `window.test.ts` style host tests; the store integration test `samples-store-live` |
| Device (few, each justified by a firmware or hardware fact) | DT2: after a project load the stock samples are in and ours load into what is left (the order is a firmware fact); an oversize pick shows DoesNotFit and later loads. Syntakt: **the UI pass time during an 80 s load is measured against the baseline of probe P1**, taken before the change (a probe, not a pass or fail on keys); the pick starts before the running load ends | named at the end of PR 1; no tags; one batched run |
| Hardware check list (one session at the end) | measured load rates on all three; UI feel during an 80 s load on Syntakt against P1; DT2 project load with a full stock pool; the heap bounds read-back; the DT2 slot floor; a pick during a load on each device | one real-device session |

Each test sits at the lowest level that sees it (AGENTS.md). Task wiring, constants and text are not tested.

## 14. Size and cost

| Part | Where | Estimate |
| --- | --- | --- |
| Phase 0 probes P1 to P4 | lane probes, findings | 2 to 3 days |
| `Scheduler`, `Entries` with `held` and `wanted`, `Demand`, `Backing` seam, with host tests | `runtime/core/sdk`, services/samples | 3 days |
| `Probe`, header-first states, window paths without a handle, status mapping and the save at READY | services/samples, both adapters (C), `picker.c`, `chooser/logic.c` | 3 to 4 days |
| `FillJob` and `Pump` on Syntakt, the check before reserve | `store_pool/` | 3 days |
| `Core` reorder (check, load, close, drain, publish, release) and adapters: one job at a time, cancel points | `sample_tracks.rs`, `dt2/pool.c`, `dn2/pool.c` | 3 days |
| DT2 stock hold (if P4 finds the event) | adapter | 1 to 2 days |
| PR 2 | outline only, after probes | 4 to 6 days if chosen, not committed |

PR 1 is about 9 to 13 days after phase 0. The old paths go in the same change: `reselect_all`, the Clear-first load phase, the adapters' request FIFOs, the `need > free` check in `Core` and the early `entry_keep`.

## 15. Phases, payoff and confidence

| Step | Content | Payoff | Confidence |
| --- | --- | --- | --- |
| 0 | Probes P1 to P4 (section 0a) | numbers and options for the rest | high |
| 1a | Pure parts: `Entries`, `Scheduler`, `Backing` seam, order, with host tests | the rules are proven before device code | high |
| 1b | Header-first: `Probe`, HeaderKnown, window without a handle, status mapping, save at READY | visible gain on all devices, no I/O move yet | medium (DT2 window path) |
| 1c | Syntakt: card reads on the I/O task, `Pump`, the check before reserve | no UI freeze; a refused replacement keeps the old sample | medium (job contract of the I/O task) |
| 1d | DT2 and DN2: `Core` reorder, one job at a time, DoesNotFit | the old sample survives a refused load; order on the other two devices | high |
| 1e | DT2 stock-first hold | no double load, no stock "POOL FULL" | low until P4 finds the event |
| 2 | Outline (section 8) | an SMP turn rarely meets a full pool | decided after the probes; weak on DT2 |

If P4 finds no event, 1e is dropped and PR 1 ships with the FIFO order and the live free figure (4.6).

Later, outline only, no estimate:
- A peer swap at publish on Syntakt (a second extent per entry): the old sample then plays during a replacement and survives a read error. A shared interface.
- Pausing a Syntakt load for a higher class job (needs interleaved writes to be accepted by the peer).
- Preload for a queued pattern change: the next pattern's tracks and locks become class B-low. The change can be cancelled by another pattern change, so the preload is cancellable and never unloads. Finding 196 reads the queued pattern on DT2; the other devices are **[O]**.
- Play while loading: the DSP would read a record still being filled, so it needs a published "frames valid so far" word that the DSP honours. Risks: a note past the frontier plays silence, pitch and loop through the frontier, a drain that waits on a load, and a change in how a sample sounds, which is Em's decision.

## 16. Decisions by Em (21 December)

All four as recommended:

1. **A new sample does not fit next to the old one: refuse and keep the old sample.** The pick is refused, the slot keeps what it held, and the user sees why.
2. **`dk_sample_pool_use` is added now.** The module tells the service which entries its tracks are set to, selected track first. Step-lock reads come later with PR 2.
3. **Two codes, two messages.** A new code for "does not fit now" (it can fit later when room appears), shown as **INSUFFICIENT MEMORY**; `E_TOO_BIG` keeps only "can never fit" (larger than the whole pool), shown as **SAMPLE TOO LARGE**. A public contract change, versioned per surface.
4. **DT2 keeps loading the rest of the pool**, ordered last (class C), only while room remains.

## 17. Engineering notes (decided here, no question for Em)

- **DT2 slot floor** (16 adapter slots for all modules, floor 0x3f0): stays a placeholder. The test sampler-follow-ups item 7 asks for raises it if it fails; not part of this plan.
- **Unloaded mark on the row:** PR 2 only; chosen when PR 2 is designed.
- **Job contract:** the exact return encoding of `JobStepFn` and how a "more" step reruns is read at implementation; the design needs only bounded steps.
- **Stock on DN2:** what stock queues on the worker besides sample loads is not known **[O]**; no design depends on it.
- **Lost and project change:** both go back through the same path as a first restore (section 10); no separate code.
- **Percent:** dropped; nothing reports a cursor to the UI in PR 1.
