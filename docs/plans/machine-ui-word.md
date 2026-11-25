# Track word: one value per track from a machine's DSP code to its page

Status: proposal for upstream, not started. Written against origin/main `d8e31bd6` (runtime 0.13.0, DT2 1.17, DN2 1.12). Prior work: branch
`jrs/loop-sampler`, commit `13f9b01` (called "machine UI words" there), reverted in `991a2cb`. Section 9 lists where this plan differs from it.

Marks follow [AGENTS.md](../../AGENTS.md). **[V]**: a second agent checked the claim against the image bytes (DT2 1.17 and DN2 1.12, static, 2026-11-25;
addresses in section 4). **[D]**: read once in origin/main source, or one run. **[O]**: open. **[C]**: corrects an earlier claim.

## 1. Problem and goal

A machine's DSP code cannot publish a value that its ColdFire (CF) page code can read, and the CF code gets no note-on signal. So a sample machine
cannot draw a moving playhead like the stock SRC page 2. Upstream SHOT has the gap: `shot_range_draw` (`modules/machine/digikit/shot/src/pages.c:148`)
draws the waveform and the START and END markers but no playhead, although the DSP keeps the cursor in `SHOT_ST_INDEX` (`shot.s:45`) **[D]**.

Goal: while a note plays, the page of the track shows a column at the DSP's play position; the column goes away when the voice ends. A build in
which no machine uses the feature pays three DSP instructions per block and changes no record byte.

## 2. Options considered

| Option | Needs | Verdict |
| --- | --- | --- |
| A. Per-track word in the reply record, read by an import (chosen) | one DSP export, one gated tail copy, one CF read import | smallest: every part exists (below) |
| B. A note-on event to the CF, which models the cursor | a hook on the trig path or an event queue, a callback API | the CF would have to model pitch, PLAY mode, loops, STRETCH, pitch LFOs and retrigs; it drifts from the DSP |
| C. The trace word `_dk_step` | nothing new | fails: 2.1 |
| D. One word per voice | 32 words on DT2 | a page draws one track; the voice-to-track map would move into every module |
| E. The word read in a `dk_dsp_link_set_tick` callback (what `13f9b01` did) | an inline reader in an SDK header | fails: 2.2 |

Option A reuses three things: core/dsp-link's tail already copies DSP words into the record (the fault table, words 0 to 31), core/dyndsp already
exports DSP symbols to modules (`DSP_IMPORT`), and `dl_diag` already reads the record copy on the CF side **[D]**.

### 2.1 Why not `_dk_step`

- The sites clear `_dk_step` before every module call and the tail copies it once per block (`dsp-link.inc`, `_dl_nofx`): the last module call of the
  block wins. With two playing tracks, or an effect after the machine, the value is lost **[D]**.
- `DK_STEP` exists only under `patchkit pack --trace` (`sdk/dsp/contract/dk_trace.inc`), and the fault record would print the value as `STEP n`.
- The machine rig has no `_dk_step` data symbol (`packages/sharc-rig-kit/src/place.ts:300` places it for effects only; `voice.ts:67` is a stand-in for
  the site's clear) **[D]**.

### 2.2 Why not the tick callback

core/dsp-link has one callback slot (`dl_tick_cb`, `runtime/platform/dsp-link/src/cf/dsp-link.c:107`): the last `set_tick` wins, so a sampler would
silence `digikit/probe` or a second sampler **[D]**. An inline reader in `<dk/platform/dsp_link.h>` also makes the record layout part of the SDK; section
4 shows that the layout must stay free to move.

## 3. Design

Names: `dk_ui` is already the handle of the UI service, so nothing here is called `dk_ui`.

### 3.1 DSP data and export

core/dsp-link defines `_dk_track_word`: 17 32-bit DM words (68 bytes, zero at boot). Words 0 to 15 are the values of tracks 0 to 15; word 16 is the
live flag. In `runtime/platform/dsp-link/src/dsp/dsp-link.inc`, data section:

```asm
.GLOBAL _dk_track_word;
.PKDATA _dk_track_word, 68;
```

core/dyndsp exports it on both devices: `DSP_IMPORT _dk_track_word` after `DSP_IMPORT _dk_step` (`runtime/platform/dyndsp/src/cf/dyndsp-dt2.s:40`,
`dyndsp-dn2.s:40`); the row counts at line 36 go from 55 to 56 (DT2) and from 61 to 62 (DN2) **[D]**.

### 3.2 DSP store macro

New hand-written file `sdk/dsp/contract/dk_track_word.inc`:

```asm
// DK_TRACK_WORD_STORE(IREG, TRACK, VALUE, SCRATCH);
//   Store VALUE (not 0) as this block's word of track TRACK. TRACK is a register that holds word DK_IN_W_TRACK of dk_voice_in (0 to 15);
//   the macro does not check it. IREG is a DAG1 index register, SCRATCH a data register; both are lost. 9 instructions, no flags kept.
.EXTERN _dk_track_word;
#define DK_TRACK_WORD_STORE(IREG, TRACK, VALUE, SCRATCH) \
    SCRATCH = _dk_track_word; \
    SCRATCH = LSHIFT SCRATCH BY -2; \
    SCRATCH = SCRATCH + TRACK; \
    IREG = SCRATCH; \
    NOP; \
    NOP; \
    NOP; \
    DM(0, IREG) = VALUE; \
    DM(_dk_track_word + 64) = SCRATCH
```

The three NOPs are the rule of `sdk/dsp/sample/pool.inc` (a DAG register that was just loaded needs three instructions before it is used). The last
line sets the live flag: SCRATCH holds a word address there, which is never 0. Use in a render:

```asm
#include "dsp/contract/dk_track_word.inc"
    R1 = DM(MY_ST_INDEX, I3);
    R1 = R1 + 1;                          // 0 means "no value"
    R2 = DM(DK_IN_W_TRACK, I2);
    DK_TRACK_WORD_STORE(I4, R2, R1, R3);
```

The meaning of the value is the machine's. 0 is reserved for "no value"; a playhead stores its cursor + 1.

### 3.3 Block tail

In `dsp-link.inc`, directly after `DM(_dk_step) = R3;` (R3 is 0 and I2 is the record pointer there):

```asm
#define DL_TW_COPY(T, W) \
    R0 = DM(_dk_track_word + 4 * T); \
    DM(W, I2) = R0; \
    DM(_dk_track_word + 4 * T) = R3

    R0 = DM(_dk_track_word + 64);         // the live flag
    R0 = PASS R0;
    IF EQ JUMP _dl_notw;                  // no machine stored in this block: three instructions, no record byte changes
    DL_TW_COPY(0, 381);   DL_TW_COPY(1, 382);   DL_TW_COPY(2, 402);   DL_TW_COPY(3, 403);
    DL_TW_COPY(4, 423);   DL_TW_COPY(5, 424);   DL_TW_COPY(6, 444);   DL_TW_COPY(7, 445);
    DL_TW_COPY(8, 465);   DL_TW_COPY(9, 466);   DL_TW_COPY(10, 486);  DL_TW_COPY(11, 487);
    DL_TW_COPY(12, 507);  DL_TW_COPY(13, 508);  DL_TW_COPY(14, 528);  DL_TW_COPY(15, 529);
    DM(_dk_track_word + 64) = R3;
    R0 = 0x30D1A6;                        // DL_DG_MAGIC | 48 << 16: this record carries words 32 to 47
    DM(45, I2) = R0;
_dl_notw:
```

- Track t goes to record word `381 + 21 (t / 2) + (t & 1)`: fault-table word 32 + t in the existing formula `7 + 21 (1 + j / 2) + 17 + (j & 1)`, slot
  rows 17 to 24, bytes `+0x44` and `+0x48`. Word 529 ends at byte `0x848`, inside the `0xabc` record **[V]**.
- The record says whether it carries the words: word 0 of the fault table has the count 48 instead of 32. Readers of word 0 on origin/main mask the
  low half (`runtime/core/src/rs/src/watch.rs:208`, `:258`) or clamp the count to 32 (`dl_diag`, `DL_DG_WORDS`) **[D]**, so they do not change.
- One code path for both devices, no `#ifdef`, no device value (section 4 says why).

### 3.4 CF read import

In `sdk/sdk.toml`, after `dk_dsp_link_set_tick`:

```toml
[[import]]
name = "dk_dsp_link_track_word"
service = "dsp_link"
since = "0.13.1"
context = "any"
sig = "i32 (dk_dsp_link *dl, u32 track, u32 *out)"
doc = "The track word of `track` (0 to 15) in the last DSP reply record: what the track's machine stored in that block with DK_TRACK_WORD_STORE (sdk/dsp/contract/dk_track_word.inc). 0 and `*out` set (0: this track stored nothing). DK_E_RANGE for a track above 15, DK_E_NOT_FOUND when the record carries no track words (no machine stored in that block, or no record yet); `*out` is untouched then."
requires = "core/dsp-link"
absent = "missing"
```

Generated C prototype (`<dk/gen/imports.h>`): `int32_t dk_dsp_link_track_word(dk_dsp_link *dl, uint32_t track, uint32_t *out);`

Implementation in `runtime/platform/dsp-link/src/cf/dsp-link.c`, on the record copy at `dl_rec_lit` (the pointer `dl_diag` uses), with `diag_off`:

1. `track > 15`: `DK_E_RANGE`. `dl_rec_lit == 0` or `out == 0`: `DK_E_NOT_FOUND`.
2. Up to 4 times: read word 0 (`diag_off(0)`), the value (`diag_off(32 + track)`, two halfwords, low half first), the value again and word 0 again.
   Accept when both reads of word 0 have the low half `0xD1A6` and a count of at least 48 and both value reads are equal. The block interrupt
   rewrites the copy between any two reads; equal reads are one record's value.
3. Not accepted: `DK_E_NOT_FOUND`.

A page calls it in its draw callback: `if (dk_dsp_link_track_word(dl, f->track, &w) == DK_OK && w) draw(w - 1);`. No tick callback, no CF work per block.

### 3.5 Behaviour

| Case | Result |
| --- | --- |
| Order in a block | Render runs inside the block handler and returns before the tail: DT2 `0x1c771e CALL 0x1c2b24`, then `0x1c7740 JUMP 0x1c758b` to the tail at `0x1c75c1`; DN2 `0x1c9fbc CALL 0x1c2712`, then `0x1c9fde JUMP 0x1c9e29` to `0x1c9e5f` **[V]**. The tail and the stores never interleave; no DSP lock is needed |
| Who clears | The tail, after each copy. A value lives one block |
| Voice ends, machine changed, module unloaded or reloaded | The adapter does not call an idle voice (`dispatch-dt2.s` header), so nothing is stored: the next record has no track words, or 0 for this track. A reloaded module finds the 17 words zero or cleared by the next tail |
| Several tracks, several modules | One word per track, and a track has one machine: no shared word. The flag is shared and only ever set |
| Polyphony | DT2: the adapter calls a machine once per track per block (the even voice) **[D]**. DN2: several voices of one track may store in one block; the last render call wins **[O]** (which voice a page wants) |
| Track index | The adapter writes `dk_voice_in.track`. A wrong TRACK register writes outside the 17 words; machine DSP code is native and unchecked everywhere else too |
| A block without render | Block commands 0, 1, 2 and 4 and above reach the tail without rendering (DT2 jump table `DM 0x25f7b0`) **[V]**. The flag is 0, the count stays 32, the import answers `DK_E_NOT_FOUND` for that record. How often such blocks occur while a note plays is **[O]**; a page that must not blink keeps its last value for a few draws |
| DSP stopped | The copy keeps the last record: the value freezes. The heartbeat watch reports the stop |
| CF reader against the block interrupt | Section 3.4, step 2 |

## 4. Where the words go, and what that costs

**[C]** Finding 31 and the header of `dsp-link.inc` say that the DSP writes only entries 6 to 9 of a slot row, that the CF reads entries 11 and 12 only
for parameters 36 to 39, and that the engine clears the record each block. On DT2 1.17 all three are wrong, and the DT2 record is laid out like the
DN2 record of finding 88 **[V]**:

| | DT2 1.17 | DN2 1.12 |
| --- | --- | --- |
| Stock row writer | `FUN_1c28b5`: `I4 = record + 0x1c` (`0x1c29a0`), `DO` 14 (`0x1c29a3`) around `DO` 32 (`0x1c29b5`), three short-word stores (`0x1c29cb`, `0x1c29d4`, `0x1c29da`), `M2 = 0x2a` | `0x1c26b2` `DO` 14, `0x1c26c4` `DO` 32, stores `0x1c26da`, `0x1c26e3`, `0x1c26e9` |
| What a row is | one of the block's 32 samples: 14 stereo pairs of 24 bits. Every byte of `[0x1c, 0xa9c)` is written in each render block | the same |
| Bytes `+0x44` to `+0x4b` | pairs 11 and 12, from effect-bus buffers (`0x254378`, `0x2543f8`, `0x254678`, `0x2546f8`) | effect-bus channels 22 to 25 (finding 31) |
| CF consumer | `FUN_40003118` copies each whole row (`0x54` bytes, `0x4000327a`) into `0x3f4`-byte Overbridge records | `0x40003118`, called at `0x40027998` with the rows at `0x800053c0` |
| Record clear | none: render overwrites header, rows and trailer; a block without render leaves that ring's old bytes | not checked |
| Our tail | after the row writer: our words replace the stock bytes | the same (`0x1c307b CALL 0x1c244d`, then the tail) |

So no record word is free on either device, and the fault table (rows 1 to 16, every block) already replaces effect-bus samples in the Overbridge
stream on both. DN2 has no other place for 64 bytes: besides the rows, the header has 6 bytes with no stock writer and no reader code found
(`+0x04` to `+0x07`, `+0x1a`, `+0x1b`); every other header and trailer field has a stock accessor **[V]** (static; computed calls not covered).

Consequences for this plan:

- The track words take the next rows of the fault table's two columns, on both devices alike. There is no device difference to gate, so there is no
  `[capabilities]` key, no `#ifdef` and no device name.
- They are written only in blocks in which a machine stored one (the flag). An image whose modules do not use the feature sends the stock bytes.
- While a machine stores, samples 17 to 24 of those effect-bus channels in the Overbridge stream carry our words, on top of samples 1 to 16 that
  the fault table already replaces. What a host does with those channels is **[O]** (finding 88).
- The layout is not in the SDK: modules see the macro and the import. When the fault table moves to an owned place (finding 88's frame extension is
  the candidate), the track words move with it and no module changes.
- If a device must go without track words later, its tail is assembled without the copy (a `DL_TRACK_WORDS` define from the device file through the
  existing `[[gen]]` of `runtime/platform/dsp-link/module.toml`). The shared CF object needs no device value: the count stays 32 and the import
  answers `DK_E_NOT_FOUND`. Not built now.

**[O]** for the maintainers: accept eight more rows in those columns while a playhead runs, or move the fault table first.

## 5. Cost per block

- Tail, no machine stored: 3 instructions (load, test, jump). ARCHITECTURE.md rule 5 allows one flag check on a hot path for an unused capability.
- Tail, a machine stored: 3 + 16 x 3 + 3 = 54 instructions (81,000 a second at 1500 blocks a second).
- Producer: 9 instructions per storing voice per block.
- CF: nothing per block; one import call per draw (at most 4 x 6 halfword reads).
- Memory: 68 bytes of DM in core/dsp-link; one dyndsp table row per device.
- **[O]** the measured ratio: `tools/devtools/sharc_cells.py` instruction counts before and after, then one paired `coupled_ab.py` run.

## 6. Versions

- `sdk/sdk.toml` `[runtime] version` `0.13.0` to `0.13.1`: a PATCH, it only adds. `[runtime] table` stays `0.13.0`.
- The import has `since = "0.13.1"`: `patchkit pack` writes the newest `since` a module links into the `.dkm` header, so runtime 0.13.0 refuses a
  module that calls it with `E_CONTRACT` **[D]**.
- `requires = "core/dsp-link"`, `absent = "missing"`: without core/dsp-link the stub returns `DK_E_MISSING`, as `dk_dsp_link_open` does.
- The DSP import `_dk_track_word` has no `since`: DSP imports resolve by name against the image's dyndsp table and a missing one fails the load with
  `E_DSP_IMPORT`. A module that links only the DSP half on runtime 0.13.0 gets that refusal; one that links both gets `E_CONTRACT` first.
- `runtime/platform/dsp-link/module.toml` and `runtime/platform/dyndsp/module.toml`: `version` `0.1.0` to `0.1.1`.

## 7. Files to change

| File | Change |
| --- | --- |
| `sdk/sdk.toml` | the import (3.4); `[runtime] version = "0.13.1"` |
| `sdk/dsp/contract/dk_track_word.inc` | new (3.2) |
| `sdk/include/dk/platform/dsp_link.h` | header comment: the import and its results (the prototype is generated) |
| `sdk/README.md`, `docs/MODULE-AUTHORING.md` | one row for the include and the import |
| `runtime/platform/dsp-link/src/dsp/dsp-link.inc` | the data, the tail block, words 32 to 47 in the header comment (3.1, 3.3) |
| `runtime/platform/dsp-link/src/cf/dsp-link.c` | `dk_dsp_link_track_word` (3.4) |
| `runtime/platform/dsp-link/README.md`, `module.toml` | table row 32 to 47; version |
| `runtime/platform/dyndsp/src/cf/dyndsp-dt2.s`, `dyndsp-dn2.s`, `module.toml` | the export row and count; version |
| `docs/findings/31-dsp-link.md` | the **[C]** of section 4 |
| generated | `patchkit gen` (`sdk/include/dk/gen/imports.h`, `runtime/core/sdk/src/gen_sdk.rs`), the `.dko.json` objects of core/dsp-link and core/dyndsp |
| `packages/sharc-rig-kit/src/place.ts`, `soundcheck.ts` | section 8, item 3 |

## 8. Tests

Lowest layer first (AGENTS.md "Test levels").

1. **Unit, DSP tail (rig).** New `runtime/platform/dsp-link/tests/track-word.rig.test.ts`, next to `dsp-stats.rig.test.ts`, both devices. (a) Flag 0:
   record words 381 to 529 keep a marker and word 45 is `0x20D1A6`. (b) Words 0, 1 and 15 and the flag set: record words 381, 382 and 529 hold them,
   the other 13 are 0, word 45 is `0x30D1A6`, and all 17 DSP words are 0 afterwards. (c) The next block with nothing stored is as (a).
2. **Unit, CF import.** `runtime/platform/dsp-link/tests/test_dsplink.py`, next to `test_dl_diag_reads_the_words_from_the_record_copy` (line 550):
   tracks 0 and 15 from a fake record copy with count 48; `DK_E_RANGE` for track 16; `DK_E_NOT_FOUND` with count 32, with a wrong magic and with
   `dl_rec_lit` 0, `*out` untouched; `dl_diag` still returns 32 words from a count-48 record.
3. **Rig support for machines.** `packages/sharc-rig-kit/src/place.ts` `buildMachineUncached` (line 188) places `_dk_track_word` (68 bytes, bss);
   `soundcheck.ts` records the track's word and the flag after each block (`Trace.trackWord`) and adds the check kind `track-word` (`block`, `equals`),
   which fails when the flag is 0. Kit host test: `@digi/sharc-rig-kit:test-host`.
4. **Fixture.** One canonical fixture `tests/fixtures/modules/track-word` (table in docs/TESTING.md): a machine that stores `block + 1` (word
   `DK_IN_W_BLOCK`) and a page that draws a full-height column at `x = 8 + (word / 8) % 96` when the import returns 0 and a word that is not 0.
   Rig case in its `tests/rig`: `track-word` equals 1 after block 0 and 6 after block 5.
5. **Assembly case.** `core/runtime:test-assembly` (`runtime/core/src/rs/src/package/loader/tests/assembly_tests.rs`): the packed fixture resolves
   `_dk_track_word` against the DT2 and the DN2 dyndsp info table (fits); against an info table without that row it is refused with `E_DSP_IMPORT`.
   This closes the open row `E_DSP_IMPORT` of `runtime/core/tests/refusal/refusal-table.ts:90`.
6. **Device test.** `runtime/core/tests/track-word.device.test.ts` in `core/runtime-tests`, `dsp: 'sharc'`, devices `['dt2', 'dn2']`. Install the
   fixture, open its page, play a note, read page frames (`framebufferGet`) at two emulated times. Assert: no column before the note, a column during
   it, the column moved by more than 20 pixels, no column after the voice ended, no fault. Reason in the record: only the firmware shows that the
   word passes the reply DMA and the record copy and reaches a page draw.

## 9. Differences from `13f9b01`

`13f9b01` ran on the DT2 1.17 emulator: its device test saw the playhead appear and move **[D]** (one run). This plan keeps its record words, its
copy macro and its rig stand-in, and changes:

| `13f9b01` | Here | Why |
| --- | --- | --- |
| Rows 17 to 24 called free on DT2 | not free on either device | section 4 **[C]**. The emulator run showed nothing: the tail writes after the stock row writer, and no test reads the Overbridge stream |
| Copy in every block, 48 instructions | behind a flag, 3 instructions when unused | rule 5; stock bytes stay when unused |
| Reader inline in `dsp_link.h`, called from the one tick callback | an import called from the draw | 2.2; the layout stays out of the SDK |
| A word that reads 0 means "no value" | the record's count says whether the words are there | without the copy the bytes are audio, not 0 |
| Two halfword reads in the interrupt | double read from the UI task | the reader moved out of the interrupt |
| Export and copy on DT2 only | both devices | the devices do not differ; one module object loads on both |
| `_dk_ui`, `DK_UI_STORE`, `dk_ui.inc` | `_dk_track_word`, `DK_TRACK_WORD_STORE`, `dk_track_word.inc` | `dk_ui` is the UI service's handle |

## 10. Migration

- **SHOT.** In `shot.s` after the render, store `SHOT_ST_INDEX + 1` with `DK_TRACK_WORD_STORE` while the voice is not done; in `shot_range_draw` call
  the import for `f->track` and draw the column. The module then needs runtime 0.13.1.
- **`jrs/loop_sampler`.** The store of `13f9b01` stays under the new name; `link_tick` and `lsmp_play[]` go; page 2 calls the import in its draw. Its
  rig case and DT2 device test come back with the new check kind.

## 11. Open items

- Whether the maintainers accept rows 17 to 24 while a machine stores, or move the fault table first (section 4).
- How often a block without render occurs during a note, and whether pages need a hold (3.5).
- Which voice a DN2 page wants for a polyphonic track (3.5).
- The measured DSP cost (section 5).
- No run exists of this design: `13f9b01` proves only the record path on the DT2 emulator. Nothing here ran on a DN2 or on hardware.

## 12. Issue body

> **Machines cannot show DSP state on their page (no playhead)**
>
> A machine's DSP code cannot publish a value that its ColdFire page reads, and the ColdFire side gets no note-on. So a sample machine cannot draw a
> moving playhead like the stock SRC page 2; SHOT draws START and END but no cursor.
>
> `_dk_step` does not fit: the last module call of a block wins and it exists only in `--trace` builds. `dk_dsp_link_set_tick` has one slot.
>
> Proposal (`docs/plans/machine-ui-word.md`):
>
> - core/dsp-link defines `_dk_track_word` (16 words and a live flag), exported by core/dyndsp on both devices.
>   `sdk/dsp/contract/dk_track_word.inc` adds `DK_TRACK_WORD_STORE(IREG, TRACK, VALUE, SCRATCH)`.
> - When the flag is set, the block tail copies the words into fault-table words 32 to 47 (record words 381 to 529), clears them and writes the
>   count 48 into word 0. Otherwise: 3 instructions, no record byte changed.
> - New import `i32 dk_dsp_link_track_word(dk_dsp_link *dl, u32 track, u32 *out)`, `since = "0.13.1"` (PATCH), `requires = "core/dsp-link"`;
>   `DK_E_NOT_FOUND` when the record carries no track words. Pages call it while drawing.
> - Indexed by `dk_voice_in.track`; a value lives one block, so an ended voice or an unloaded module leaves nothing.
>
> To decide first: checked against the images, the slot rows on DT2 1.17, as on DN2 1.12, are the block's 32 audio samples (14 stereo pairs; DT2
> writer `FUN_1c28b5`), and the ColdFire copies whole rows into Overbridge records. So `+0x44`/`+0x48` are effect-bus samples on both devices and the
> fault table (rows 1 to 16) already replaces them; finding 31 says otherwise. The track words add rows 17 to 24 while a machine stores. The layout
> stays out of the SDK, so they can move with the fault table.
>
> Cost when used: 54 tail instructions per block, 9 per storing voice.
>
> Tests: tail rig test, import unit test, rig `track-word` check, one fixture, an assembly case (fits; `E_DSP_IMPORT` without the export), one device
> test on both devices. An earlier form ran on the DT2 1.17 emulator.
