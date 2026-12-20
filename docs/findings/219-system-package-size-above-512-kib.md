# 219: the system package above 512 KiB: a false write-watch alarm, not an overlap

Question: `tests/patchkit/test_patchkit_cmodules.py` (`pk_cdemo` write watch, dn2-1.12) passes with 0 events on main (package 518,632 B placed) and fails with 536,688 events on the module-identity branch (536,680 B placed). Does the package above 524,288 B collide with stock code, or is the package refused?

## Verdict **[D]**

A **false alarm of the proof's watch**, not an overlap and not a refusal. Hypothesis (b) holds; (a) and (c) do not.

- (c) No refusal: on the branch the same run logs `load ok` (module result 0), the module's 64-bit results are right, and the probe boot reads a package block of 536,688 B (`DKRT_MEM`).
- Events: all 536,688 (dn2) and 321,001 (dt2) events come from three firmware PCs, one decompressor in the stock image (dn2 `0x40136820..0x40136984`, a bit-reader LZ routine; dt2 `0x40138470..0x40138582`). No other PC wrote into the watched block: the runtime and the package are allowed by PC, so any other writer would have been counted.
- Stock itself decompresses one ~837 KB stream (836,956 B, `0x4484bbf1..0x4491814c`) into the free heap there at 27 M to 49 M instructions (stock firmware without our objects, same writes). The watch is armed from boot and covers the claimed range for the whole run, so it counts that earlier stock use.
- Our claim comes later: the first runtime write into the arena is at 300 M instructions and into the package block at 301 M; the last decompressor write is before 47 M. The heap only hands out a free block, so the stock buffer was freed before the claim. Order of use: stock buffer (27 M to 49 M), free, our claim (about 300 M).
- Why only above 512 KiB: the heap is a buddy heap (finding 162). On main the package (518,640 B) and the 512 KiB arena fill one 1 MiB block (package `0x4474bc00`, arena `0x447cbc00`), so the stock buffer at `0x4484bc00` lies beyond our claim. At 536,688 B the package no longer fits the arena's buddy half: the arena is first at `0x4474bc00` and the package takes the next 1 MiB-order block at `0x4484bc00`, which is where stock decompressed earlier. The claim address moved; no write by stock happens after our claim.

Not measured **[O]**: the block order the heap reserved (we see the request length, `0x83070`, and the address; the 1 MiB class is read from the layout, not from the heap's descriptor on this run); the decompressor timing on dt2 (only its PCs are known there).

## The limit **[D]**

There is no cliff at 524,288 B on DN2 1.12 or DT2 1.17. Stage 1 asks the heap for `placed_bytes` rounded to 16, plus two guards (`PackagePlacer::begin` -> `RuntimeMemory::claim_package`). Above 512 KiB the buddy gives a 1 MiB block; at the boot hook both devices have a free 1 MiB block and free 2, 4, 8 and 16 MiB blocks (finding 162, section on free lists). So the package may grow to about 1 MiB (1,048,544 B) on both devices, and beyond it the claim takes a 2 MiB block. A refusal (`MemoryRefused`, core-only boot) needs the heap to have no block of the class free; none of that was seen. The proof's failure is the proof's, so the fix is in the proof, not in the package size. 17 KiB over 524,288 B (PR 1286) and 522,140 B (PR 1220) are both fine at run time.

## Two size measures **[V]**

| Measure | What it counts | main | branch |
| --- | --- | --- | --- |
| `patchkit size` (package object) | text + data + bss of `core/runtime/build/package.dko.json` only | 482,451 | 499,802 |
| placed (stage 1 asks the heap) | `32 + image + max(4 * relocs, bss)` of the linked body header | 518,632 | 536,680 |

The difference (36,181 on main, 36,878 on the branch) is the DIGIKIT menu object linked into the package by `syspkg build ... --part runtime/apps/digikit-menu/build/digikit-menu.dko.json`: on the branch 15,872 B text+data and 20,674 B bss, plus alignment and the 32-byte body header. `patchkit size` does not count that part. Body header words (dn2 branch): image 375,792, bss 160,856, relocs 7,519; main: image 358,512, bss 160,088, relocs 7,428. The number the placer requests, and the one to quote for the heap, is the placed one (`BodyHeader::placed_bytes`, `runtime/core/sdk/src/syspkg/body.rs`); the relocation table lives in the bss area, so relocs only count if `4 * relocs > bss`.

Runs: `uv run python -m tools.patchkit.pk_cdemo proof --image dn2-1.12` (and `dt2-1.17`) on the branch and on main; the heap claim and PCs from `DKRT_MEM` and the write watch summary (`ww.summary.json`, `per_pc`).

## The fix and the size at 128 entries **[V]**

`DIGI_WRITE_WATCH_AFTER=store:HEXADDR` (`packages/emulator/boot/src/watch.rs`, `After::Store`) starts the watch at the first non-zero 32-bit store to an address. `pk_cdemo` arms it at the runtime's record of the package base in `DKRT_MEM` (`pk_dkrt.watch_env(at_claim=True)`): the claim itself, an event of the guest, not a time and with no allow-list of the decompressor. The watch then covers exactly the claimed blocks from the claim on.

- `pk_cdemo proof` passes with 0 write-watch events on dn2-1.12 and dt2-1.17 at both package sizes on this branch (scan limit 32: placed 536,680 B; scan limit 128: placed 581,144 B) and on main (patch applied in lane pkglimit-main, 518,632 B).
- Placed at 128 entries (`patchkit syspkg build` of this head: image 375,808, bss 205,304, relocs 7,518): 581,144 B, +44,464 B over the 32-entry 536,680 B; the heap claim in `DKRT_MEM` is 581,152 B on both devices (arena 524,288 B). The menu's `g_ent` is 28,160 B and `g_fit` 12,828 B in that build. That is well inside the ~1 MiB class. An earlier version of this section quoted 536,688 B for 128 entries: that run used a stale `dist/syspkg/runtime/system.dksp` (32 entries); `pk_cdemo` copies that file, so rebuild `core/runtime:package` before a proof.
- The watch still catches a real write after the claim: unit test `after_store_starts_at_the_claim_and_then_reports_a_foreign_write` (a store from a non-allowed PC after the claim counts; before the claim and a zero store do not).
