# Plan: DIRECT JUMP (core/direct-jump, a DIGIKIT setting)

Status: built on DT2 1.17 as an optional image adapter plus one DIGIKIT menu row. Emulator device tests (a function test and a rapid-pick stress test) and host tests pass. No hardware run yet. In no default patch set.
Written against origin/main `33d09f38` (runtime 0.13.4). The stock change, the addresses and the measurements are in [finding 161](../findings/161-pattern-change.md).
Marks follow [AGENTS.md](../../AGENTS.md): **[D]** read or measured once, **[O]** open. Nothing is **[V]**: a second agent must check the bytes first.

## 1. Problem

On the stock Digitakt II (OS 1.17 and every earlier OS) a pattern picked while the sequencer plays waits for the end of the playing pattern and starts at step 1. The firmware has no direct or temporary jump mode and the manual names none **[D]**. The Analog Rytm has one (Direct Jump): the pick switches at once and the new pattern goes on from the position the old one reached. Players use it to cut between variations of a pattern without losing the bar.

## 2. What this adds

SETTINGS > DIGIKIT > DIRECT JUMP, ON or OFF, default OFF, saved on the +Drive. OFF takes the stock code path (the hooks fall through after a test of one byte).

With ON, a pick while the sequencer plays:

- switches on the next step boundary, wherever in the step the pick came;
- goes on at the old global step (already advanced to the next step) modulo the new length (the master length, below 2 the pattern length). A 16-step pattern at step 13 that picks a 12-step pattern goes on at step 2 (14 mod 12);
- on a PER TRACK pattern puts each track at its own old next step modulo its own length, so polymetric tracks keep their phase;
- collapses picks that come faster than a step to the latest one;
- jumps to the first pattern of a chain (several patterns picked together); the rest of the chain plays at the pattern ends, as stock.

Kept stock with ON: song mode, a request that stops after the pattern, a pick of the playing pattern (nothing to jump to), the kit-follow rules, the MIDI program change (sent when the change is staged, as stock), and a pattern's speed, which the firmware takes one step after any change (section 6).

## 3. Why in digikit, and why as an image adapter

- The change lives in the sequencer's tick interrupt (vector 121, `FUN_400d7b92`, 4704 bytes) **[D]**. Before this branch no declaration in `ports/fw/` named the sequencer, the request ring or the play positions, and the SDK has no sequencer API, so a `.dkm` module or a service cannot do it.
- It needs three replace hooks inside the interrupt. That is the shape of an image adapter (`runtime/platform/<name>`, role `adapter`, `[[op]] op = "hook"` on declared sites, `[[claim]]` per site), as `core/introblank` or `core/health`.
- It is optional and off by default: the module is in no default patch set, and with it in the image the switch is off until the user turns it on.
- The declarations it adds (`ports/fw/seq.toml`) are the first map of the sequencer for other work (a tempo read, a step position for machines).

## 4. Interface

Nothing is added to the run-time module SDK (`sdk/include`, the imports table) and the runtime's version does not change.

| What | Where | Contract |
| --- | --- | --- |
| The module | `runtime/platform/direct-jump`, id `core/direct-jump` 0.1.0, `ports = ["dt2-1.17"]`, `experimental` | Three hooks and one object in `cf.expansion`; 2 bytes of `.bss` |
| The switch | `uint32_t direct_jump_ctl(uint32_t key, uint32_t val)` (`src/ctl.c`) | Key 0: `val` 0 off, 1 on, another value changes nothing; returns the old value. Other keys return 0. RAM only, off at every boot |
| The info entry | `[[info]] direct_jump_info` = { address of `direct_jump_ctl`, version 1 } | In the image's info table (`dkrt_info_table`), found by the FNV-1a hash of its name, as the entries of `core/sample-pool` and `core/rows`. A reader checks `version >= 1` |
| The settings key | `seq/direct_jump`, one byte, 1 on, unset or 0 off | In the runtime's settings record (finding 63). `sdk/sdk.toml` gets the owner prefix `seq/` (`[[settings.key]]`, value `u8`) for the host readers (`gen_sdk.rs`, `tools/device/dkproto.py`) |
| The menu row | `runtime/apps/digikit-menu/src/menu.c`, toggle `DIRECT JUMP` after MODULES | Shown only when the info entry is in the image. A change sets the switch at once and saves the key. The first SETTINGS list build of the boot applies the saved key (measured: the switch is on before SETTINGS is opened) |
| Two package links | `dk_app_info(name)`, `dk_app_settings_get(key, out, cap)` in `runtime/core/src/rs/src/package/menu_link.rs` | Links of the system package for its menu part, outside the runtime ABI: `CoreApi::info` and `CoreApi::settings_get`. The resident runtime does not change (its object differs only in `source_sha256`) |

## 5. Firmware sites (DT2 1.17) **[D]**

All in `FUN_400d7b92` (`0x400d7b92`, strict hash `4d212ab6420be8a7db776f2f5c8073e2`, unique on dt2-1.17), declared in the new subsystem file `ports/fw/seq.toml` (`seq`). Every value and function is `codegen = false`, so `dkfw` and the runtime object do not change. A rule is the function hash plus an offset, so a new OS either resolves the same code or refuses the module.

| Declaration | Address (offset) | Stock bytes | What |
| --- | --- | --- | --- |
| `cf.seq.site.apply_test` | `0x400d8852` (+0xcc0) | `tst.l staged` (6) | Tick 0 of a step, after the global step advanced. When staged, the stock apply peeks the ring again into `0x64(sp)` and switches to that request |
| `cf.seq.site.start_load` | `0x400d8a9c` (+0xf0a) | `move.l start,d0` (6) | Tick 0 after a staged change: the start step from which the global step and the track starts are derived |
| `cf.seq.site.reseat_tail` | `0x400d8ba6` (+0x1014) | `move.w d4,delay_mask` (6) | End of the track start loop; the track steps still hold the old next steps |
| `cf.seq.value.pattern`, `master_len`, `step`, `track_step`, `track_start`, `start`, `delay_mask`, `staged` | `0x4316501c`, `0x43165130`, `0x43164f98`, `0x43164fe0`, `0x43165066`, `0x43165038`, `0x431650a6`, `0x43165128` | | `cf_literal` operands of the interrupt |
| `cf.seq.value.request_source`, `request_next`, `request_ring`, `request_index` | `0x4316513c`, `0x43165140`, `0x402a1bf8`, `0x43158f8c` | | The request object now and next, the ring's own object value (the immediate the stock code compares the source with at `0x400d8a4a`), the ring index (operand of the ring's peek `0x400d5a78`, hash `65bfbce4...`) |
| `cf.seq.fn.program_change` | `0x400d5b3e` | | The MIDI program change the stock staging sends |
| `cf.seq.fn.step_trig`, `request_patterns`, `tick`, `cf.seq.value.clock` | `0x400d6982`, `0x400d7712`, `0x400d7b92`, `0x43158f7c` | | Read or probed by the device tests only |

The hooks are `replace` hooks with `tail = true`; each redoes the displaced instruction. `regs.in` and `clobbers` in `seq.toml` were read from the code after each site: after the first, d0, d1, d2, a0, a1 are written before they are read, d3 and d4 are live, and the `beq.w` that follows needs the flags of `tst.l staged`; after the second, d0, d1, d4, a0, a1 are dead and d2 and d7 live; after the third, d0, d1, d2, d4, a0, a1 are dead (a call follows).

## 6. Hook behaviour

`runtime/platform/direct-jump/src/jump.s`. `dj_on` is the switch; `dj_pend` carries the choice through one change (1 staged, 2 started). The three sites run in one pass of tick 0 and no branch from outside enters the change code between them **[D]**, so `dj_pend` never outlives the tick that set it; the first hook clears it on entry.

1. `apply_test` (tick 0 of every step). It stages a change when all of these hold: the switch is on; nothing is staged; the ring index is -1 (a request list the change has not taken: a fresh pick or chain); the request source equals the next source and is the ring (`request_ring`; another value is a song object, which keeps the stock change); the first request, peeked into `0x64(sp)` through the ring's slot 1, names another pattern than the playing one and has no stop flag. Staging is what the stock tick-2 code does: the program change (`cf.seq.fn.program_change`) and `staged = 1`; the pending start and end words that the stock staging also writes are always 0 and -1 (no code of the image stores another value **[D]**). The hook then redoes `tst.l staged`. The stock apply peeks the ring again, so the request it switches to is the one the hook saw (the interrupt is not interrupted by the UI task that writes the ring).
2. `start_load`. For that change the start is `global step mod new length`, stored in the start word (the stock code reads the word again) and returned in d0.
3. `reseat_tail`. For that change every track starts on this boundary: at the start step, or on a PER TRACK pattern at its old next step modulo its own length. The part-step waits are set to 0 and the delay bits are left as they were, which is what a stock change (start 0) leaves. This replaces the result of the stock loop before the site: it derives each track's start as `ceil(start * ticks per step / the track's ticks per step)` with the old pattern's speeds, which is right for the stock start 0 only **[D]**. With a start other than 0 and a pattern or track at another speed it would give a scaled step, past the end of the track when the old pattern was faster.

Everything else is the stock change: the ring advance, the kit, the trig scheduling. The interrupt reads a step's trigs on the tick after the boundary, so the new pattern's step is read and played. The firmware takes a new pattern's speed one step late at any change, stock or jump (the first step of a 2x pattern after a 1x one lasts a 1x step; stress test, the stock run shows the same) **[D]**.

## 7. Cost **[D]**

- CPU: the tick interrupt measures 685 instructions a tick (median) with the switch off and on. The first hook adds about 7 instructions on tick 0 of a step when off or idle. A change tick takes up to about 4800 instructions (stock change tick without the module: about 3100 idle maximum; the change itself, the peek, the program change and 16 track starts with a divide each on a PER TRACK pattern): about 18 microseconds at 264 MHz, once per pick.
- Memory: 2 bytes of `.bss`, one object in `cf.expansion` (`build/direct-jump.dko.json`), 8 bytes more interrupt stack on a change tick.
- Image: three 6-byte sites.

## 8. Risks and open items

- **[O]** Hardware: nothing has run on a Digitakt II. External MIDI clock (the `FUN_40138f64() == 1` paths) and swing were not exercised in the emulator.
- **[O]** Song mode is guarded by reading (the source must be the ring), not by a test: no device test builds a song. Chains jump to their first pattern by the same rule as a pick; no test picks a chain.
- Latency **[D]**: a pick plays from the next step. A pick in the one tick between a step boundary and that step's trig read plays from the step after, so the worst case is one step and one tick (146 ms at 120 BPM, 69 ms at 255 BPM). A switch on tick 1 would cut that window but would play a step whose trigs were read from the old pattern; not done.
- **[O]** PER TRACK with a track at another speed than its pattern: its countdown to the reseat is the stock one (more than one tick for a faster track), so its old next step may be one behind when it is applied. Not measured.
- **[O]** `0x431650d0..0x431650e4` (a second switch path with its own countdown, read at the head of the interrupt) has no static writer; a pick does not use it.
- DN2: not read. The Digitone II has its own sequencer build; the declarations are `devices = ["dt2"]` and the module's `ports` name DT2 only. The menu row keys on the info entry, not on a device.
- Port: a future DT2 OS moves the sites; the strict hash of `FUN_400d7b92` then no longer resolves and the module is refused for that port.

## 9. Tests

| Check | Command | Covers |
| --- | --- | --- |
| Function test (DT2 emulator, about 1 min) | `pnpm nx:pilot run core/direct-jump:test-device--direct-jump--dt2` | Off: a pick at step 5 changes at the end of the pattern, at step 0. On: the change is the next step boundary, global step 4 -> 5, the trig reads go from pattern 1 step 4 to pattern 2 step 5. PER TRACK with a 5-step track 1: global 7 -> 8, track 1 at step 3. A card with `seq/direct_jump = 1` boots with the switch on; YES on the row toggles it |
| Stress test (DT2 emulator, about 5 min) | `pnpm nx:pilot run core/direct-jump:test-device--direct-jump-stress--dt2` | A/B picks once a step, several a step, at random places in the step, the same pattern again; 16 against 12 steps; pattern 2 at 2x speed; PER TRACK; at 120 and 255 BPM. Probed: every pick, every trig read of track 1 with the global step and the sequencer clock, the interrupt's entry and `rte` |
| Menu row (host) | `pnpm nx:pilot run dkui-host:rust-tests` (`runtime/platform/ui/host/tests/menu.rs`, `direct_jump_*`) | The row only with the module, the saved key applied once, YES sets the switch and puts the key |

Stress result **[D]**: every pick queued; track 1's steps and the global step continuous (each read is the step after the last, wrapped by the old and the new length; on PER TRACK the track's own step), never past the length, and one step apart in sequencer ticks; 123 of 138 picks that changed the pattern played from the next step and 15 from the one after (the window in section 8); the last pick played at the end and the ring index was consumed; no fault. The same checks pass over a stock change (switch off) between the 1x and the 2x pattern.

Device tests because only the firmware shows it (the ring, the interrupt and the trig reads are firmware code). Not covered: audio (the tests run without the SHARC; the trig reads stand for doubled or missed trigs), song mode, chains, external clock, tempos above 255 BPM.

## 10. Alternatives considered

- Staging on tick 2 (the stock end test's site, `0x400d8728`): the first build. A pick after tick 2 waited one more step, and it needed exactly one request in the ring, so a chain never jumped. Replaced by the tick-0 site.
- A runtime ABI entry (`dkrt_settings_get`, `dkrt_info` in `abi.toml`) for the menu: changes the resident core and its goldens for one row.
- An SDK import with a handle (as `dk_sdhc_large_ctl`): needs the import in the runtime's `optional` list and so a runtime rebuild. The info entry keeps the adapter, the package and the resident core apart.
- A per-project or per-pattern setting: the Analog Rytm's is per project. The settings record is global; a project field needs the project service. Left for later.

## 11. Follow-ups

- A hardware run (the function test's steps by hand, then MIDI clock slave and swing).
- TEMP JUMP (go back to the old pattern at its end) and a jump from an external program change would use the same three sites.
- DN2: read its tick interrupt and add `devices = ["dn2"]` rules to `seq.toml`.
