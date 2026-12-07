# 189. The voice dispatch of an empty slot, and the guard scan

Rig counts (SHARC rig, `digikit/pluck`, steady blocks, DT2 1.17 and DN2 1.12) **[D]**. Both devices run the dispatch once per voice slot (32 voices on DT2, 16 slots
on DN2) as soon as a machine row is registered, whatever the slot holds.

## Before

Main `9c1f487c5`, instructions per block over every voice slot (32 voices on DT2, 16 slots on DN2), steady, one script for main and the branch (`fullload.py` of the PR text: per-slot medians of blocks 6 to 19, composed to the whole block):

| case | DT2 per block | DN2 per block (16 slots) |
| --- | --- | --- |
| stock (no slot installed) | 281 | 200 |
| no module voice: runtime installed, no row registered, every slot's type a stock one | 1,886 | 1,093 |
| 1 Pluck track (2 voices on DT2, 1 slot on DN2) | 3,978 | 3,020 |
| 4 Pluck tracks | 10,218 | 9,092 |
| 16 Pluck tracks, every slot active | 35,178 | 33,380 |

**[C]** "No module voice" is the runtime installed with no machine row registered and every slot's type a stock one: what a user with no module machine on any track runs. The table measures exactly that (table zeroed, types 0, steady state, slot 0 then the other slots, plus the hook on the branch). The earlier figures (701 or 677 on DT2, 523 on DN2) do not reproduce on main: the scripts that gave them are not in the history, and no state of this rig gives them (every empty slot takes the stub, `_dv_run` and `_dv_idle`: 58 instructions on DT2, 61 on DN2). A first re-measure gave 1,871 on DT2; the same script with slot 0 at type 0 gives 88 for slot 0 and 1,886. DN2 reproduces at 1,093. The 1-track, 4-track and empty-slot rows reproduce exactly. Branch: 24 (hook) + 41 + 31 x 16 = 561 on DT2, 24 + 60 + 15 x 20 = 384 on DN2.

An empty slot with a row registered cost 58 instructions on DT2 (stock 8) and 61 on DN2 (stock 10): the stage 1 breadcrumb write, the type read and the mask test
on DT2; the type read and the mask test with a save and restore of R1, R2, I4, L4 on DN2. With one Pluck track (two voices) the 30 empty DT2 voices were 1,740 of the 3,978.

## Change

- `_dv_active`, one new word of the stubs (an import of core/dyndsp), built once per block by a **block hook** of core/dsp-voice (below), only when a row exists. A slot takes the full
  path when its bit is set; a clear slot returns to the stock renderer after one bit test (26 instructions on DT2, 28 on DN2). The bit is set for a type with a row, and on DT2
  also for a type of 7 or more (the stage 3 breadcrumb is the full path's). A clear DT2 slot still writes the stage 1 breadcrumb (`_dv_diag` word 12, the last step the watch
  reports when the core stops).
- The guard scan (`_dv_gcheck`, 32 or 64 words) loads word i+1 in the instruction that clears the sign of word i: 2 instructions a word, not 3.
- The bitmap macros and the scan are in `sdk/dsp/contract/dk_dispatch.inc`, used by the two stubs and the two dispatch files.
- `_dv_unpack_run` does not use the bitmap: it runs before the block hook (the frame consumer unpacks before it copies the block the second time), so a bitmap built by the hook would be
  a block old when a track's type changes.

## The block hook: where the build runs and why there **[D]**

The first version built the mask and the bitmap in slot 0 of the voice loop (about 120 instructions inside the first slot's call). A hook at the start of the block does the same work
once, outside any slot, so slot 0 is one more bit test and the rigs' conformance counts of a machine no longer include it (analog on DN2 was 1 instruction under its budget with
the slot 0 build).

| | site | function | anchor |
| --- | --- | --- | --- |
| DT2 1.17 | `0x1c307a`, `R12 = 0x252d3c` (`0f0c 0025 2d3c`, 48 bits) | `FUN_1c2b24` | the declared, unused `dsp.frame.site.frame_rx.copy_block`: `sharc_func`, reloc hash `55a5d845...`, offset `0x556` |
| DN2 1.12 and 1.11 | `0x1c3038`, `R12 = 0x257e6c` (`0f0c 0025 7e6c`, 48 bits) | `FUN_1c2712` | the same declaration, `rule.dn2`: `sharc_func`, reloc hash `4cc8a46b...c010` (the hash of the `frame_base` declaration), offset `0x926` |

Both sit after the last write of the type words (DT2: loop end `0x1c306f`; DN2: `0x1c3033`) and before the call of the voice loop (DT2 `0x1c3083`, DN2 `0x1c3044`). The hook is
`dsp.frame.hook.frame_rx.copy_block` (mode `before`); core/dsp-voice's `_dv_block` is its target, and the tail patchkit generates (`hook.dsp.frame.site.frame_rx.copy_block.tail`,
the extern `_dv_blk_back`) runs the displaced `R12 = ...` and continues. DN2 1.11 resolves the same rule: the port file lists the site at `0x1c3038` with the same bytes as 1.12
(sha256 `11bb05f6...`), so no second anchor is needed. (DN2 1.11 remains a patchkit port; core/dsp-voice itself targets DT2 1.17 and DN2 1.12.)

**[V]** A second agent checked the two sites against the image bytes, the resolver lockfiles and the firmware sha256s on DT2 1.17, DN2 1.12 and DN2 1.11: R4, R8 and R12 are dead at both sites and no other hook or patch overlaps them.

What is live at the site, from the image bytes: R4, R8 and R12 are loaded by the three instructions after it (DT2 `R12`, `R8 = 0x2506ec`, `R4 = 0x2412c8`; DN2 `R12`, `R8 = 0x2554b8`,
`R4 = 0x241298`), so they are dead and the build uses them without saving. The flags are dead. SIMD is off (`MODE1` PEYEN is cleared at `0x1c3072` on DT2 and not set after `0x1c283f`
on DN2; the hook's declaration says `simd = false`). I4 is live on DN2 (`I5 = modify(I4, 0x922)` follows). The stub saves what the build clobbers beyond the three: I4, L4 (zeroed
for the table walk), R3 and R5, in four words `_dv_bs`.

Guarantees:

- **This block's types.** The hook runs after the last copy loop and before the voice loop in the same call of the frame consumer, so mask and bitmap are built from the words every
  slot of the block reads, including a row registered or freed since the last block.
- **Types of 7 or more (DT2) and unregistered types** behave as before: DT2 sets the bit for 7 or more, a type below 7 or without a row is clear.
- **No stale bitmap.** The hook builds only when the dispatch service is installed (slot `voice_render` set); with the slot clear it zeroes `_dv_mask`, so a slot reads nothing but 0 until
  the next block builds both. A service installed mid-block (slot set after the hook ran) therefore sees mask 0 and takes the stock path for that block; after boot the words are zero.
  The bitmap is read only behind a non-zero mask.
- **No service, no cost beyond 5 instructions** (the slot test of 3, the mask store, the jump to the tail).
- **A second user of the site.** `core/overdrive` declares it too. A hook has one claim, so two modules cannot both hook it; the second would chain onto `_dv_block` the way core/dsp-link
  lets another object chain onto its tail (`_dl_tail_chain`, docs/design/dn2-sample-pool.md 2.5): an optional extern called before the jump to `_dv_blk_back`, which saves every register it uses
  and ends in `_dv_blk_back`. That is about 3 instructions a block when nothing is chained and a change to the claim of overdrive; it is not built here because no module uses it.

## Why the bitmap is exact: every writer of the type words runs before the voice loop **[D]**

The bitmap is built by slot 0 of a block from the type words (DT2: the short words at `0x255970 + 2t`, `_fw_type_cache`; DN2: frame halfwords `74 + v`, at
`0x25c48c + 148`). A slot is wrongly skipped only if a type becomes registered between slot 0 and a later slot of the same block. Static check on DT2 1.17 and
DN2 1.12 (sharcdb: literals, edges; finding 04 "Lane G1" for the DMA):

- **The words are a working copy, written by two copy loops of the frame consumer and nothing else.** The SPI receive DMA lands in the rings (`command_word`:
  DT2 `0x264220`/`0x265220`; DN2 `0x2c29d0`/`0x2c39d0`), not in the copy. DT2: `FUN_1c2b24` copies 512 words into `0x2558dc` (loop at `0x1c2c79`, taken only when the
  gate `DM(0x2567dc)` allows) and again unconditionally (loop at `0x1c3069`). DN2: `FUN_1c2712` copies 672 words into `0x25c48c` (loop at `0x1c287a`, with its twin at
  `0x1c302d`). The only literals of the copy base are `0x1c2c71`, `0x1c305a` (DT2) and `0x1c2877`, `0x1c301a` (DN2); the type address `0x255970` is a literal only at
  `0x1c26ce` (`FUN_1c24e9`, the unpack) and `0x1c33c1` (`FUN_1c3289`), both reads. No literal into the DT2 copy region lies in `FUN_1c642a` or its callees.
- **Both devices call the voice loop after the last copy, from the same function.** DT2: `FUN_1c2b24` calls `FUN_1c642a` at `0x1c3083`, which calls the render function
  `FUN_1c4ecf` (the hook site, its only caller is `0x1c642a`); the second copy loop ends at `0x1c306f`. DN2: `FUN_1c2712` calls `FUN_1c8ef1` at `0x1c3044`, which calls the
  render function `FUN_b8251b` (the hook site); its twin copy ends at `0x1c3033`. The unpack calls (`0x1c2c9a`, `0x1c2ca9` on DT2) also precede the call.
- So the type words are written before the first voice of the block and are constant through the voice loop; the block hook's build sees what every slot sees. A type that
  changes between blocks is seen by the next block's build (rig test `dsp-active.rig.test.ts`, both devices). No other writer exists in the images by literal sweep;
  a store through a register pointer that was never loaded from the region's literals would not show, which no finding has observed.

## After

Rig counts, `digikit/pluck`, Python MachineRig, main `9c1f487c5` and this branch (instructions per 32-voice DT2 / 16-slot DN2 block, steady). The branch columns are the slots **plus the block hook**, which is the runtime's own per-block overhead (see "Where the hook is counted"):

| case | DT2 main | DT2 branch | DN2 main | DN2 branch |
| --- | --- | --- | --- | --- |
| no module voice (installed, no row) | 1,886 | 561 | 1,093 | 384 |
| 1 Pluck track | 3,978 | 3,119 (-859) | 3,020 | 2,612 (-408) |
| 4 Pluck tracks | 10,218 | 9,467 (-751) | 9,092 | 8,591 (-501) |
| **full load: every slot active (16 tracks = 32 voices on DT2, 16 slots on DN2)** | 35,178 | 34,859 (-319) | 33,380 | 32,507 (-873) |
| empty slot, row registered | 58 | 26 | 61 | 28 |
| slot 0 with a voice (main builds the mask only, not the bitmap) | 1,939 | 1,893 | 2,105 | 2,061 |
| block hook alone, no row / a row | | 24 / 146 | | 24 / 131 |

Full load is the case where nothing is skipped: the branch is still lower than main on both devices. A full block pays the hook (146 and 131) and skips no slot, and comes out ahead because an active slot is also cheaper on the branch (measured per active track on DT2: 1,868 + 300 against 1,897 + 299, 28 fewer; per DN2 slot: 2,021 against 2,085, 64 fewer), and slot 0 drops by 46 and 44 because it no longer builds the mask.

**One track at 1 voice.** One Pluck track has two voices on DT2, so 30 of the 32 DT2 slots are empty: 30 x 32 (58 down to 26) - 146 (the hook) + about 46 (slot 0) = about 860 saved (859 measured). DN2: 15 x 33 (61 down to 28) - 131 + 44 = 408.

The hook's own overhead (slot test, four saves and restores, the mask store and the jump) is 20 instructions; the rest is the mask scan (12 an active row, 4 for the end) and the bitmap build (105 on DT2, 89 on DN2).

### Where the hook is counted

The block hook runs once per block in the frame consumer, so it belongs to no voice: it is **runtime overhead per block**, counted with the runtime adapter, never in a machine's budget.

- `MachineRig` (TS) reports it per block as `MachineBlock.hook` and `hookProfile` (and `blockInstructions`); the machine conformance budget (`worstSteady`, `worstNoteOn`) stays the module's call alone, as the budget is per voice.
- `rig_profile.ts` adds the hook's pcs to the profile; the address map names them as the runtime's, so `module:cost` prints "runtime adapter around it: N per block, the block hook included (not the module's)". Its `others_per_block` therefore includes the hook.
- `tools/patchkit/pk_adapter_cost.py` prints "block hook (per block, no voice's)" next to idle, note-on and steady.
- The Rust `dsp-quality` rig runs the hook before every measured call and reports no runtime overhead.

### What the rigs check of the hook

All rigs run the real hook with the same hostile registers (`BLOCK_REGS`, Rust included: `machine/block_hook.rs`), with MODE1 and ASTAT seeded, and compare after it, in the one place that runs it per rig: ASTAT bits outside the dead flags, MODE1 and the depths of the PC, loop, status and call stacks must be unchanged. The hook compares and shifts, so the arithmetic, multiplier and shifter flags (ASTAT bits 0-13) and the compare accumulator (bits 24-31) change; those are dead at the site. The bit test flag and the flag pins stay, as does MODE1.

### Future: overdrive chaining

core/overdrive declares the same site; one hook has one claim, so core/dsp-voice owns it, and a second module would chain onto `_dv_block` (optional extern called before the jump to `_dv_blk_back`, saving every register it uses, about 3 instructions a block). It is not built here: no module uses it.
