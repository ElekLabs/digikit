# core/direct-jump

Optional. On the stock firmware a pattern picked while the sequencer plays waits for the end of the playing pattern and starts at step 1. With this adapter in the image and **SETTINGS > DIGIKIT > DIRECT JUMP** on, the pick switches on the next step and the new pattern goes on from the position the old one reached, as Direct Jump on the Analog Rytm. Off (the default) the change is the stock one. DT2 1.17 only; it is in no default patch set.

## How it works

The sequencer's tick interrupt (vector 121, [finding 161](../../../docs/findings/161-pattern-change.md)) stages a change on tick 2 of the last step of the pattern and applies it on tick 0 of the next step, from the requested start step (0). Three replace hooks (`ports/fw/seq.toml`, `src/jump.s`):

- `cf.seq.hook.change_test` (DT2 `0x400d8728`): with the switch on and exactly one request in the ring for another pattern (a pick; not a chain, a song object or a request that stops after the pattern) it stages the change now (site + 0x78), so it happens on the next step. Otherwise the stock end test runs.
- `cf.seq.hook.start_load` (`0x400d8a9c`): for that change the start step is the global step (already advanced) modulo the new length (the master length, below 2 the pattern length) instead of 0. The stock code then derives the global step and each track's start from it.
- `cf.seq.hook.reseat_tail` (`0x400d8ba6`): on a PER TRACK pattern each track's start is its old next step modulo its own length (the stock start is not taken modulo the track length).

The switch is one byte of `.bss` (`dj_on`, off at every boot). `direct_jump_ctl(key, val)` (key 0) sets it; the image's info table has `direct_jump_info` = { `direct_jump_ctl`, version 1 }. The DIGIKIT menu (system package) finds the entry by name, shows the DIRECT JUMP toggle only when it is there, applies the saved key `seq/direct_jump` (one byte, 1 on) when the boot builds the SETTINGS list, and saves the key on every change.

## Include it

```sh
mise run patch -- --firmware firmware/Digitakt_II_OS1.17.syx \
  --modules core/runtime,core/rows,core/dyndsp,core/ui,core/direct-jump \
  -o out/patch/digikit-dt2-jump.syx
```

## Scope

- A chain (several patterns picked at once), song mode and a request that stops after the pattern keep the stock change.
- A pick after tick 2 of a step changes on the step after the next (the change is staged on tick 2).
- The kit follows the pattern as the stock change does (the kit-follow flags are the stock ones).
- Tracks with a speed other than the pattern's keep the stock part-step delay of their start.

## Tests

`tests/direct-jump.device.test.ts`: the playing pattern, the global step and track 1's step are read where the firmware keeps them while it plays, and the trig reads of track 1 are probed (`cf.seq.fn.step_trig`). Off: the change comes at the end of the pattern, at step 0. On: within two steps of the pick, at the step after the last one played, and the next trigs come from the new pattern at that step. A PER TRACK pattern with a 5-step track 1 puts it at its old next step modulo 5. A card with `seq/direct_jump` = 1 boots with the switch on; YES on DIRECT JUMP turns it off and on. Device test because only the firmware shows it. The menu's row logic is host tested (`runtime/platform/ui/host/tests/menu.rs`, `direct_jump_*`).
