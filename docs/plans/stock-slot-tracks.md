# Machines that play the track's stock sample slot (DT2 1.17)

Status: plan, 2026-12-12. Owner: alexdorfler machines (freesample, nusample, later nusynth). Nothing here is built yet.

## Goal

A run-time machine plays the sample that knob D (the stock sample slot of the SRC page, Sound word 28) selects on its track, from the
project's own sample pool, as the stock sampler does. No per-module pool, no picker: the firmware's slot list stays the one list. The
per-module pool of API 1.5 (`<dk/sample/pool.h>`) stays for machines that need their own few samples (freesynth's PCM types).

## What the firmware does (static, DT2 1.17) [D]

- The DSP holds one record per slot at `0x257810 + slot * 0x14` (`dsp.voice.value.sample.slot_table`: start L, start R, length bytes per
  channel, rate, stereo byte at +16). PCM address = `0x8422b9c8` (`dsp.voice.value.sample.pool_base`) + block offset.
- `FUN_1c3f78` (slot info read, R4 = slot, R1 = destination) copies a slot's record, or the empty default at `0x25c914` for a slot
  `>= 0x401`. It has 10 callers. `FUN_1c2ac9` is the preview (fixed slot 0x400). `FUN_1c3bef` is a command loop: the slot comes in a
  ColdFire message (`R4 = DM(I2 - 3)`), so there is no per-track slot table in the DSP to read.
- The ColdFire cannot read the DSP table, but holds the same facts (finding 109): key array (word 0 = -1: slot free), slot to record
  map, record vector (+0x10 block offset, +0x14 extent), stereo flags. `core/sample-pool` already turns them into a
  `dkpool_handle` (`sp_geometry`) for slots it loads itself. PCM never moves while a slot stays loaded.
- `dk_debug_read_parameter(1, track, 28, &out)` (runtime import) reads a track's Sound word 28 from the live kit.

## Design

1. **Slot description (adapter).** `core/sample-pool` gets an optional symbol `dkpool_describe_slot(slot, dkpool_handle *out)`: lost
   when key word 0 is -1; else the record by the slot map, `sp_geometry` with the block, extent and stereo flag. The PCM length is not
   in those tables: take it from the stock per-slot length table (`0x405ba768`, finding 109 table 1; needs an anchor), or, as a
   fallback, from key word 2 (file bytes) minus the 64-byte header and the optional 16-byte trailer (at most 8 frames short).
2. **One shared track table (no pool client).** 16 records of the `dk_sample_pool_entry` layout plus 16 control sets, one per track,
   in a new DT2 DSP object of `core/sample-pool` (`_sp_trk_rec`, `_sp_trk_ctl`, zeroed), listed in core/dyndsp's import table
   (`DSP_IMPORT`, runtime/platform/dyndsp/src/cf/dyndsp-dt2.s) so run-time machines import them as they import `_dv_exp2`; the adapter's
   CF object names the same symbols as externs (as dyndsp's `_dd_exp2 = "_dv_exp2"`) and hands their addresses to the service. Machines index it
   with `DK_IN_W_TRACK` and keep the existing admission, epoch, acquire and release protocol (`sdk/dsp/sample/pool.inc`) unchanged.
3. **Owner (samples service, UI task).** Each tick, for each track: read word 28, describe the slot, and when slot or token changed,
   close the track's entry, wait until its readers drain, then publish the new record (the existing `Writes` queue). A stock reset
   (`dkpool_tick` already sees it) closes every entry.
4. **Machines.** freesample and nusample play the track's entry instead of a pool entry (one-shot, START, REVERSE as now); nusynth gets
   it later for the factory-PCM role. Their own pool, picker and click handler go; page 2 draws the track's slot and waveform.
5. **Preview.** After this: audition in the pool list and on page 2 through the stock preview path (slot 0x400, `FUN_1c2ac9`).

## Open items [O]

- The encoding of word 28 (slot id `bank << 7 | index`, or raw `<< 8`): read it in the emulator.
- Locking against the stock loader on the device (the emulator is single threaded).
- DN2: no stock pool to borrow; the shared table stays empty there (capability, not a device check).
