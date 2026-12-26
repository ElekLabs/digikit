# Stock encoder filter and parameter feel classes (DT2 1.17, DN2 1.12, ST 1.42)

Marks: **[V]** verified here (a second agent checked it against image bytes), **[D]** read or measured once, **[O]** open, **[C]** corrects an earlier claim. The study was read from the images; a second agent then re-read the same bytes (MAIN_OS sections, `fw.py` decompile and disassembly). Where the two differ, this file takes the verified value.

## 1. Summary

One stock encoder filter runs on all three devices. Its normalised disassembly (159 instructions) differs only in call targets; the state-pointer and state-init functions are identical; the config lambdas are byte-identical over 334 bytes. **[V]**

| item | DT2 1.17 | DN2 1.12 | ST 1.42 |
| --- | --- | --- | --- |
| filter `filter(blk, enc, delta, cfg, pushed)` | `0x40111cda` | `0x4011364e` | `0x400f6a96` |
| state pointer per encoder | `0x40111cb2` | `0x40113626` | `0x400f6a6e` |
| state init (bucket 0x30) | `0x40111b38` | `0x401134ac` | `0x400f68f4` |
| EncoderFilter ctor | `0x40111b68` | `0x401134dc` | `0x400f6924` |
| refill / decay callback | `0x40111c20` | `0x40113594` | `0x400f69dc` |
| timer register (N = 10) | `0x40138292` | `0x4013667a` | `0x40118046` |
| per-timer tick | `0x40137ed0` | `0x401362b8` | `0x40117c84` |
| cfg ctor | `0x40111924` | n/a | `0x400f66e0` |
| `ParameterSet::vfunc_8` (clamp) | `0x4003ace4` | `0x40036adc` | `0x40012316` |
| turn handler | 62 callers, `list_filter` `0x40111e42` **[D]** | n/a | `ParameterPageView::vfunc_17` `0x4003b870` |

**State.** Five words per encoder at `blk + 0x20 + 0x14 * enc` for enc < 10, one shared slot at `blk + 0xe8` for the rest: s0 stamp, s1 touch, s2 velocity, s3 residue, s4 bucket; initial 0, 0, 0, 0, 48. The stamp is set to 40 on every call (the helper returning 0x78, divided by 3). **[V]**

**Step rule with residue.** `acc = s3 + delta`; `steps = step * trunc(acc / div)` (`divs.l`, truncating); the residue is cleared when its sign differs from the delta's; on a nonzero output `s3 = 0`, on zero it stays `acc`. Output is `max(1, |s2|) * steps`, times 256 when `x256` (cfg byte 1, or byte 2 when pushed). The normal set is `cfg+4..0xf`, the coarse set `cfg+0x10..0x1b` when pushed. **[V]**

**Velocity ratchet.** `s2` resets to 0 when its sign differs from the delta's, and on every pushed event. If `|steps| > 1 || |s2| > 1` (s2 as before the call), `s2 += (p0 * steps) / 8`, truncating toward 0. **[C]** The test uses `steps` after the cfg step multiplier, not the raw quotient (moot when pushed, since s2 resets). Decay per tick: `s2 = s2 * 2 / 3` (truncating). There is no time or rate test in the filter; "fast" is only s2. Class B (p0 = 2) needs 12 or more counts in one event to move s2 at all. **[V]**

**Bucket.** Starts at 48. An event emits only when `s4 <= 24`; otherwise it is swallowed: `s4 = max(0, s4 - 3 * |delta|)` (delta includes the row multiplier) and the counts are not added to the residue. From rest the dead zone is 8 counts. A nonzero output adds 48 when `nolock = 0` (classes D, E, F, X1, X3), with no cap. The tick adds 1 only while `s4 < 48`, so a value above 48 (up to 72) is reduced only by swallowed counts. **[V]**
The refill callback loops over the ten slots at `+0x20..+0xe8` only; the shared slot for ids of 10 and above is never refilled or decayed. **[V]**

**Tick: exactly 100 ms of emulated time.** The callback is registered with N = 10, so `period = 0x1e / N = 3` message units (`FUN_40138292`, stored at timer object +4, callback at +8). The main task handles queue item type 5 by running the per-timer tick, which calls the callback on every third message. Type 5 comes from the DTIM3 interrupt (DT2 `vector_99` `0x400c0b40`, posting the ROM item `0x40241370`; DN2 item `0x4021a767`, ST item `0x402511d2`, all starting with byte 5). DTIM3 setup: DTRR = 275000, DTMR = 0x1d (clock bus/16, restart, interrupt). Period = 275001 * 16 / 132 MHz = 33.33 ms (30 Hz); the callback every 3rd = 100 ms (10 Hz). It can only run at a DTIM3 event. The 132 MHz bus constant comes from `docs/findings/08-hardware-and-ghidra.md`. **[V]** (This settles the study's tick **[O]**.)

**Coarse set selection.** The event byte at `+0x14` selects `row[+8]` for the count multiplier and the coarse cfg set (`param_5`). **[V]** for the use; its producer (the encoder click) was not traced: **[O]**. FUNC-held mode only sets s1 = 4 (`FUN_400f6c98`); on ST `FUN_400f6cec` returns 0 and its role is **[O]**. **[D]**

**Clamp.** The delta goes to `ParameterPageView` vfunc 0x58 and on to `ParameterSet::vfunc_8(row, current, delta)`: `n = current + delta`, then `n = min(n, max)`, `n = max(n, min)` from the row's range buffer. It saturates and never wraps. A legal-value test follows (vfunc 0x24); if the value is illegal it searches up to 0x47 steps in the delta's direction, then the opposite direction, then falls back to the clamped value. `SoundParameterSet::vfunc_8` (ST `0x40014c48`) diverts only rows 0x59 and 0x63. **[V]** Not checked: whether min and max are in the same 1/256 unit as an x256 output.

## 2. The row config

The turn handler reads the config through `*(row + 0x10)`, a 28-byte object copied with `FUN_4011613c(.., 0x1c)`. The delta is `count(ev+0x10) * (pushed(ev+0x14) ? row[+8] : row[+4])` (ST `0x400f6866`, `0x400f6884`). **[V]**

Layout: byte 0 `nolock`, byte 1 `x256`, byte 2 `x256_if_pushed`, then normal `(p0, div, step)` at `+4/+8/+0xc` and coarse at `+0x10/+0x14/+0x18`. The ctor zeroes bytes 0..2, fills both triples from a block of 0xff, runs the lambda, and copies any coarse field still -1 from the normal one. **[V]**

The seven lambdas are byte-identical on the three images (DT2 A `0x40111598`, B `0x401115d4`, C `0x40111606`, D `0x40111634`, E `0x40111660`, F `0x4011168c`, G `0x401116b8`; DN2 from `0x40112f0c`; ST from `0x400f6354`). Objects: DT2 `0x44d2e5c8..0x44d2e670`, DN2 `0x44508db4..0x44508e5c`, ST `0x443db0ec..0x443db194`, stride 0x1c, G first, A last. **[V]**

| class | nolock | x256 / if pushed | normal p0, div, step | coarse p0, div, step | row mult (normal / pushed) |
| --- | --- | --- | --- | --- | --- |
| A fine | 1 | 0 / 1 | 18, 1, 1 | 2, 3, 1 | 1 / 12 (tune on DT2, DN2: 1 / 3) |
| B unit | 1 | 1 / 1 | 2, 3, 1 | 2, 3, 4 | 1 / 4 |
| C (DN2, 2 rows) | 1 | 1 / 1 | 0, 24, 1 | 0, 24, 4 | 1 / 2 |
| D, F stepped | 0 | 1 / 1 | 0, 6, 1 | 0, 6, 4 | 1 / 8 |
| E | 0 | 0 / 0 | 0, 6, 1 | 0, 6, 4 | unused |
| G | 1 | 0 / 0 | 0, 3, 1 | 0, 3, 4 | unused |
| X1 note rows | 0 | 1 / 1 | 0, 6, 1 | 0, 6, 1 | 1 / 1 |
| X2 (DT2 lambda `0x400c174e`) | 1 | 0 / 0 | 0, 1, 1 | 0, 1, 3 | no row uses it |
| X3 sample slot | 0 | 0 / 0 | 1, 4, 1 | 1, 4, 4 | 1 / 4 |

X1 lambda: DT2 `0x400c1726`, ST `0x4006f766`. X3 object `0x429409f4`, lambda DT2 `0x400c177c`, DN2 `0x400bbdac` (identical bytes); ST has no X3 object. **[V]** Class letters are ours. ST has two class-D rows with multipliers {-1, -8, 0} (reversed direction). **[V]**

Row template blocks are 16 bytes copied to `row+4`, `{row+4, row+8, row+0xc, cfg ptr}`: DT2 `0x4020a348` {1,3,6,A}, `0x4020a358` {1,12,6,A}, `0x4020a368` {1,4,0,B}, `0x4020a378` {1,4,0,X3}, `0x4020a388` {1,8,0,F}, `0x4020a398` {1,8,0,D}, `0x4020a3a8` {1,1,0,X1}. **[V]**

## 3. Template rows to class per device

| parameter | DT2 | DN2 | ST |
| --- | --- | --- | --- |
| continuous 0..127 (LEV, CFADE, PAN, DEC, RESO) | B (0xcc, 0xd1, 0x47) | B (0xd5, 0xd7, 0x47) | B (0xd5, 0xd7, 0x47) |
| filter FREQ, DEP, SPD, START, LEN | A | A | A (79 rows) |
| small stepped (TYPE, MODE, WAVE, COND, PLAY) | D (RSET 0x32, PLAY 0xcb) | D (ATRG 0xdd) | D (71 rows; 0x32, 0xdd are {1,4,0} = B) |
| bipolar tune | A 0xca {1,3,6} | A 0xee {1,3,6} | A 0x9e {1,12,6} |
| sample slot | X3 (4 rows) | X3 object, no row found | none |

Whole-table counts: DT2 275 rows (B 148, D 71, F 16, A 23+2, X3 4, X1 5); DN2 321 (B 196, D 69, A 39+4, C 2, F 4); ST 505 (B 159, D 71, A 79, F 4, X1-like 3 on rows 0x14, 0x15, 0x1d) **[D]**. Per-id rows on DT2 **[V]**. DN2 and ST rows from the init-code parse **[D]**. ST rows 279 and above rest on register-copy tracking **[D]**. DT2 PLAY is class D, not B as an early first pass had it **[C]**. ST has no sample-slot row **[D]** (none found in the parse); digikit gives ST the slot class X3 as a decision (section 5b), not a firmware fact. **[C]** Module rows no longer inherit the class of the stock row they copy for storage: the feel is chosen by the parameter's role (section 5b).

## 4. Encoders are endless

The encoders are endless with no detents (Em). The filter works in raw counts and the port takes the same counts, so a ported filter matches stock feel without knowing counts per revolution. How often the panel flush (DT2 `0x4011df48`, every `DAT_402b4590` = 4 ticks, clamp +-30; finding 58) runs is **[O]**: nothing references it statically. It does not matter while the port consumes the same stock events.

## 5. Consequence for digikit

PR #1126's machines `row_turn` rule (`services/machines` `steps.rs`: 1 to 4 counts = 1 unit, +1 per 4 counts) is 3 to 6 times more sensitive than comparable stock stepped (D) and slot (X3) rows (1 unit per 6, 1 slot per 4 counts, plus the 48-point lockout per step). This is the likely cause of the Syntakt SMP "twitchy" report. **[D]** A simulation at 4 counts per detent and a 100 ms tick gave 16 detents: B 10 to 16 units, D 2 to 3, X3 3 to 4, against 16 for #1126.

Plan: port the filter once into the machines service, exactly as above. Each module row takes its template row's class (parameters as device data in `devices/*.toml`; no device names in code), a 100 ms tick in emulated time drives refill (bucket +1 up to 48, velocity x 2/3), and the saturating clamp stays with the declared range. On ST, which has no X3 row, the slot class is a decision: Em decided on 2026-12-17 that the SMP knob keeps the stock slot feel (X3) on ST too, as a digikit decision, not a stock fact.

Measuring the tick in emulated time: count entries of the refill callback (DT2 `0x40111c20`, DN2 `0x40113594`, ST `0x400f69dc`); expect 10.0 per emulated second. Counting DTIM3 posts (finding 03) is the cross-check. **[V]** as method; the count itself has not been run.

## 5b. Implemented in packages/dkcontrols

The filter of section 1 is `dkcontrols::KnobMotion` (`turn`, `settle`), with the class parts as `TurnStep` and the lockout switch and count factors as `TurnCurve`; `packages/dkcontrols/src/knob_motion/tests.rs` runs the classes A, B, D and X3 through the dead zone, the lockout, the velocity ratchet and decay, the coarse set and the clamp. The classes of section 2 are defined once, in `patchkit-module` (`feel_model.rs`, `stock_class`: the configs are identical on every device), and the role map is device data (`[modules.feel.roles]` of `devices/*.toml`, where it differs, e.g. the Syntakt tune factor 12), written to the machines service's table by `patchkit gen` (kind `rust-feel-rows`). **The feel is chosen by the role of the module parameter** (the `DK_ROW_*` value the module declared; a tune-role parameter on the stock TUNE slot is the tune role), as stock gives each parameter the config of its kind, not by the stock row the module row copies for its storage. Every device gets the same roles (the seven lambdas are byte-identical on all three images): `encoder`, `fader`, `pan` class B (factors 1 and 4), `onoff` and `play` class D (1 and 8), `tune` class A (1 and 3; 1 and 12 on the Syntakt), `slot` class X3 (1 and 4) with a word scale of 256. The stock DT2 and DN2 PLAY copies and the Syntakt ONOFF/PLAY copies (0xd5, class B) are continuous rows by accident of the copy; by role the steppers feel like D rows on every device, and the Syntakt, which has no X3 row, gets the slot class as a decision, not a firmware fact. A class steps in the units of the stock row's value; a module word is the knob unit times 256, so the role's word scale makes the units words: 1 where the stock row holds words (the x256 flag of the class part then scales a whole unit), 256 for the slot, whose stock row holds whole slots (X3 has x256 off). The word scale is the one conversion, applied in `KnobMotion` to the step; tune's normal part keeps its 1/256 step. SHOT's SMP declares `DK_ROW_SLOT` (machines 0.13.1): 4 counts a slot, the 48-point lockout after each step. The decompilation read for the port confirms the order of the checks in the filter: the stamp is set, the velocity and residue are reset on a reversal (the velocity also on a pushed event) and only then does the bucket test swallow or pass the event. The shared slot for encoder ids of 10 and above is not reproduced (every module row has its own motion). **[D]**

## 5c. Small ranges, choices and on/off cells are class D

Read on DT2 1.17 and DN2 1.12 from the row templates the init constructors write (DT2 `FUN_401be1be`, DN2 `FUN_400c2c4e`; names and ranges from `tools.coldfire.paramtable.descriptors`); 263 of the 269 captured DT2 rows decoded. All **[D]**.

- Every small-range, choice and on/off parameter is class D or F (the same numbers): 6 counts a step; pushed, a count is 8 and a step 4 units; bucket 48, events emit at 24 or below, every step adds 48; no ratchet (p0 = 0). Choices (LFO wave and destination, filter type, COND) have no class of their own. No class B row has a width of 1 to 16 units except the ERR codes.
- DT2 rows by width in units (D and F): 1 (on/off) 16 rows; also 2, 3, 4, 6, 7, 11, 15, 18 to 23 and 63. DN2 class D: width 1 24 rows; also 2, 4, 6, 11 and 23; two class C rows (RTOA, RTOC) and the X1 note rows are apart.
- Exceptions: the sample slot (class X3, 4 counts a step), DN2 TYPE (SYN, 259; a note-row class, 6 counts, no lockout) and the ERR rows (B).
- The sequences that follow, one knob and no refill between events: from rest 8 counts are swallowed and 6 more make the first step (14 counts); in a steady turn each step adds 48 to the bucket, so 16 counts are swallowed before the 6 of the next step (22 counts a step); pushed from rest one count is swallowed; a reversal drops the residue of the part step. An event that finds the bucket above 24 is swallowed whole, however large.

digikit's one stepped feel for module cells (`dkcontrols::feel::stepped`, `DK_FEEL_STEPPED`) is class D of the feel table with its output left in units; the tests in `packages/dkcontrols/src/feel/tests.rs` run these sequences.

## 6. Open items

- **[O]** Source of the coarse byte (`ev+0x14`): produced by the encoder click? Not traced.
- **[O]** The panel flush function at DT2 `0x4011df48`: no static reference found; its run rate is unknown.
- **[O]** ST `FUN_400f6cec` (returns 0) and the FUNC-held path.
- **[O]** Counts per detent are not needed by the port but the simulation above assumed 4.
- **[O]** Whether row min and max share the 1/256 unit of x256 outputs.
- **[O]** The tick count of 10 per emulated second has not been measured.
