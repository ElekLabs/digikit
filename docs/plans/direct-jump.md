# Plan: DIRECT JUMP (core/direct-jump, a DIGIKIT setting)

Status: built on DT2 1.17 as an optional image adapter plus one DIGIKIT menu row; emulator device test and host tests pass. No hardware run yet. Not in any default patch set.
Sites, addresses and the stock change: [finding 161](../findings/161-pattern-change.md). Sources: `ports/fw/seq.toml`, `runtime/platform/direct-jump/`, `runtime/apps/digikit-menu/src/menu.c`, `runtime/core/src/rs/src/package/menu_link.rs`.
Marks: **[D]** read or measured once; **[O]** open. Nothing is **[V]**: a second agent must check the bytes first.

## 1. What it does

On the stock Digitakt II (1.17, and no earlier OS) a pattern picked while the sequencer plays waits for the end of the playing pattern and starts at step 1. There is no direct or temporary jump mode in the firmware or the manual.
DIRECT JUMP (SETTINGS > DIGIKIT, ON/OFF, default OFF) makes the pick switch on the next step and go on from the position the old pattern reached, as Direct Jump on the Analog Rytm. OFF is the stock behaviour, byte for byte the stock code path.

- Position: the new pattern's global step is the old global step (already advanced to the next step) modulo the new length (the master length, below 2 the pattern length). A 16-step pattern at step 13 picking a 12-step pattern goes on at step 2 (14 mod 12).
- PER TRACK patterns: each track goes on at its own old next step modulo its own new length, so polymetric tracks keep their phase.
- Kept stock: a chain (several patterns picked together), song mode, the same pattern picked again, a request that stops after the pattern, and the kit-follow rules of the stock change.

## 2. Why upstream has no hook for it

The stock change lives in the sequencer's tick interrupt (vector 121, `FUN_400d7b92`, 4704 bytes, unique strict hash `4d212ab6...`) **[D]**. No declaration in `ports/fw/` names the sequencer, the request ring or the play positions, and no service or adapter hooks the interrupt.
The SDK has no sequencer API. The feature needs firmware hooks inside the interrupt, so it is an image adapter like `core/plock-class-step`, not a service or a `.dkm`.

## 3. Sites (DT2 1.17) **[D]**

All in `FUN_400d7b92`, declared in a new subsystem file `ports/fw/seq.toml` (`seq`: the step interrupt, the pattern change and the play positions). Every declaration is `codegen = false`, so `dkfw` and the runtime object do not change.

| Declaration | Address | Bytes | What |
| --- | --- | --- | --- |
| `cf.seq.site.change_test` | `0x400d8728` (+0xb96) | `mvs.w master_len,d1` | tick 2 of a step, after the peek of the next request (d0 its pattern, d4 a song or chain object waits, entry at `0x64(sp)`); site + 0x78 stages the change |
| `cf.seq.site.start_load` | `0x400d8a9c` (+0xf0a) | `move.l start,d0` | tick 0 after a staged change: the start step the global step and the track starts are derived from |
| `cf.seq.site.reseat_tail` | `0x400d8ba6` (+0x1014) | `move.w d4,delay_mask` | end of the track start loop; the track steps still hold the old next steps |
| `cf.seq.value.*` | `0x4316501c` pattern, `0x43165130` master length, `0x43164f98` global step, `0x43164fe0` track steps, `0x43165066` track starts, `0x43165038` start, `0x431650a6` delay bits, `0x43158f90` request count | | `cf_literal` operands of the interrupt (the request count from the ring's peek `0x400d5a78`) |
| `cf.seq.fn.step_trig` | `0x400d6982` | | the scheduler's per-track step trig read (probed by the device test only) |

The three hooks are `replace` hooks with `tail = true`; the hook code redoes the displaced instruction itself. Registers: `regs.in` and `clobbers` in `seq.toml` were read from the code after each site (d1 is reloaded after the first site; d0, d1, d4, a0, a1 are dead after the second, d2 and d7 live; d0, d1, d2, d4, a0, a1 are dead after the third, a call follows).

## 4. Hook shape

`runtime/platform/direct-jump/src/jump.s`, one byte of `.bss` switch `dj_on` (0 at every boot) and one byte `dj_pend` that carries the decision from tick 2 to tick 0:

1. `change_test`: with `dj_on` set, `d4 == 0`, a pattern in d0 that is not the playing one, the request flag byte not 1 (stop after) and exactly one request in the ring, set `dj_pend = 1` and jump to site + 0x78 (the stock staging block). Otherwise redo the load and fall into the stock end test.
2. `start_load`: when `dj_pend == 1`, the start becomes `global step mod new length`; it is stored in the start word (the stock code reads it again for the per-pattern multiply) and returned in d0; `dj_pend = 2`.
3. `reseat_tail`: redo the store; when `dj_pend == 2`, clear it and, on a PER TRACK pattern, write each track's start as its old next step modulo its own length (the stock start is not taken modulo the track length).

The rest of the change (the ring advance, the kit, the MIDI program change, the trig scheduling across the change) is the stock code: the hooks only move the moment the stock change is staged and its start step. The scheduler then reads the new pattern's next step (device test, section 7).

## 5. The setting and its storage

- The switch: `direct_jump_ctl(key, val)` (key 0: val 0 off, 1 on; returns the old value) in `src/ctl.c`; the module exports `[[info]] direct_jump_info` = { `direct_jump_ctl`, version 1 } into the image's info table (`dkrt_info_table`, the same mechanism `core/sample-pool` and `core/rows` use).
- The UI: the DIGIKIT menu (system package) adds a fifth row, the toggle `DIRECT JUMP ON/OFF`, only when the info entry is in the image.
- Storage: the settings key `seq/direct_jump` (one byte, 1 on; unset is off) in the runtime's settings record (finding 63). `sdk/sdk.toml` gets the owner prefix `seq/` (`[[settings.key]]`, value `u8`, for the host readers).
- Boot: the menu's `dk_app_settings_rows` runs at the boot's SETTINGS list build; its first call reads the key and gives the switch the saved value (measured: the switch is on before SETTINGS is opened).
- Two package links outside the runtime ABI in `menu_link.rs`: `dk_app_info(name)` (`CoreApi::info` by FNV-1a of the name) and `dk_app_settings_get(key, out, cap)`, and the existing SDK import `dk_ui_menu_add_toggle`. The resident runtime does not change (its object differs only in `source_sha256`).

Alternatives considered: a runtime ABI entry (`dkrt_settings_get`, `dkrt_info`) in `abi.toml` changes the resident core and its goldens for one row; an SDK import with a handle (as `dk_sdhc_large_ctl`) needs the import in the runtime's `optional` list and so a runtime rebuild. The info entry keeps the adapter, the package and the resident core apart.

## 6. Risks and open items

- **[O]** Hardware: nothing has run on a Digitakt II. External MIDI clock (`FUN_40138f64() == 1` paths) and the swing table were not exercised in the emulator.
- **[O]** A pick that lands after tick 2 of a step changes one step later (the decision is made on tick 2, as the stock end test). At high tempo this is still the next or the second step.
- **[O]** Tracks whose speed differs from the pattern's keep the stock part-step delay of their start (`0x431650a6`, `0x43165086`); a track at 2x on a 1x pattern may play its first new step half a step late or early. Not measured.
- **[O]** Song mode and chains were not tested with the switch on (the hook leaves them to the stock change by the `d4` and request-count tests).
- **[O]** `0x431650d0..0x431650e4` (a second switch path with its own countdown, read in the interrupt) has no static writer; it is not used by a pick, but what writes it is unknown.
- The hooks run in the level-2 tick interrupt: about 20 instructions per tick when off, at most about 150 on the change tick (16 track divides on a PER TRACK pattern).
- DN2: not read. The Digitone II has its own sequencer build; the declarations are `devices = ["dt2"]`.
- Port: a future DT2 OS moves the sites; the strict hash of `FUN_400d7b92` then no longer resolves and the module is refused for that port (no silent misplacement).

## 7. Tests

- Device test `runtime/platform/direct-jump/tests/direct-jump.device.test.ts` (`pnpm nx:pilot run core/direct-jump:test-device--dt2`, image set `jump`, about 1 minute): the playing pattern, the global step and track 1's step are sampled every 10 emulated ms while it plays, and the trig reads of track 1 are probed. Off: a pick at step 5 changes 1375 ms later, at step 0. On: 140 ms after the pick, step 5 -> 6, trig reads pattern 1 step 5 then pattern 2 step 6. PER TRACK with a 5-step track 1: global 8 -> 9, track 1 to step 4. A card with `seq/direct_jump = 1` boots with the switch on; YES on the row toggles it, and the record write lands in settings copy B.
- Host tests `runtime/platform/ui/host/tests/menu.rs` `direct_jump_*`: the row only with the module, the saved key applied once, YES sets the switch and puts the key.
- Not covered: audio (the test runs without the SHARC), song mode, external clock.
