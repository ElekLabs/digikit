# Peak window and overview jobs on the Syntakt: where the time goes

The samples service counts peaks (overview of an entry, window of a zoom) from the entry's card file in a job on the runtime's I/O task (`services/samples/src/pool/store_pool/window.rs`, `runtime/core/src/rs/src/worker.rs`). Measured in the emulator on a Syntakt (OS 1.42) with a card trace (`DIGI_CARD_TRACE=1`, [instrumentation](../INSTRUMENTATION.md)) and the job's `PEAK_JOB` log; 80 s stereo file (15.4 MB), one job at a time. Times are the emulator's clock (`elapsed`; about the real ColdFire time: 264 MHz at CPI 1.4, 190 M instructions a second), not the guest instruction count, which is 1.44 times larger. The emulator moves card data in no time: card time is added below from finding 126 and is **[D]**, not measured on this device.

## A run of 8 sectors does not fail **[V]** (emulator)

The report that 8 or 16 sectors end the window job without a window was not reproduced. With `RUN_SECTORS` 8 every job of an 80 s stereo file (the whole-file overview, 24 zoom windows, two loads running) ended with status 0 (`PEAK_JOB` logged for every job), the card trace shows 5983 reads of 4096 bytes, and the device test `wave-detail` passes. The faster times reported for 8 were not failures: a run's size does not change the time per byte (below), so 4 and 8 sectors take the same time in the emulator, and the 9.0 s and 0.15 s of the earlier table cannot both come from the run size. What the store takes is checked by a unit test over the fake (`runs_stay_inside_the_extent_for_any_start_and_any_file_end`): the fake now has the store's contract (aligned buffer, 1 to 128 sectors, all inside the file's extent, `E_RANGE` otherwise), and the test sweeps both channel counts, file lengths that end just before, on and after a sector edge, and windows that start at every offset of a sector and end at the file's last frame. **[O]** a real card may still refuse a command size; the constant is one line.

## The time of one job (80 s stereo, before) **[V]**

One run of 4 KiB of PCM (1024 stereo frames) took 2.07 ms between two reads of the card trace, 1.23 ms inside a flight and 0.8 ms waiting:

| part | per run of 4 KiB | share |
|---|---|---|
| counting the PCM (`Fold::feed`, one frame at a time, a seek and two bounds-checked widenings each) | 1.23 ms (about 57 instructions a byte) | 59 % |
| waiting for the next UI pass: the I/O flight ended after one 10 ms budget and the job was submitted again by the next pass of the UI task | 0.84 ms | 41 % |
| the card read, lease, lock | under 0.05 ms in the emulator (no transfer time); on a card about 0.5 ms a command and 0.23 ms a 4 KiB (finding 126: 13.8 MB/s at 32 KiB, 15.6 MB/s at 64 KiB commands) | not in the emulator |

2 KiB runs took exactly half the time between reads (0.89 ms): the cost is per byte, the fixed cost per run is below measuring.

## Changes

- The I/O flight goes on by itself: a job that asks for more, with no other job of the queue waiting, is run again by the I/O task after every other runnable I/O job (the project store's) has had a turn; the UI pass between two budgets is gone. The stock worker (Digitakt II, Digitone II) keeps one budget a submit.
- `Fold::feed` folds the frames of one column in one pass over their values.

Per run of 4 KiB after: 0.46 ms on average (0.53 ms between two reads of a flight), all of it counting: 8.9 MB/s of PCM against 2.0 MB/s before. Idle window of 2.7 MB: 1.37 s before, 0.31 s after.

| job (emulator clock) | before | after | on a card, added |
|---|---|---|---|
| overview of 1 s mono (88 KB, 22 runs) | 46 ms | 10 ms | 17 ms |
| overview of 5 s stereo (0.88 MB, 234 runs) | 0.48 s | 0.11 s | 0.18 s |
| overview of 80 s stereo (15.4 MB, 3750 runs) | 7.8 s | 1.7 s | 2.9 s |
| first zoom of 80 s stereo (2.7 MB, 663 runs) | 1.4 s | 0.31 s | 0.5 s |
| deep zoom (14 runs and fewer) | 30 ms | 6 ms | 11 ms |

The before column is 2.07 ms a run (measured idle, 468 runs); the measured overview of the 80 s file while a load ran was 10 s (9.0 s reported). The card column is 0.77 ms a run of 8 sectors, an estimate from finding 126.

## What a user waits for

After, with the card's time added (80 s stereo): SMP to a loaded sample that has no overview yet: 1.7 s + 2.9 s; first zoom: 0.3 s + 0.5 s; deep zoom: not noticeable. 1 s mono and 5 s stereo: under 0.3 s each step. What still costs seconds: the overview of a long file that no load fed. Open: keep the 512 bins with the pool entry (2 KiB an entry, 32 KiB for 16 entries) and feed them from the load, which reads every sector anyway: the overview job would go; not built.

## Load and save at the same time **[D]**

A project save or any other I/O job runs one step in every round of the flight (host test `a_store_job_is_not_held_back_by_a_long_job`); a queued job of the queue ends the flight at its budget (`a_queued_job_ends_the_flight_at_its_budget`). A sample load (UI task) of the 80 s file took 22.6 s (first load, before) and 22.7 s (after) with the overview or windows of the other build running at the same time in part, and 23.7 s for the second load in both builds (before: with a 14 s overview job beside it; after: with the zoom windows from the 15th second): no difference in the emulator, where a load's cost is its own counting. On a card the lock is held for the transfer of a run (about 1 ms): not measured **[O]**.
