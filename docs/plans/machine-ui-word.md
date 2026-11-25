# Machine UI word

Status: proposal for upstream, not started. Written against origin/main `d8e31bd6` (runtime 0.13.0, DT2 1.17, DN2 1.12). Prior work: branch
`jrs/loop-sampler`, commit `13f9b01` (machine UI words for LOOP's playhead), reverted in `991a2cb` so that LOOP builds on the upstream SDK alone.

Marks follow [AGENTS.md](../../AGENTS.md). No claim here is **[V]**: no second agent checked it against image bytes. **[D]** marks a static read of
origin/main source or a single run, **[O]** an open point.

## 1. Problem and goal

A machine's DSP code cannot publish a value that its ColdFire (CF) page code can read, and the CF code gets no note-on or trig signal. So a sample
machine cannot draw a moving playhead like the stock SRC page 2. Upstream SHOT has the same gap: `shot_range_draw`
(`modules/machine/digikit/shot/src/pages.c:148`) draws the waveform and the START and END markers, but no playhead, although the DSP keeps the cursor in
`SHOT_ST_INDEX` (`shot.s:45`) **[D]**.

Goal: while a note plays, the machine's page shows a column that follows the DSP's play position, updated each UI pass, and the column goes away when
the voice ends. Nothing changes for machines that do not use it.

## 2. Options considered

| Option | What it needs | Why not, or why |
| --- | --- | --- |
| A. Per-track UI word in the reply record (chosen) | one DSP export, one tail copy, one CF read import | smallest; see below |
| B. A note-on event to CF | a firmware hook on the trig path or a DSP-to-CF event queue, a callback API, then a CF model of the cursor | the CF would have to model pitch, PLAY mode, loops, STRETCH, LFOs on pitch and retrigs; it drifts from the DSP. Bigger API and still wrong |
| C. Reuse the `_dk_step` trace word | nothing new in the SDK | fails, see 2.1 |
| D. A per-voice word (32 voices on DT2) | twice the record space | a page draws one track, so it needs the track's value. The voice-to-track map would move into every module |

Option A is the smallest because every part exists already: core/dsp-link already copies DSP words into the reply record at the block tail (the fault
table, words 0 to 31), core/dyndsp already exports DSP symbols to modules (`DSP_IMPORT`), and the CF side already reads the record copy (`dl_diag`).
The proposal adds 16 more copied words and one read import.

### 2.1 Why not the existing trace word `_dk_step`

A trial on `jrs/loop-sampler` stored `(tag | track) << 24 | cursor` in `_dk_step` and read word 25 of the record in a tick callback **[D]**. It failed for three
reasons:

- The sites clear `_dk_step` before every module call (`_dv_clrstep`, `dispatch-dt2.s`; `core/fx` `_fx_mark`), and the tail copies it once per block
  (`dsp-link.inc:525-528`). So only the last module call of the block wins: with two playing tracks, or one effect after the machine, the playhead is
  lost **[D]**.
- The machine rig places `_dk_step` only for effects (`packages/sharc-rig-kit/src/place.ts:300`); the machine rig has a stand-in at
  `voice.ts:67` for the site's clear, not a data symbol. The trial's store did not link on the machine rig **[D]**.
- `DK_STEP` is defined only under `patchkit pack --trace` (`sdk/dsp/contract/dk_trace.inc`). A release build has no `_dk_step` import, and the fault record
  would print the playhead as `STEP n`.

### 2.2 Why not the tick callback for the read

`13f9b01` read the words inside a `dk_dsp_link_set_tick` callback with an inline header function. core/dsp-link has one callback slot (`dl_tick_cb`,
`runtime/platform/dsp-link/src/cf/dsp-link.c:107`): the last `set_tick` wins, so a sampler would silence `digikit/probe` (`probe.c:227`) or another sampler
**[D]**. A read import has no slot to share, costs nothing per block, and carries a `since`.

## 3. API sketch

### 3.1 DSP export

core/dsp-link defines `_dk_ui`, 16 32-bit DM words (one per track, 64 bytes), and core/dyndsp exports it on both devices (`DSP_IMPORT _dk_ui` next to
`_dk_step`, `runtime/platform/dyndsp/src/cf/dyndsp-dt2.s:40` and `dyndsp-dn2.s:40`; the counts at line 36 go from 55 to 56 and from 61 to 62) **[D]**.
Exporting it on the Digitone II too keeps one module object valid on both devices; there the words are stored but never copied (section 4).

New file `sdk/dsp/contract/dk_ui.inc`:

```asm
// DK_UI_STORE(IREG, TRACK, VALUE, SCRATCH): store VALUE as this block's UI word of track TRACK (word DK_IN_W_TRACK of dk_voice_in).
// Clobbers IREG and SCRATCH, which must be free at the site (sdk.toml [dsp] register rules).
.EXTERN _dk_ui;
#define DK_UI_STORE(IREG, TRACK, VALUE, SCRATCH) \
    SCRATCH = _dk_ui; \
    SCRATCH = LSHIFT SCRATCH BY -2; \
    SCRATCH = SCRATCH + TRACK; \
    IREG = SCRATCH; \
    NOP; NOP; NOP; \
    DM(0, IREG) = VALUE
```

Use in a render, as LOOP did in `13f9b01`:

```asm
#include "dsp/contract/dk_ui.inc"
    R1 = DM(MY_ST_INDEX, I3);
    R1 = R1 + 1;                          // 0 means "nothing stored this block"
    R2 = DM(DK_IN_W_TRACK, I2);
    DK_UI_STORE(I4, R2, R1, R3);
```

The meaning of the word is the machine's. Convention: 0 is "no value"; a playhead stores cursor + 1.

### 3.2 Block tail

After the module step copy (`dsp-link.inc:525-528`), on a device whose record has room, the tail copies `_dk_ui[t]` into record word
`381 + 21 (t / 2) + (t & 1)` and clears `_dk_ui[t]`, for t = 0 to 15. The words are diagnostic words 32 to 47 in the existing formula
`7 + 21 (1 + j / 2) + 17 + (j & 1)` (`dsp-link.inc:46`). So a track that rendered nothing in the block carries 0, and a track whose machine changes shows
no stale value after one block. The copy is a macro of three instructions per word (`DL_UI_COPY` in `13f9b01`).

### 3.3 CF read import

One `[[import]]` in `sdk/sdk.toml`, after `dk_dsp_link_set_tick` (`sdk.toml:1299-1307`):

```toml
[[import]]
name = "dk_dsp_link_ui_word"
service = "dsp_link"
since = "0.13.1"
context = "isr"
sig = "i32 (dk_dsp_link *dl, u32 track, u32 *out)"
doc = "The machine UI word of `track` (0 to 15) in the last reply record: what the track's machine stored with DK_UI_STORE (sdk/dsp/contract/dk_ui.inc) in that block, 0 when it stored nothing. 0 and `*out` set; DK_E_NOT_FOUND when the track is out of range, no record was copied yet or this device's record has no UI words (`*out` untouched)."
requires = "core/dsp-link"
absent = "missing"
```

C prototype (generated into `<dk/gen/imports.h>`):

```c
int32_t dk_dsp_link_ui_word(dk_dsp_link *dl, uint32_t track, uint32_t *out);
```

The implementation in `dsp-link.c` reads record byte `0x1c + 0x54 (17 + t / 2) + (t & 1 ? 0x48 : 0x44)` of the copy at `dl_rec_lit` (the same
pointer `dl_diag` uses) as two halfwords, low half first. The block interrupt rewrites the copy, so it reads the high half, the low half and the high half
again, and reads the low half once more when the high half changed. The page reads the word in its draw callback; no tick callback is needed.

### 3.4 Indexing and ownership

- Per track, 16 words: the page draws one track and `dk_page_frame` names it. The index is the voice's own `dk_voice_in.track` (word
  `DK_IN_W_TRACK` = 4, latched at note-on, `sdk/dsp/contract/dk_machine.inc:31`), so a machine writes only the words of tracks it renders.
- One track has one machine, so two modules never share a word. On the Digitone II several voice slots can render one track; they belong to the same
  module, which picks the voice (for example the newest note) **[O]** whether SHOT or LOOP need more than "last store wins".
- No shared slot on the CF side (2.2). Any number of modules may call the import.
- The tail's clear makes ownership per block: nothing persists that another module could misread.

## 4. Record rows per device

The reply record is `0x1c` header bytes, 32 slot rows of `0x54` bytes and a `0x20`-byte trailer at `0xa9c` (finding 31). The fault table uses `+0x44`
and `+0x48` of rows 1 to 16 (`dsp-link.inc:44-48`). Row 0's `+0x44` (byte `0x60`) is `DL_ACK_OFF`. **[D]** for all source reads below.

Who writes record words on origin/main (record word = byte / 4):

| Writer | Record words | Rows |
| --- | --- | --- |
| core/dsp-link tail, `dsp-link.inc:437-532` | 45 to 361 | 1 to 16 |
| machines, DT2 `_dv_crumb` (`dispatch-dt2.s:1663-1693`, also lines 245-311) | 45, 192, 193, 213 | 1, 8, 9 |
| machines, DN2 (`dispatch-dn2.s:382-392`) | 45, 192 | 1, 8 |
| fx (`services/fx/dks/dsp/fx-chain.inc:377-388`) | 45, 297 | 1, 13 |
| proposed UI words | 381 to 529 | 17 to 24 |

No DSP source on origin/main writes a record word above 361 (searched `DM(3xx..7xx, I*)` in every `.s` and `.inc`) **[D]**.

- **Digitakt II.** Rows 17 to 31, `+0x44` and `+0x48`, are entries 11 and 12 of those rows: the stock DSP writes only entries 6 to 9, and the CF reads
  entries 11 and 12 only for parameters 36 to 39 (finding 31, measured on DT2 1.16) **[D]**. That the CF never asks for them is the same **[O]** that the fault
  table in rows 1 to 16 already carries. `13f9b01` used rows 17 to 24 on DT2 1.17 and its device test saw the playhead move **[D]** (one run, per that
  commit). Rows 25 to 31 stay free for later.
- **Digitone II.** The slot rows are the 32 samples of the block: `+0x44` to `+0x4b` are bytes of channels 22 to 25, effect-bus samples (finding 31,
  measured on a DN2 unit, OS 1.11) **[D]**. Rows 17 to 24 are not free. The DN2 tail does not copy; the import returns `DK_E_NOT_FOUND`; a module's
  stores land in `_dk_ui` and are never read. A DN2 place is **[O]** (the fault table already writes 16 rows of effect-bus samples there; finding 31
  suggests header words).
- **Device switch.** Code branches on device data, not on a device name. The DSP tail is assembled per device (`src/dsp/dt2.s`, `dn2.s`), so
  `#ifdef DL_UI_WORDS` there is enough. The CF object is shared by both devices, so it needs a value from the device file, for example
  `[digikit] dsp_ui_words = 16` (DT2) and `0` (DN2), generated like `DL_AREA_BYTES` (`runtime/platform/dsp-link/module.toml` `[[gen]]`). How the shared CF
  object gets a per-device value is **[O]**: a per-device CF header and object, or an extern from the port.

## 5. Cost per block

- DSP tail: 16 words x 3 instructions (load, store into the record, clear) = 48 instructions per block, on every DT2 block, used or not; 72,000
  instructions a second at 1500 blocks a second. **[O]** the measured ratio: one `tools/devtools/sharc_cells.py` instruction count before and after, then one
  paired `coupled_ab.py` run (AGENTS.md "performance claims").
- DSP producer: 8 instructions per voice that stores (the macro with three NOPs for the index register latency), so at most 16 x 8 per block.
- DN2: nothing in the tail; the producer's 8 instructions still run.
- CF: nothing per block. About 20 instructions per import call, once per draw.
- Memory: 64 bytes of DM in core/dsp-link; one dyndsp table row (32 bytes, `DSP_IMPORT_LEN`) per device.

## 6. Versioning and `since`

- Runtime `0.13.0` to `0.13.1` (`sdk/sdk.toml:11`): a PATCH, because it only adds. The new import has `since = "0.13.1"`; `patchkit pack` writes the newest
  `since` a module links into the `.dkm` header, so a module that uses the import is refused on runtime 0.13.0 with `E_CONTRACT` (MODULE-AUTHORING.md
  section 10) **[D]**.
- The import has `requires = "core/dsp-link"` and `absent = "missing"`: on an image without core/dsp-link the stub returns `DK_E_MISSING` (the existing
  per-service rule of `dk_dsp_link_open`). A module that can live without a playhead checks the result and draws none.
- The DSP import `_dk_ui` has no `since` of its own: DSP imports resolve by name against the image's dyndsp table, and a missing one fails the load with
  `E_DSP_IMPORT`. A module always links both halves, so the CF import's `since` gives the clean refusal first. **[O]** whether pack should also map DSP imports
  to a `since`.
- core/dsp-link `[module] version` `0.1.0` to `0.1.1`; core/dyndsp gets its rebuilt objects.

## 7. Tests

Lowest layer first (AGENTS.md "Test levels").

1. **Unit, DSP tail (rig).** In `runtime/platform/dsp-link/tests`: on DT2 the tail copies `_dk_ui[t]` to record word `381 + 21 (t / 2) + (t & 1)` for
   t = 0, 1, 15 and clears it; on DN2 record words 381 to 529 are untouched.
2. **Unit, CF import.** In `test_dsplink.py`, next to `test_dl_diag_reads_the_words_from_the_record_copy` (line 550): the import reads a fake record copy
   (track 0 and 15), refuses track 16, returns `DK_E_NOT_FOUND` with no record and on a device with `dsp_ui_words = 0`, and gets a torn high half right.
3. **Rig support for machines.** `packages/sharc-rig-kit/src/place.ts` `buildMachineUncached` places `_dk_ui` (64 bytes, bss) as it places `_dk_step`
   for effects (line 300); `soundcheck.ts` records `_dk_ui[track]` after each block (`Trace.ui`) and adds the check kind `ui-word` (`block`, `equals`).
   Kit host test: `@digi/sharc-rig-kit:test-host`. `13f9b01` has the code.
4. **Assembly case.** `core/runtime:test-assembly` (`runtime/core/src/rs/src/package/loader/tests/assembly_tests.rs`): one fixture that imports
   `_dk_ui` resolves against the DT2 and DN2 dyndsp info tables (fits), and the same fixture against an info table without `_dk_ui` is refused with
   `E_DSP_IMPORT`. That also closes the open row `E_DSP_IMPORT` of `runtime/core/tests/refusal/refusal-table.ts:90` ("no fixture imports a DSP symbol
   the image lacks").
5. **Fixture.** One canonical fixture `tests/fixtures/modules/ui-word` (table in docs/TESTING.md): a machine that stores `block + 1` (the `block` word of
   `dk_voice_in`) and a page that draws a full-height column at `x = 8 + (word / 8) % 96` while the word is not 0. Rig case: `ui-word` after blocks 0 and 5.
6. **Device test, DT2.** In `core/runtime-tests`, `dsp: 'sharc'`, devices `['dt2']`. Install the fixture, open its page, play a note, take page frames
   (`framebufferGet`) at two emulated times, and find the column lit on every row of the plot (the test in `13f9b01`, `playheadX`). Assert: no column
   before the note, a column early in the note, the column moved by more than 20 pixels later, no fault. Reason for the device layer: only the firmware
   shows that the word reaches the page through the reply DMA and the record copy. The DN2 result is a unit test (item 2), not a device test.

## 8. Migration

- **SHOT.** In `shot.s` after the render, store `SHOT_ST_INDEX + 1` with `DK_UI_STORE` while the voice is not done; in `shot_range_draw` read the word for
  `f->track` and draw a column at the frame's x. The module's `since` becomes 0.13.1. DN2 draws no playhead until section 4's **[O]** is settled.
- **`jrs/loop_sampler`.** Restore the playhead of `13f9b01` with the import instead of the tick callback and the inline reader: the DSP store stays
  (`lsmp.s`), `link_tick` and `lsmp_play[]` go, page 2 calls `dk_dsp_link_ui_word` in its draw. The rig case `ui-word` in `tests/rig/lsmp.toml` and the
  DT2 device test `playhead.device.test.ts` come back unchanged.

## 9. Open items

- The DN2 place for the words (section 4).
- How the shared CF object gets `dsp_ui_words` (section 4).
- The measured DSP cost (section 5).
- Whether DSP imports get a `since` (section 6).
- The voice choice on DN2 for polyphonic tracks (section 3.4).

## 10. Issue body

> **Machines cannot show DSP state on their page (no playhead)**
>
> A machine's DSP code has no upstream way to publish a value that its ColdFire page can read, and the ColdFire side gets no note-on. A sample machine
> therefore cannot draw a moving playhead like the stock SRC page 2. SHOT has the same gap: `shot_range_draw` draws START and END but no cursor.
>
> The trace word `_dk_step` does not work: it is cleared before each module call (the last call of a block wins), exists only in `--trace` builds, and
> the machine rig does not place it. Reading the record in `dk_dsp_link_set_tick` takes the one callback slot from other modules.
>
> Proposal (`docs/plans/machine-ui-word.md`):
>
> - core/dsp-link defines `_dk_ui[16]`, exported by core/dyndsp; `sdk/dsp/contract/dk_ui.inc` adds `DK_UI_STORE(IREG, TRACK, VALUE, SCRATCH)`.
> - On the Digitakt II the block tail copies the 16 words into reply-record rows 17 to 24 (`+0x44`/`+0x48`, record words 381 to 529, free on DT2) and
>   clears them, so a track that stored nothing reads 0.
> - New import `i32 dk_dsp_link_ui_word(dk_dsp_link *dl, u32 track, u32 *out)`, `since = "0.13.1"` (a PATCH bump), `requires = "core/dsp-link"`.
>   Pages call it while drawing; no tick callback.
> - Per track, indexed by `dk_voice_in.track`, so modules cannot clobber each other.
> - Digitone II: those record bytes are effect-bus audio, so v1 does not copy there and the import returns `DK_E_NOT_FOUND`. A DN2 place is open.
>
> Cost: 48 DSP instructions per block in the tail, 8 per storing voice, none per block on the ColdFire.
>
> Tests: a rig `ui-word` check with a machine `_dk_ui` stand-in, tail and import unit tests, an assembly case (fits on both devices; `E_DSP_IMPORT`
> without the export), and a DT2 device test that sees a page column move while a note plays. A working version ran on a fork (DT2 1.17).
