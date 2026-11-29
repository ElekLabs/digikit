# core/direct-jump

Optional. On the stock firmware a pattern picked while the sequencer plays waits for the end of the playing pattern and starts at step 1. With this adapter in the image and **SETTINGS > DIGIKIT > DIRECT JUMP** on, the pick switches on the next step and the new pattern goes on from the position the old one reached, as Direct Jump on the Analog Rytm. Off (the default) the change is the stock one. DT2 1.17 only; it is in no default patch set.

## How it works

The sequencer's tick interrupt (vector 121, [finding 161](../../../docs/findings/161-pattern-change.md)) stages a change on tick 2 of the last step of the pattern and applies it on tick 0 of the next step, from the requested start step (0); it reads the trigs of a step one tick after the step boundary. Three replace hooks (`ports/fw/seq.toml`, `src/jump.s`):

- `cf.seq.hook.apply_test` (DT2 `0x400d8852`, tick 0 of every step, after the global step advanced): with the switch on, nothing staged, a new request list (ring index -1: a pick, or a chain, the change has not taken yet), the ring as the request source now and next (no song object) and a first request for another pattern without the stop flag, it sends that pattern's program change and stages the change, so this step boundary applies it. The stock apply that follows peeks the ring again, so the latest pick wins. The new step's trigs are read on the next tick, from the new pattern.
- `cf.seq.hook.start_load` (`0x400d8a9c`): for that change the start step is the global step (already advanced) modulo the new length (the master length, below 2 the pattern length) instead of 0. The stock code then derives the global step and each track's start from it.
- `cf.seq.hook.reseat_tail` (`0x400d8ba6`): for that change every track starts on this step boundary, at the start step, or on a PER TRACK pattern at its old next step modulo its own length, with no part-step wait. The stock loop before the site derives the track starts with the old pattern's speeds, which is right for its start 0 only: with another start a track of a faster old pattern would start past its end.

The switch is one byte of `.bss` (`dj_on`, off at every boot). `direct_jump_ctl(key, val)` (key 0) sets it; the image's info table has `direct_jump_info` = { `direct_jump_ctl`, version 1 }. The DIGIKIT menu (system package) finds the entry by name, shows the DIRECT JUMP toggle only when it is there, applies the saved key `seq/direct_jump` (one byte, 1 on) when the boot builds the SETTINGS list, and saves the key on every change.

## Include it

```sh
mise run patch -- --firmware firmware/Digitakt_II_OS1.17.syx \
  --modules core/runtime,core/rows,core/dyndsp,core/ui,core/direct-jump \
  -o out/patch/digikit-dt2-jump.syx
```

## Scope

- A chain (several patterns picked at once) jumps to its first pattern at once; the rest of the chain plays at the pattern ends, as stock. Song mode and a request that stops after the pattern keep the stock change. Picking the playing pattern changes nothing.
- Latency: a pick plays from the next step. A pick in the one tick between a step boundary and that step's trig read (one sixth of a step) plays from the step after: worst case about one step and one tick.
- The kit follows the pattern as the stock change does (the kit-follow flags are the stock ones).
- A pattern's speed is taken one step after the change, as at a stock change (the first step of a 2x pattern after a 1x one lasts a 1x step).
- Not tested: song mode (left to the stock change: the request source must be the ring), chains, external clock, swing, hardware.

## Tests

`tests/direct-jump.device.test.ts`: the playing pattern, the global step and track 1's step are read where the firmware keeps them while it plays, and the trig reads of track 1 are probed (`cf.seq.fn.step_trig`). Off: the change comes at the end of the pattern, at step 0. On: within two steps of the pick, at the step after the last one played, and the next trigs come from the new pattern at that step. A PER TRACK pattern with a 5-step track 1 puts it at its old next step modulo 5. A card with `seq/direct_jump` = 1 boots with the switch on; YES on DIRECT JUMP turns it off and on. `tests/direct-jump-stress.device.test.ts` picks A/B rapidly (once a step, several a step, at random places in the step, the same pattern again, 16 against 12 steps, pattern 2 at 2x speed, PER TRACK) at 120 and 255 BPM and checks that every pick is queued, track 1's steps and the global step are continuous, never past the length and one step apart in sequencer time, every pick plays within one step of the next boundary, the last pick wins, and reports the tick interrupt's length. Device test because only the firmware shows it. The menu's row logic is host tested (`runtime/platform/ui/host/tests/menu.rs`, `direct_jump_*`).
