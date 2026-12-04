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

## After

See the PR for the table. Assumption **[O]**: a type that changes to a registered one between the first slot and a later slot of one block is seen a block
late (the full path reads the type again for a set bit, so a removed or changed-away type is exact); this holds when the frame copy changes only before the
voice loop of a block.
