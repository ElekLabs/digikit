# Plan: DIRECT JUMP (core/direct-jump, a DIGIKIT setting)

Status: built on DT2 1.17 as an optional image adapter plus one DIGIKIT menu row; emulator device tests (including a rapid-pick stress test) and host tests pass. No hardware run yet. Not in any default patch set.
Sites, addresses and the stock change: [finding 161](../findings/161-pattern-change.md). Sources: `ports/fw/seq.toml`, `runtime/platform/direct-jump/`, `runtime/apps/digikit-menu/src/menu.c`, `runtime/core/src/rs/src/package/menu_link.rs`.
Marks: **[D]** read or measured once; **[O]** open. Nothing is **[V]**: a second agent must check the bytes first.

## 1. What it does

On the stock Digitakt II (1.17, and no earlier OS) a pattern picked while the sequencer plays waits for the end of the playing pattern and starts at step 1. There is no direct or temporary jump mode in the firmware or the manual.
DIRECT JUMP (SETTINGS > DIGIKIT, ON/OFF, default OFF) makes the pick switch on the next step and go on from the position the old pattern reached, as Direct Jump on the Analog Rytm. OFF is the stock behaviour, byte for byte the stock code path.

- Position: the new pattern's global step is the old global step (already advanced to the next step) modulo the new length (the master length, below 2 the pattern length). A 16-step pattern at step 13 picking a 12-step pattern goes on at step 2 (14 mod 12).
- PER TRACK patterns: each track goes on at its own old next step modulo its own new length, so polymetric tracks keep their phase.
- Rapid picks: every pick plays from the next step boundary, wherever in the step it came; picks faster than a step collapse to the latest one (the last pick wins).
- A chain (several patterns picked together) jumps to its first pattern at once and then plays on as stock (the rest at the pattern ends).
- Kept stock: song mode, a request that stops after the pattern, and the kit-follow rules of the stock change. Picking the playing pattern changes nothing.

## 2. Why upstream has no hook for it

The stock change lives in the sequencer's tick interrupt (vector 121, `FUN_400d7b92`, 4704 bytes, unique strict hash `4d212ab6...`) **[D]**. No declaration in `ports/fw/` names the sequencer, the request ring or the play positions, and no service or adapter hooks the interrupt.
The SDK has no sequencer API. The feature needs firmware hooks inside the interrupt, so it is an image adapter like `core/plock-class-step`, not a service or a `.dkm`.

## 3. Sites (DT2 1.17) **[D]**

All in `FUN_400d7b92`, declared in a new subsystem file `ports/fw/seq.toml` (`seq`: the step interrupt, the pattern change and the play positions). Every declaration is `codegen = false`, so `dkfw` and the runtime object do not change.

| Declaration | Address | Bytes | What |
| --- | --- | --- | --- |
| `cf.seq.site.apply_test` | `0x400d8852` (+0xcc0) | `tst.l staged` | tick 0 of a step, after the global step advanced; when staged, the stock apply peeks the ring again into `0x64(sp)` and switches to that request |
| `cf.seq.site.start_load` | `0x400d8a9c` (+0xf0a) | `move.l start,d0` | tick 0 after a staged change: the start step the global step and the track starts are derived from |
| `cf.seq.site.reseat_tail` | `0x400d8ba6` (+0x1014) | `move.w d4,delay_mask` | end of the track start loop; the track steps still hold the old next steps |
| `cf.seq.value.*` | `0x4316501c` pattern, `0x43165130` master length, `0x43164f98` global step, `0x43164fe0` track steps, `0x43165066` track starts, `0x43165038` start, `0x431650a6` delay bits, `0x43165128` staged, `0x4316513c` / `0x43165140` request source and next source, `0x43158f8c` ring index, `0x43158f7c` sequencer clock | | `cf_literal` operands of the interrupt (the ring index from the ring's peek `0x400d5a78`) |
| `cf.seq.fn.program_change` | `0x400d5b3e` | | the MIDI program change the stock staging sends |
| `cf.seq.fn.step_trig`, `request_patterns`, `tick` | `0x400d6982`, `0x400d7712`, `0x400d7b92` | | the per-track step trig read, the pick writer, the interrupt entry (`rte` at +0x1248): probed by the device tests only |

The three hooks are `replace` hooks with `tail = true`; the hook code redoes the displaced instruction itself. Registers: `regs.in` and `clobbers` in `seq.toml` were read from the code after each site (d0, d1, d2, a0, a1 are written before they are read after the first, d3, d4 live, and the `beq.w` after it needs the flags of `tst.l staged`; d0, d1, d4, a0, a1 are dead after the second, d2 and d7 live; d0, d1, d2, d4, a0, a1 are dead after the third, a call follows).

## 4. Hook shape

`runtime/platform/direct-jump/src/jump.s`, one byte of `.bss` switch `dj_on` (0 at every boot) and one byte `dj_pend` that carries the decision from tick 2 to tick 0:

1. `apply_test` (tick 0 of every step): with `dj_on` set, nothing staged, the ring index -1 (a request list the change has not taken: a fresh pick or chain), the request source equal to its next source (no song object waiting) and a first request for another pattern without the stop flag (peeked into `0x64(sp)` through the source's slot 1), send its program change (`cf.seq.fn.program_change`, as the stock staging does), set `staged` and `dj_pend = 1`, then redo `tst.l staged` for the branch that follows. The stock apply peeks the ring again, so the latest pick wins.
2. `start_load`: when `dj_pend == 1`, the start becomes `global step mod new length`; it is stored in the start word (the stock code reads it again for the per-pattern multiply) and returned in d0; `dj_pend = 2`.
3. `reseat_tail`: redo the store; when `dj_pend == 2`, clear it and, on a PER TRACK pattern, write each track's start as its old next step modulo its own length (the stock start is not taken modulo the track length).

The rest of the change (the ring advance, the kit, the trig scheduling across the change) is the stock code: the hooks only stage the stock change at the next step boundary and set its start step. The interrupt reads a step's trigs on the tick after the boundary, so the new pattern's next step is read and played (device test, section 7).

The first build staged on tick 2 (the stock end test's tick, `0x400d8728`) and needed exactly one request in the ring: a pick after tick 2 waited one more step, and a chain never jumped. The tick-0 site replaces it.

## 5. The setting and its storage

- The switch: `direct_jump_ctl(key, val)` (key 0: val 0 off, 1 on; returns the old value) in `src/ctl.c`; the module exports `[[info]] direct_jump_info` = { `direct_jump_ctl`, version 1 } into the image's info table (`dkrt_info_table`, the same mechanism `core/sample-pool` and `core/rows` use).
- The UI: the DIGIKIT menu (system package) adds a fifth row, the toggle `DIRECT JUMP ON/OFF`, only when the info entry is in the image.
- Storage: the settings key `seq/direct_jump` (one byte, 1 on; unset is off) in the runtime's settings record (finding 63). `sdk/sdk.toml` gets the owner prefix `seq/` (`[[settings.key]]`, value `u8`, for the host readers).
- Boot: the menu's `dk_app_settings_rows` runs at the boot's SETTINGS list build; its first call reads the key and gives the switch the saved value (measured: the switch is on before SETTINGS is opened).
- Two package links outside the runtime ABI in `menu_link.rs`: `dk_app_info(name)` (`CoreApi::info` by FNV-1a of the name) and `dk_app_settings_get(key, out, cap)`, and the existing SDK import `dk_ui_menu_add_toggle`. The resident runtime does not change (its object differs only in `source_sha256`).

Alternatives considered: a runtime ABI entry (`dkrt_settings_get`, `dkrt_info`) in `abi.toml` changes the resident core and its goldens for one row; an SDK import with a handle (as `dk_sdhc_large_ctl`) needs the import in the runtime's `optional` list and so a runtime rebuild. The info entry keeps the adapter, the package and the resident core apart.

## 6. Risks and open items

- **[O]** Hardware: nothing has run on a Digitakt II. External MIDI clock (`FUN_40138f64() == 1` paths) and the swing table were not exercised in the emulator.
- Latency **[D]**: a pick plays from the next step. A pick in the one tick between a step boundary and that step's trig read plays from the step after, so the worst case is one step and one tick (146 ms at 120 BPM, 69 ms at 255 BPM). A tick-1 switch would cut that window but plays a step whose trigs were already read from the old pattern; not done.
- **[O]** The ring is written by the UI task (`FUN_400d7712`) and read by the interrupt, as on stock; no torn request was seen in the stress test.
- **[O]** Tracks whose speed differs from the pattern's keep the stock part-step delay of their start (`0x431650a6`, `0x43165086`); a track at 2x on a 1x pattern may play its first new step half a step late or early. Not measured.
- **[O]** Song mode and chains were not tested with the switch on (song mode is left to the stock change by the request-source test; a chain jumps to its first pattern).
- **[O]** `0x431650d0..0x431650e4` (a second switch path with its own countdown, read in the interrupt) has no static writer; it is not used by a pick, but what writes it is unknown.
- Cost **[D]**: the tick interrupt measures 685 instructions per tick (median) with the switch off and on (the hooks add about 6 instructions on tick 0, off or idle), and at most 3091 (off, idle) against 4600 to 4900 on a change tick (the stock change itself, the peek, the program change and 16 track divides on a PER TRACK pattern): about 19 microseconds at 264 MHz, once per step.
- DN2: not read. The Digitone II has its own sequencer build; the declarations are `devices = ["dt2"]`.
- Port: a future DT2 OS moves the sites; the strict hash of `FUN_400d7b92` then no longer resolves and the module is refused for that port (no silent misplacement).

## 7. Tests

- Device test `runtime/platform/direct-jump/tests/direct-jump.device.test.ts` (`pnpm nx:pilot run core/direct-jump:test-device--dt2`, image set `jump`, about 1 minute): the playing pattern, the global step and track 1's step are sampled every 10 emulated ms while it plays, and the trig reads of track 1 are probed. Off: a pick at step 5 changes 1375 ms later, at step 0. On: 140 ms after the pick, step 5 -> 6, trig reads pattern 1 step 5 then pattern 2 step 6. PER TRACK with a 5-step track 1: global 8 -> 9, track 1 to step 4. A card with `seq/direct_jump = 1` boots with the switch on; YES on the row toggles it, and the record write lands in settings copy B.
- Host tests `runtime/platform/ui/host/tests/menu.rs` `direct_jump_*`: the row only with the module, the saved key applied once, YES sets the switch and puts the key.
- Stress test `runtime/platform/direct-jump/tests/direct-jump-stress.device.test.ts` (`pnpm nx:pilot run core/direct-jump:test-device--direct-jump-stress--dt2`, about 4 minutes): A/B picks once a step (16), several a step (12, back to back), at random places in the step (24), the same pattern again (7), 16 against 12 steps, PER TRACK with a 5-step track 1, at 120 and 255 BPM (the tempo is raised with TEMPO and encoder A). Probed: every pick (`cf.seq.fn.request_patterns`), every trig read of track 1 with the global step and the sequencer clock, and the interrupt's entry and `rte`. Result **[D]**: every pick queued; track 1's steps and the global step continuous (each read the step after the last, wrapped by the old and the new length; on PER TRACK the track's own step) and exactly 6 ticks apart (no doubled or skipped step); 90 of 99 picks that changed the pattern played from the next step, 9 from the one after (the window above); the last pick always played at the end and the ring index was consumed; no fault.
- Not covered: audio (the tests run without the SHARC; the trig reads are the proxy for doubled or missed trigs), song mode, external clock, 300 BPM (the encoder loop reached 255).
