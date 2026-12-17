# Module limit 64: memory is the only limit

Branch `feat/module-limit-64`, stacked on the records reflash (#999). Marks: **[D]** measured here, **[O]** open.

## What changed

- `[limits.max] modules` is 64 (`REC_CEIL`, `BOOT_ROWS`). The card's head record keeps `sel_v1_paths` = 8 and the old MODULES form keeps `service_record_base` = 8: both moved to `[limits.format]`, no longer the same number as the ceiling.
- The boot loads every path of the selection (head record and tail file) through `BootPaths`; the hooks `read_tables` and `load` carry the tail pointer and count.
- Protocol, capability `PAGED_LISTS` (bit 25): MODULES flag bit 1 (kinds form), LOADS version 3 paged by `start`; see `docs/design/digikit-upload.md`.
- CAPACITY: `core.modules` (limit 64) and `core.selection` (limit `SEL_CEIL` 64) are limit kind `internal` (4); `core.arena` is the bound.
- Menu MEMORY page: two rows replace the bar and `n/8`: `MODS ........ 12` (loaded modules) and `FREE ........ 412 K` (arena free). The menu saves its selection through the paged API.

## Widths tied to the ceiling

| Item | Before | After |
| --- | --- | --- |
| `Describe::table_check(used: u32)` | 32-bit mask | `RecordMask` (words of 32 bits, 8 bytes at 64) |
| loader `processor_work: u32` | mask | `RecordMask` |
| `CLAIM_MAX` / ledger claims | 128 (1,024 B) | 256 (2,048 B), assert `>= 3 * REC_CEIL`; sheet spans widened to `u16` |
| `STICKY_KEYS` | 64 | 64, assert against the pools (machine types, LFO waves), not the module count |
| `DKRT_INDEX` (resident) | 32 B | 256 B |
| `DkrtBootInfo` | 264 B before the heap words | 1,664 B (rows `64 + 25 * BOOT_ROWS`) |
| boot report rows | stack, 480 B | one static, 3,840 B |
| `IN_FLIGHT`, `DRAINING` | 8 B each | 64 B each |
| `BLOCKS`, `DKRT_CTXS`, `DKRT_TICKS`, `QUEUE`, `INFO_ROWS`, `DKRT_DSP_RANGES` | 64, 160, 80, 58, 360, 880 B | 512, 608, 304, 394, 1,368, 3,344 B |

## Sizes (patchkit size, before to after)

- Resident object: text 133,456 to 133,810, data 7,521 to 7,525, bss 237,936 to 238,160.
- Package object: text 258,106 to 258,908, data 30,922 to 68,176, bss 57,993 to 135,505. Fat per-record state, in order: `LOADER` 30,524 to 83,056 (header tables 896 B a row), `files::JOBS` 12,772 to 48,500 (638 B a record), lifecycle `RT` 14,660 to 34,540. **[O]** moving these into the arena (allocated per loaded module) would return about 100 KB; the package block is a buddy-sized heap claim, so 462 KB of 512 KB still fits.

## Open

- The +Drive card builder and the test card record still write the 8-path head only.
- The menu's module list holds `DKRT_SCAN_MAX` (32) files. 128 was tried with the identity entry: it adds 44,448 B of package bss (the menu's tables, 463 B an entry), and the system package then passes 512 KiB.
- Device runs: see the PR text.
