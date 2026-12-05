# 188. The voice dispatch of an empty slot, and the guard scan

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

- `_dv_active`, one new word of the stubs (an import of core/dyndsp): the first slot of a block builds it from the mask and the 16 type halves (about 120 instructions
  on both), only when a row exists. A slot takes the full path when its bit is set; a clear slot returns to the stock renderer after one bit test (29 instructions on DT2, 31 on DN2).
  The bit is set for a type with a row, and on DT2 also for a type of 7 or more (the stage 3 breadcrumb is the full path's). A clear DT2 slot still writes the
  stage 1 breadcrumb (`_dv_diag` word 12, the last step the watch reports when the core stops).
- The guard scan (`_dv_gcheck`, 32 or 64 words) loads word i+1 in the instruction that clears the sign of word i: 2 instructions a word, not 3.
- Both live in `sdk/dsp/contract/dk_dispatch.inc` and are used by the two dispatch files.
- `_dv_unpack_run` does not use the bitmap: the frame consumer runs before the voices of the block, so the bitmap is the previous block's and a track whose type
  has just changed would skip the knob 7 level.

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
- So the type words are written before the first voice of the block and are constant through the voice loop; slot 0's build sees what every later slot sees. A type that
  changes between blocks is seen by the next block's build (rig test `dsp-active.rig.test.ts`, both devices). No other writer exists in the images by literal sweep;
  a store through a register pointer that was never loaded from the region's literals would not show, which no finding has observed.

## After

See the PR for the table.
