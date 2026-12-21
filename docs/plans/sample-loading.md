# Sample loading (design plan, rewritten 2026-12-21)

Status: design for Em's review, no code. It replaces the plan of 2026-12-15, whose "all devices stall the UI" and "14 s measured" claims the research corrected (section 1). Decisions of 2026-12-21 are marked **Em**; open points are marked **[Q]** and listed in section 16.

Marks: **[V]** verified here, **[D]** measured or read once, **[O]** open, **[C]** corrects an earlier claim. Code facts come from `origin/feat/st-second-page` (`services/samples`, `runtime/platform/sample-pool`, `runtime/core/sdk/src/sample_tracks.rs`) and the research note of the same day; stock facts come from findings 80, 106, 109, 142, 196, 198. No new image byte was needed, so none is marked [V].

## 0. Goal

Samples load in the background, in the order the user cares about, never past the device's sample memory, and the waveform and state of every entry are visible from the moment the file header is known. PR 1 does this without unloading anything. PR 2 adds protected unloading to make room, and load-ahead of neighbouring slots. Later items are outlined in section 15.

## 1. Facts that shape the design

| Fact | Mark | Consequence |
| --- | --- | --- |
| Only Syntakt reads the card in the UI task (32 chunks of 224 frames per UI pass). DT2 and DN2 already load in the stock SampleLoader worker; the UI task only posts and delivers | D, C | The I/O move is a Syntakt change. DT2 and DN2 need ordering, memory checks and the header-first waveform |
| Syntakt load is step-driven (Clear, Reserve, Write..., Publish) and a step can stop at a chunk boundary | D | Pausing is cheap on Syntakt |
| DT2: one stock-loader call per load, not interruptible; a started job cannot be cancelled, a queued one can (`dkpool_cancel`). DN2: one transfer at a time, 64 KiB reads, pages sent over LP0 | D | On DT2 and DN2 the order only decides what starts next |
| The waveform reads the card file on all three devices, never the loaded PCM, yet it is gated on READY (`table.rs` `window_entry`, `peak_info`, `info`; DT2 `dkpool_window_step` calls `dkpool_check`) | D | Header-first needs one new entry state and a window path that does not need a loaded handle |
| Restore at boot or project load selects all 16 `pool.N` keys in index order, eagerly (`picker.c`); a pick jumps ahead only between jobs (Syntakt: newest epoch first) | D | There is no notion of priority yet |
| Memory: DT2 400 MiB stock pool shared with stock samples, an append log (frees mid-log are not reused), 16 adapter slots of all modules; DN2 255.5 MiB own DDR, pages, first fit; Syntakt 64.9 MB peer heap, mono, 64 extents | D (DN2 extent and Syntakt bounds not read back on hardware: O) | Room is a per-device fact (section 5) |
| The Syntakt load clears the entry before it reserves; a refused reserve leaves the slot empty | D | The bug Em named. Section 4.2 fixes it |
| Syntakt store calls carry `(owner, index, token)`, so two entries could be reserved and written alternately; whether the peer accepts interleaved writes is not read | O | Pausing by interleaving needs a check (section 6.3) |
| The sequencer service reads trig bits and muted bits of a track (`dk_sequencer_trigs`, #1323). It reads no lock values. DT2 lock storage is documented: 80 lanes of 0x102 bytes, byte 0 param index, byte 1 track, s16 values per step (finding 196 section 6) | D; DN2 and Syntakt layouts O | "In use by a step lock" needs a new read (section 7) |
| Hardware rates are unmeasured: Syntakt pump ceiling 336k frames/s, emulated 288k (80 s in 13.3 s); DN2 model 0.7 to 2.4 M frames/s; DT2 stock loader unknown | D, O | The plan makes no promise of speed; it orders and bounds |

## 2. Owners

Every piece of state has one owner, private state, verb methods. Names are nouns.

| Owner | Holds | Verbs (examples) | Lives in |
| --- | --- | --- | --- |
| `PoolTable` (exists, `table.rs`) | per client and entry: path, key, `EntryState` (section 3), `Header`, sticky error, stamp. The one place the calls of a module and the UI read | `ask`, `clear`, `set_header`, `mark`, `snapshot` | services/samples |
| `Header` (new type, one file) | frames, rate, channels, stamp (file content hash). The stamp names the file content for window reads | built by `Probe` | services/samples |
| `Probe` (new) | the job that opens a file, reads sector 0 and returns a `Header`. No state between calls | `start(path)`, `poll()` | services/samples, runs on the executor |
| `Demand` (new) | the ordered list of asks "now": an SMP turn, a pick, a step lock onto an entry that is not loaded. Newest first, each with the UI pass it came in | `ask(entry)`, `settle(entry)`, `list()` | services/samples |
| `Interest` (new, input only) | per client: the entries the module's tracks are set to, selected track first, and the entries its pattern locks name. Published by the module | `publish(client, tracks, locks)`, `tracks()`, `locks()` | services/samples |
| `Recency` (new) | per entry a play stamp and a select stamp, counted in UI passes | `played(entry)`, `selected(entry)`, `rank()` | services/samples |
| `Room` (seam, one impl per backing) | what the backing can hold now: largest free run, free slots, run if an entry were released | `free()`, `run_if_released(entry)`, `slots()` | adapters (`dt2/pool.c`, `dn2/pool.c`) and `store_pool.rs` |
| `Scheduler` (new, pure) | nothing: `decide(Inputs) -> Decision` (section 6). One rule for all three backings | `decide` | `runtime/core/sdk`, beside `sample_tracks` |
| `Loader` (new; replaces the ad hoc starting in `Tracks::tick` and `StorePool::step`) | the one running job (entry, progress, paused or not) and the call into the backing | `start`, `pause`, `resume`, `cancel`, `step` | services/samples |
| `ReadJob` (Syntakt, new) | a ring of chunks filled from the card on the runtime I/O task; cursor; lease | `fill`, `abandon` | services/samples `store_pool/` |
| `Pump` (Syntakt, from `Load`) | the writes of the ring into `SampleStore` in the UI task, at most `CHUNKS_PER_STEP` | `drain` | services/samples `store_pool/` |
| `InUse` and `Unloader` (new, pure) | nothing: `protected(Interest, Recency) -> set` and `victims(...) -> set` (sections 7, 8) | `protected`, `victims` | `runtime/core/sdk` |

Reuse: the existing `Tracks` / `Core` state machine (select, drain, publish) stays the owner of what a track's DSP record shows. The new `EntryState` is the pool entry's state in the table, one level below it. `peakwin.rs` already runs window jobs on the executor; `Probe` is one more job kind on the same executor (`core.job_post`: the I/O task on Syntakt, the stock SampleLoader worker on DT2 and DN2), with the `Handoff` it already uses.

Fakes for host tests: `FakeRoom`, `FakeReader` (scripted chunks, delays, errors), `FakeStore`, `FakeInterest`, and a pass counter. No hardware, no emulator.

## 3. The state machine of a pool entry

States: **Empty** (no path), **Queued** (path stored, header not known), **HeaderKnown** (frames, channels, rate, stamp known; the waveform can be read; not in memory), **Loading** (the backing is filling it; the Syntakt job may be paused), **Ready**, **DoesNotFit**, **Failed(error)**, **Lost** (the backing lost the PCM; path and header kept), **Unloaded** (PR 2: we released the PCM to make room; path and header kept). Sticky errors stay as now (`MISSING`, `READ ERROR`, `BAD FORMAT`, `TOO BIG`).

| From | To | Trigger | Who triggers |
| --- | --- | --- | --- |
| Empty | Queued | `dk_sample_pool_add` / `_set` with a path | module call, recorded by `PoolTable`, applied at the start of the owner's tick (as today) |
| Queued | HeaderKnown | `Probe` returned a header | `Loader` on the probe's completion |
| Queued | Failed(NOT_FOUND / READ / FORMAT) | `Probe` failed | `Loader` |
| HeaderKnown | Loading | `Scheduler` chose it and `Room` said it fits | `Loader.start` |
| HeaderKnown | DoesNotFit | `Scheduler` chose it and `Room` said no | `Loader`, stores need and free |
| Loading | Ready | publish done and the backing's check passed | `Loader` on the backing's completion |
| Loading | Failed(error) | read error, bad data, backing refused after the check (a bug path: logged) | `Loader`; the slot's old sample, if any, is kept (4.2) |
| Loading | HeaderKnown | cancelled or superseded before the swap: extent released, old sample kept | `Loader.cancel`; trigger: clear, newer ask for the entry, module unloaded |
| Loading (running) | Loading (paused) | the scheduler picked a higher class job (Syntakt only) | `Loader.pause` |
| Loading (paused) | Loading (running) | the higher class job ended | `Loader.resume` |
| DoesNotFit | HeaderKnown | room may have grown (another entry cleared, replaced, lost or unloaded) or the user asked for it again | `PoolTable` on those events |
| Failed | Queued | `set` again (sticky until loaded again, as now) | module call |
| Ready | Lost | the backing lost it: Syntakt epoch change (peer restart), DT2 stock reset (`dkpool_lost`), a failed periodic check | adapter event |
| Lost | HeaderKnown | at once, then an ordinary candidate (replaces `reselect_all`, which selects again in slot order today) | `PoolTable` |
| Ready | Unloaded | PR 2: the unload rule chose it | `Loader.unload` |
| Unloaded | HeaderKnown | any ask, or a class B or C candidate (header and stamp are kept; a new probe only if the file's hash changed) | `Scheduler` |
| any | Empty | `dk_sample_pool_clear`, client closed, module unloaded | module call or lifecycle |
| HeaderKnown, Ready, Unloaded | Queued | the file's stamp changed on the card, found by a probe at the next ask | `Probe` |

Rules of the table: a transition happens in one owner method; the state a call leaves is the state the next `status` shows; repeating a call that matches the state changes nothing (`set` with the same path while Loading or Ready is a no-op, as the dedup by key does today).

DoesNotFit is not an error: it keeps the header, so the waveform shows and the entry can load later. The module-visible `status` code needs a value for it (today `E_TOO_BIG` or `E_POOL`). Reusing `E_TOO_BIG` for "does not fit now" keeps the contract; a separate code is cleaner but is a public contract change **[Q4]**.

## 4. PR 1: what changes

### 4.1 Card reads leave the UI task on Syntakt (Em)

`ReadJob` runs on the runtime I/O task: it leases the file, reads sectors, fills a ring of chunks (about 64 KiB worth) and stops when the ring is full or the job is paused. `Pump` runs in the UI task: per pass it moves at most `CHUNKS_PER_STEP` chunks into `SampleStore.write` and stops at LOADING (the same repeat rule as today). `SampleStore` stays a UI-task object, so no lock is needed; the ring is the only cross-task structure and `Handoff` already carries data across (`PeakJob`, `StoreJob` are precedents). The job is idempotent: it restarts from `cursor` after a pause, and `abandon` makes it stop at the next chunk and release the lease.

The "bounded step" of the UI task is then the pump's write of at most 32 small chunks and no card access. How long that takes in a pass is not measured **[O]**; measure it with the first run and lower `CHUNKS_PER_STEP` if needed (one constant).

Card contention: window jobs and the read job share the I/O task on Syntakt, so they run one after the other; a window step waits at most one read step (`E_BUSY` retry as today).

### 4.2 Memory is checked before every load, and a failed load keeps the old sample (Em)

The check happens in `Loader.start`, once, with the header already known: `need = frames * planes` against `Room` (section 5). Three outcomes: fits, DoesNotFit (state change, no I/O), or the backing cannot answer yet (stay HeaderKnown).

Replacing an entry that holds a sample is where Syntakt loses data today. Rule: **a replacement starts only if the new sample fits next to the old one**; the old one is released at publish, so any failure before publish leaves the old sample playing. If the new one does not fit next to the old one, the entry shows DoesNotFit and the old sample stays. This needs the peer to reserve a second extent for an entry that already holds one and to swap at publish. `sample_store.h` has one token and one extent per entry **[O: read `sample_store.c` and the peer side]**. If the peer cannot do it, the fallback is "fits after clearing the old one", with the user's pick as consent; the old sample is then lost by design and the screen says so **[Q1]**. DT2 and DN2 already allocate the new block before releasing the old (DN2 dedups and keeps released blocks as a cache), so they change only by the explicit check.

### 4.3 Order of loading (Em): the three classes

| Class | Entries | Order inside |
| --- | --- | --- |
| A, asked now | the entries in `Demand` | newest ask first |
| B, set on tracks | the entries `Interest.tracks` names | selected track first, then track order |
| C, the rest | every other entry with a path | client order, then slot order |

Class C starts only if the entry fits and what is left after it still covers the not yet loaded entries of class B (their sizes are known from headers). That is "only while memory allows". Without unloading (PR 1) a class A ask may still find the pool full; it then shows DoesNotFit and loads on request later if room appears (Em).

A step lock or an SMP turn creates a `Demand` entry only if the target is not Ready. The glue that raises it is the module's: SHOT turns SMP and calls a new `dk_sample_pool_want(h, entry)`, a public call **[Q3]**. Until then the module's existing `set` of the same path is the only ask.

### 4.4 The waveform appears at HeaderKnown (Em)

`Probe` runs for every entry with a path, first in the queue, before any load, one sector each, on every device. (On DT2 and DN2 the adapters read sector 0 in the UI task today during `dkpool_load`; this moves it to the executor.) The token the waveform needs becomes the stamp (content hash), not the loaded handle. `table.rs` `window_entry` and `peak_info` accept HeaderKnown, Loading, Ready, Unloaded and DoesNotFit. On DT2 and DN2 `dkpool_window_step` takes a path and stamp instead of `dkpool_check(handle)`; it already reads the card file only **[O: confirm no pool state is used in the window step beyond the check]**. The overview (512 bins) is counted by a window job from the card for any entry with no loaded overview, as Syntakt does already when no load feeds it. DT2's second whole-file read for peaks stays for now; it can go once the window job covers it **[O]**.

### 4.5 DT2 and DN2: one job in the adapter at a time

Today both adapters keep up to 16 requests and start them in FIFO (DT2) or oldest-first (DN2) order. The scheduler owns the order, so `Loader` hands the adapter one load at a time and picks the next when the previous ends. Cost: one UI pass of latency between loads. Benefit: the order is exactly the scheduler's, and cancel (`dkpool_cancel` on DT2; an abort at a 64 KiB read boundary on DN2, own code, **[O]** confirm there is a check between reads) applies to a job that has not reached its point of no return. A started DT2 stock-loader call runs to the end; if its entry was cleared meanwhile, the result is released at completion (the existing drop path).

### 4.6 DT2 at project load: stock samples first (Em)

At project load, boot and kit receive the stock `ReloadAllSamples` clears all slots including ours, then loads its own on the same worker. Our adapter slots are cleared last (finding 109). Rule: after a Lost event from a stock reset the `Loader` holds all of our loads until the stock reload has finished, then runs the three classes against the room that remains. The event "stock reload finished" is not known **[O]**: candidates are the worker queue becoming empty, a read of the stock pool's highest record end, or an anchor at the return of `ReloadAllSamples` (0x4004e8be). It must be an event, not a settle time (AGENTS.md). Step 1e measures the order on the emulator and one hardware run and decides **[Q2]**. Until the event is known, ours go through the same FIFO after stock's and the room check uses the live free figure: correct, but ours may fill the pool before a later stock load, and stock then shows its own "SAMPLE POOL FULL" for that load, which is what this rule exists to prevent.

DN2 and Syntakt: stock does not touch our memory; no hold.

## 5. Memory accounting per device

`Room` gives two numbers: the largest free run in mono frames, and free slots. A sample needs `frames * planes` mono frames in one run (DT2 and DN2 stereo = two planes; Syntakt folds to mono: one plane) and one slot. Fit needs both. A refusal names the reason (no run long enough, no slot) for the UI.

| | DT2 1.17 | DN2 1.12 | Syntakt 1.42 |
| --- | --- | --- | --- |
| Free run | `(0x19000400 - highest record end - 8 KiB) / 2` (`sp_free_frames`) | largest contiguous run of free plus cached pages x 2048 | `SampleStore.free()`: largest run in the heap (E_BUSY until the peer answers) |
| Shared with | stock samples, appended before and after ours | nothing | nothing (stock uses its own bss) |
| Slots | 16 for all modules (floor 0x3f0, a placeholder) | up to 64 blocks | 64 extents, 16 entries per voice type |
| Reclaim by unload | only the top record of the log (an append log) | any block (first fit, cached) | any extent; the free run must be contiguous |
| Open | slot floor is a placeholder; stock loader rate | extent is a placeholder pending the soak; hardware rate | hardware read-back of the heap bounds; hardware pump rate |

Serialisation avoids a ledger of promises: the `Loader` runs one start at a time and does not check the room for the next entry until the previous one has reached the point where the backing's free figure reflects it (Syntakt: after `reserve`; DN2: after allocation; DT2: after the stock loader appended). A paused Syntakt load holds its reserved extent, so it is already in the figure. The existing check `need > env.free_frames()` in `Core::start` becomes this one check and is removed there (one implementation).

Fragmentation is real on Syntakt and DN2: the sum of free space can exceed what one sample needs. `Room` therefore answers for one run, and `run_if_released(entry)` answers what the largest run would be if an entry were released, which PR 2 needs to choose a victim whose release makes the run long enough.

## 6. The scheduler

### 6.1 Contract

`decide(inputs) -> Decision`, a plain function: no clock, no I/O, fixed arrays. `Loader` calls it once per UI pass and whenever an event changes an input (ask, probe done, load done, room event).

Inputs:
- `entries`: per `(client, entry)`: state, class and rank in the class, `need` in mono frames (from the header; 0 if unknown)
- `running`: none, or `(entry, class, paused)`
- `room`: largest run, free slots, and `run_if_released` per entry (PR 2)
- `caps` (from `devices/*.toml` `[capabilities]`, never a device name): `pausable` (Syntakt), `hold_for_stock` (DT2, set by the `Loader` from the stock-reload event)
- `pass`: the UI pass counter, only to break ties

Decision: `Idle`, `Probe(entry)`, `Start(entry)`, `Pause(running)` with `Start(entry)`, `Resume(running)`, `Cancel(entry)`, `Refuse(entry, Reason)`, `Hold(Reason)` (stock first, or the backing is not ready).

### 6.2 Rules, in order

1. Entries without a header are probed first, in class order (cheap: one sector).
2. A running job whose entry was cleared or replaced, or whose owner is gone, is cancelled.
3. The best candidate is the first of class A, then B, then C that is not Ready, Loading or already refused for the current room.
4. If the candidate does not fit: `Refuse(candidate, DoesNotFit)` and the next candidate is considered in the same decision (a small sample can still fit behind a big one that does not).
5. If nothing runs: `Start(candidate)`.
6. If a job runs and the candidate's class is higher: `Pause` and `Start` only if `pausable`; otherwise wait with the candidate at the head. A job of the same class is never paused. Exception, `supersede`: a newer ask for the very same entry cancels the running load and takes the new one.
7. A paused job resumes when no higher class candidate exists.
8. A class C candidate is skipped if starting it would leave class B short (4.3).
9. PR 2: a class A or B candidate that does not fit goes to the unload rule (section 8) before it is refused.

The same inputs give the same decision, so repeating a tick is harmless.

### 6.3 Pausing and cancel per device

| | Pause | Cancel | Supersede |
| --- | --- | --- | --- |
| Syntakt | at a chunk boundary: `ReadJob` stops filling, the ring drains, the reserved extent stays. Running a second load while the first holds an extent needs the peer to accept alternate writes for different entries **[O]**; if it does not, the fallback is cancel (release the extent) and start over later | `abandon` the job, `clear` the extent, keep the old sample (4.2) | cancel, then start |
| DT2 | none (one stock call) | only before the stock call started | wait for the running call, then drop the result |
| DN2 | none | at a 64 KiB read boundary **[O]** | cancel, then start |

## 7. What is in use

`InUse` feeds class B in PR 1 and the unload rule in PR 2. An entry is protected if any of these holds.

| Source | Meaning | Where the data comes from | Per device |
| --- | --- | --- | --- |
| Track SMP words | each track's current SMP value (the entry it plays on the next note) | the module publishes it in `Interest.tracks`; SMP is the module's parameter and its meaning is the module's | DT2 and DN2: `param_get(track, 0)` in the machine glue (finding 119 reads the selected track's Sound words by anchors; reading all tracks is **[O]**). Syntakt: the voice host's per-track entry **[O]** |
| Sample locks | any lock on SMP on any step of the current pattern's track, with or without a trig | a new read from the sequencer service, `dk_sequencer_locks(track, param) -> 128 values` (public contract **[Q3]**). DT2 storage is documented; DN2 and Syntakt layouts **[O]** | one scan of the lock lanes in the UI task on a pattern change and on a deliberate edit, not every pass (cost not measured **[O]**) |
| Sounding | a voice reads the entry now | the DSP drain ack already says "no voice reads the track any more" (`Env::drained`, `DRAIN_GUARD` 6000 ticks); the unload path closes the record and waits for it, so a sounding sample is not freed under a voice. The rule also protects an entry played within the last `frames / rate` seconds, counted in UI passes from `Recency`, so the unload is not even tried. Where note-on comes from is **[O]** (SHOT's note-on is in the DSP; the service does not see it today) | all |

A pattern change changes the lock set. PR 1 does not need the lock source (class B order uses track words only). PR 2 needs it; without it the rule falls back to "protect everything the module's tracks and recent notes name", which is safe but refuses more often **[Q3]**.

## 8. PR 2: unload to make room, protected (Em)

When class A or B cannot fit, `Scheduler` asks `Unloader` for a victim set:

1. Candidates are Ready entries that are not protected (section 7).
2. Order by least recently played, then least recently selected (`Recency.rank`).
3. Take victims one at a time until `run_if_released(victims)` is at least `need`. On DT2 the run grows only from the top of the append log, so most candidates give no gain and the rule usually finds no victim there; it uses `run_if_released`, so it stays device-neutral.
4. If no set makes room without a protected entry: `Refuse`, with the reason "IN USE" or "NO ROOM".

`Loader.unload(entry)` is one method: close the record, wait for the drain ack, release the PCM, state Unloaded (header and path kept). Repeating it on an Unloaded entry does nothing. If the drain guard expires, the entry stays Ready and the load that wanted its room is refused.

An unloaded entry is not forgotten: a later ask loads it back (class A) and, when memory allows, class C reloads it in the background. To avoid ping-pong between two class C entries, class C never triggers an unload; only A and B do.

Load-ahead (Em): when SMP is turned to entry `n`, `n` is class A and the neighbours `n - 1` and `n + 1` are class B-low (after the tracks' entries, before the rest), loaded only if they fit without unloading.

Open cost: DT2's append-log pool makes PR 2 weak there. If hardware shows that stock samples fill the pool, unloading on DT2 helps little and the answer is the refusal message Em asked for.

## 9. Recency

`Recency` holds two counters per entry in UI passes: `selected` on ask, `set` or SMP change, `played` on note-on. Where note-on comes from is **[O]**: the module sees it, the service does not. The simplest owner is the module publishing it with `Interest` (one call per pass with a changed set), so the service gets no new hook into the voice path. Recency is not saved; after a project load every entry starts at 0 and class B decides the order.

## 10. Interaction with stock

| Event | What happens to our entries | What the design does |
| --- | --- | --- |
| DT2 project load, boot, kit receive (`ReloadAllSamples`) | all ours are cleared (`dkpool_lost`), stock loads its own | Ready to Lost to HeaderKnown, held until stock finishes (4.6), then the classes. A second full load of everything is avoided by the hold |
| DT2 stock sample loaded after ours | the free figure shrinks | the next room check sees it; a waiting class C entry may become DoesNotFit |
| Syntakt peer restart | the heap is empty (epoch change) | all Ready to Lost, then the classes; no stock interaction in time |
| DN2 | none known | none; what stock queues on the worker besides sample loads is not known **[O]** |
| A project change reloads the module's pool | all entries are selected again | same path as a first restore: Empty, Queued, probe, classes |

## 11. What the UI shows

The row text is the chooser's (`sdk/src/chooser/logic.c`); the tail is the row's right part.

| State | Tail | Waveform | Other |
| --- | --- | --- | --- |
| Empty | `-` | none | |
| Queued | `QUEUED` | none | |
| HeaderKnown | `WAITING` and the length from the header (`S 1.2s`) | yes | the length is shown before the load |
| Loading | `LOADING 62%` (Syntakt and DN2 know the percent from cursor and frames; DT2 shows `LOADING...`) | yes, with a marker where loaded data ends where known | |
| Paused | `LOADING` (percent unchanged) | yes | |
| Ready | `S 1.2s` / `M 0.4s` | yes | |
| DoesNotFit | `!DOES NOT FIT` | yes | info text `NEED 3.2M FREE 1.1M`, `NO FREE SLOT` or (PR 2) `IN USE`; loads when room appears |
| Failed | `!MISSING`, `!READ ERROR`, `!BAD FORMAT`, `!TOO BIG` (as now) | none if the header is unknown | |
| Lost | `WAITING` (it is HeaderKnown at once) | yes | |
| Unloaded (PR 2) | `S 1.2s` with a mark, so loaded and unloaded differ **[Q7]** | yes | an SMP turn onto it plays nothing until loaded; the load is class A |

An SMP turn onto an entry that is not Ready plays silence today; with class A it loads at once and plays from the next note after READY. Play while loading is later (section 15).

## 12. Failure and repeat safety

| Case | Result |
| --- | --- |
| Power loss mid-load | a load saves nothing; the pool is empty at boot; the paths are in the module's settings. Safe |
| Card busy or read error | `ReadJob` returns the error; the entry is Failed(READ); the old sample is kept (4.2). A retry is a new `set` |
| Card pulled | same for the running job; `Probe` fails to NOT_FOUND |
| A module is unloaded mid-load | `Loader.cancel` for the client's entries: Syntakt `abandon` plus `clear`; DT2 and DN2 flag it and discard the result at completion. The table frees the client; `abandon` releases ring and lease, so nothing leaks |
| The same ask twice | no change (rules under the state table) |
| Backing lost mid-load | the job fails; the entry is Lost, not Failed, and is scheduled again |
| The file changed between probe and load | the stamp is compared at load start; a mismatch goes back to Queued |
| Drain guard expires on unload | the entry stays Ready; the load that wanted its room is refused |
| The pump takes too long in a pass | `CHUNKS_PER_STEP` bounds it; the ring answers LOADING and the same chunk is offered next pass |

## 13. Test plan

| Level | What | How |
| --- | --- | --- |
| Unit (host, fakes) | `Scheduler.decide`: class order, no same-class preemption, pause only if `pausable`, class C skipped when B would be short, same inputs same decision, DoesNotFit then the next candidate. `Unloader`: least recent first, never protected, none when no run can be made. `InUse`. `Room` fit by run and slots. The entry state table: every row of section 3, with repeats and with failures leaving the state as it was. `Pump` with a full ring. `ReadJob` pause and resume from the cursor, `abandon` releases the lease | `FakeRoom`, `FakeReader`, `FakeStore`, `FakeInterest`, pass counter; a table test over (state, event) to next state |
| Integration (built artifacts, no firmware) | the samples service with the Syntakt store host on the rig: probe, then a waveform window before READY; pause and resume of two loads if the peer takes alternate writes; replace with a refused reserve keeps the old sample. DT2 and DN2 adapters through the pool-core host tests: one job at a time, cancel before start, window without a handle | `pool-core.test.ts` and `window.test.ts` style host tests; the store integration test `samples-store-live` |
| Device (few, each justified by a firmware or hardware fact) | DT2: after a project load the stock samples are in and ours load into what is left (the order is a firmware fact); an oversize pick shows DoesNotFit and later loads. DN2: a pick during another load starts next. Syntakt: the UI answers keys while an 80 s sample loads (wait on the key's event), and a pick starts before the running load ends | named at the end of PR 1; no tags; one batched run |
| Hardware check list (one session at the end) | measured load rates on all three; UI feel during an 80 s load on Syntakt; DT2 project load with a full stock pool; the heap bounds read-back; the DT2 slot floor; a pick during a load on each device; SMP turn onto an unloaded entry (PR 2) | one real-device session |

Each test sits at the lowest level that sees it (AGENTS.md). Task wiring, constants and text are not tested.

## 14. Size and cost

| Part | Where | Estimate |
| --- | --- | --- |
| `Scheduler`, `InUse`, `Unloader`, `Recency`, `Demand` and the entry state, with host tests | `runtime/core/sdk`, services/samples | 3 days |
| `Probe`, header-first table states, window paths without a handle (DT2, DN2, Syntakt) | services/samples, both adapters (C) | 3 days |
| `ReadJob` and `Pump` on Syntakt, replace-keeps-old, pause | `store_pool/`, perhaps `peer-audio` | 3 to 5 days; 5 if the peer needs a swap-at-publish command (a shared interface: tell the other sessions) |
| Adapters: one job at a time, cancel points, `Room` | `dt2/pool.c`, `dn2/pool.c` | 2 days |
| DT2 stock hold (find the event) | adapter plus a measurement | 1 to 3 days |
| UI states and rows | `chooser/logic.c`, `picker.c` | 1 day |
| PR 2: unload, `run_if_released`, lock read, load-ahead | services/samples, sequencer service | 4 to 6 days |

PR 1 is about 10 to 14 days and PR 2 about 4 to 6 more. The old paths go in the same change: `reselect_all`, the Clear-first load phase, the adapters' request FIFOs and the `need > free` check in `Core::start`.

## 15. Phases, payoff and confidence

| Step | Content | Payoff | Confidence |
| --- | --- | --- | --- |
| 1a | Pure parts and entry state with host tests: `Scheduler`, `Room` seam, state table, order | the rules are proven before device code | high |
| 1b | Header-first: `Probe`, HeaderKnown, window without a handle, UI tail and waveform | visible gain on all devices, no I/O move yet | medium (DT2 window path) |
| 1c | Syntakt: card reads on the I/O task, `Pump`, replace-keeps-old, memory check, pause | no UI freeze; the data-loss bug is gone | medium (peer swap, interleaved writes unknown) |
| 1d | DT2 and DN2: one job at a time, memory check, DoesNotFit | order and "does not fit" on the other two devices | high |
| 1e | DT2 stock-first hold | no double load, no stock "POOL FULL" | low until the event is found |
| 2 | Unload rule, lock read, recency from the module, load-ahead | an SMP turn rarely meets a full pool | medium; weak on DT2 (append log) |

If the DT2 event is not found within its budget, 1e becomes its own PR after a measurement and PR 1 ships with the FIFO order and the live free figure (4.6).

Later, outline only, no estimate:
- Preload for a queued pattern change: the next pattern's tracks and locks become class B-low. The change can be cancelled by another pattern change, so the preload is cancellable and never unloads. Finding 196 reads the queued pattern on DT2; the other devices are **[O]**.
- Play while loading: the DSP would read a record still being filled, so it needs a published "frames valid so far" word that the DSP honours. Risks: a note past the frontier plays silence, pitch and loop through the frontier, a drain that waits on a load, and a change in how a sample sounds, which is Em's decision.

## 16. Open questions for Em

1. **Replace when the new sample does not fit next to the old one (4.2).** Strict (refuse, the old sample stays; recommended) or let the pick replace by clearing first (the old sample is lost by design, said on screen).
2. **DT2 "stock finished" event (4.6).** Spend 1 to 3 days finding one, and ship PR 1 with the FIFO order if it takes longer?
3. **Public calls.** `dk_sample_pool_want(h, entry)` (the ask), `dk_sample_pool_use(h, ...)` (the module publishes its track entries, recent notes) and a `dk_sequencer_locks` read. The alternative is the service deriving the track words itself. Recommendation: the module publishes, since it owns what SMP means. Each is a contract change, versioned per surface.
4. **Status code for DoesNotFit:** reuse `E_TOO_BIG` or add a code.
5. **DT2 slot floor (16 for all modules).** Keep it, or raise it after the test that sampler-follow-ups item 7 asks for?
6. **Class C on DT2.** Loading the rest of the pool in the background shares the stock worker and the stock pool, and can delay a stock load. Keep class C on DT2, or stop at class B there?
7. **Unloaded mark** on the row: a lower-case `s` or a word.
