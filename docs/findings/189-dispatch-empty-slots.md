# 189. The voice dispatch of an empty slot, and the guard scan

Rig counts (SHARC rig, `digikit/pluck`, steady blocks, DT2 1.17 and DN2 1.12) **[D]**. Both devices run the dispatch once per voice slot (32 voices on DT2, 16 slots
on DN2) as soon as a machine row is registered, whatever the slot holds.

## Before

| case | DT2 per block | DN2 per block (16 slots) |
| --- | --- | --- |
| stock (no slot installed) | 281 | 200 |
| slot installed, no row | 701 | 523 |
| 1 Pluck voice | 3,978 | 3,020 |
| 4 Pluck voices | 10,218 | 9,092 |

An empty slot with a row registered cost 58 instructions on DT2 (stock 8) and 61 on DN2 (stock 10): the stage 1 breadcrumb write, the type read and the mask test
on DT2; the type read and the mask test with a save and restore of R1, R2, I4, L4 on DN2. At 1 voice the 31 empty slots were 1,800 of the 3,978.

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

Rig counts, `digikit/pluck`, Python MachineRig, main `9c1f487c5` and this branch (instructions per 32-voice DT2 / 16-slot DN2 block, steady; the branch totals include the block hook's own call):

| case | DT2 main | DT2 branch | DN2 main | DN2 branch |
| --- | --- | --- | --- | --- |
| slot installed, no row | 677 | 561 | 523 | 384 |
| 1 Pluck voice | 3,978 | 3,119 | 3,020 | 2,612 |
| 4 Pluck voices | 10,218 | 9,467 | 9,092 | 8,591 |
| empty slot, row registered | 58 | 26 | 61 | 28 |
| slot 0 (main: builds the bitmap) | 1,939 | 1,893 | 2,105 | 2,061 |
| block hook alone, no row | | 24 | | 24 |
| block hook alone, a row | | 146 | | 131 |

The hook's own overhead (slot test, four saves and restores, the mask store and the jump) is 20 instructions; the rest is the mask scan (12 an active row, 4 for the end) and the bitmap
build (105 on DT2, 89 on DN2).
