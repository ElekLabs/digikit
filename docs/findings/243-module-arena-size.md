# 243: the module arena at 1 MiB and 2 MiB

Question: can `ARENA_BYTES` grow from 512 KiB (`524256`) to 2 MiB (`2097120`) on DT2 1.17, DN2 1.12 and Syntakt 1.42? Measured in the emulator, ColdFire with the DSP link stand-in, on images built with a local `2097120` (not committed). No hardware. Marks: **[D]** measured or read once here, **[O]** open. Nothing is **[V]**.

## Verdict **[D]**

2 MiB fits in the buddy heap on all three: no allocation failed or would have failed in any recorded or replayed sequence. That holds for the old-format project load on the Digitakt II after the claim, the largest load found (five blocks of up to 14.5 MB, given each time). With all services loaded no module is refused (arena used: DT2 663,344, DN2 528,320, Syntakt 452,144 bytes; the module sets differ by port).

## Method

A PC probe (`pc.probe.set`) at `dkrt_new_exit` (every operator new, block and size) and at the entry of free, armed before a cold boot: 788 k events (DT2), 535 k (DT2 with an old-format boot project), 777 k (DN2), 65 k (Syntakt). The sequence was replayed through the stock rule (LIFO free list per order, smallest order first, lower half returned, merge with a free buddy of the same size), with the arena request at 0, 512 KiB, 1 MiB and 2 MiB. The replay gives the real free lists at the end of the DT2 run exactly; a preempted task records an allocation out of order in 0.4% of DT2 cases, and the check resynchronises those.

Driven: cold boot, SAVE PROJECT AS, LOAD PROJECT twice, CREATE NEW, LOAD again, pattern copy and paste (DT2, DN2), the SAMPLES menu and +Drive browser (DT2). Syntakt: see "Syntakt".

## Heap, in bytes

| | DT2 | DN2 | Syntakt |
| --- | ---: | ---: | ---: |
| heap | 33,554,432 | 33,554,432 | 16,777,216 |
| free at rest, 512 KiB (today) | 26,107,728 | 28,728,032 | 12,361,216 |
| free at rest, 1 MiB | 25,583,440 | 28,203,744 | 11,836,928 |
| free at rest, 2 MiB | 24,534,864 | 27,155,168 | 10,788,352 |
| smallest free after the claim, 2 MiB | 8,088,656 | 27,127,584 | 10,580,944 |
| largest free block then, 2 MiB | 4 MiB | 16 MiB | 8 MiB |
| largest free block at rest, any size | 16 MiB | 16 MiB | 8 MiB |

The DT2 figures of the third and fourth rows are while a 16 MiB block of a project load is held; the others are from the runs below.

Free blocks at rest with 2 MiB, after the claims (size x count):

- DT2: 16M, 4M, 2M, 1M, 256K, 64K, 16K x3, 8K x3, 4K x2, 2K x2, 1K x2, 512, 256 x3, 128 x3, 64, 32 x2, 16 x5.
- DN2: 16M, 8M, 1M, 512K, 128K, 64K x2, 32K x2, 16K x3, 8K x3, 4K x2, 2K x2, 1K, 512, 256 x3, 128 x2, 64, 32 x3, 16 x4.
- Syntakt: 8M, 2M, 256K, 32K, 4K, 2K, 512 x2, 256, 128, 32 x2, 16 x4.

## The large requests

- **DT2.** A project load can take five blocks of 12,842,036, 12,837,908 (twice), 14,521,364 and 14,521,876 bytes, one at a time (finding 218); each rounds to the 16 MiB half. After the claim that half is free at every arena size.
- **DN2.** No request above 1.5 MB apart from our own claims.
- **Syntakt.** The boot project is converted through 13 blocks of 3.6 to 4.1 MB (4 MiB each), before the claim. The stock conversion holds **one at a time**: each is freed before the next is asked for (read from the recorded sequence, as on the DT2). After the claim one 8 MiB block is free, so there is room for two (three without the runtime), and no sequence asked for more than one.

## Loads and work after the claim, 2 MiB **[D]**

Each window starts from a walk of the free lists and the bitmap, is replayed, and ends with a second walk that matches the replay. No request was refused in any.

| Case | Smallest free | Largest block then | Largest request |
| --- | ---: | ---: | ---: |
| DT2: LOAD of an old-format project (container version 3, seeded from 1.16), with 1,022 samples named by its table | 8,174,624 | 4 MiB | 14,521,876 |
| DT2: two old-format slots loaded back to back | 8,088,656 | 4 MiB | 14,521,876 |
| DT2: then LOAD of a project saved by 1.17 (version 5) | 8,111,280 | 4 MiB | 14,521,876 |
| DT2: the same old-format project loaded again | 24,319,168 | 16 MiB | 32,768 |
| DT2: RECORDER page, record, save, PROJECT RAM list | 24,319,168 | 16 MiB | 32,768 |
| DT2: pattern pasted to 8 patterns, SAVE AS, loads | 24,197,360 | 16 MiB | 143,640 |
| Syntakt: CREATE NEW twice | 10,580,944 | 8 MiB | 1,272 |

- The version 5 load also took the five blocks, while an earlier run's load of a fresh project took none. Which loads convert is not established **[O]**.
- Recording works with no audio input in DSP mode `link`; the recording buffers are not firmware-heap blocks (largest request 32,768).
- The sample table names 1,022 distinct samples (bank A checked on screen), which is about 10 MB of audio: the slots are full, the 400 MB of sample memory is not **[O]**. A load made about 1,000 requests of 32 KB.
- The Syntakt has no older firmware to seed an old-format slot, and CREATE NEW converts nothing, so an old-format load after the claim was not reached **[O]**. Its blocks are 4 MiB, one at a time, against a free 8 MiB block.

## What depends on `ARENA_BYTES` (static reading) **[D]**

- Source: `runtime/core/abi.toml`, and `[limits] arena_bytes` of the three device files, which `patchkit gen` requires to be equal. Generated: `gen_abi.rs`, `dkrt.h` (`DKRT_ARENA_BYTES`), `abi/src/profiles.rs`, `sdk/gen/catalogue.json`.
- Runtime: the claim, the arena bounds, the invariants, the manifest's fit sheet (CAPACITY and MEMORY figures follow), and a module image's bss limit (`abi/src/image.rs`: larger is `E_FORMAT`). DSP area and DSP transfers are separate (`dsp_area_bytes`).
- Tests read the constant or the device data; the `524288` in the fit tests are their own fixtures. No test was run **[O]**.
- ABI: `runtime-abi` classes a changed constant as breaking, which widens the gate; it is not a version bump by itself. An older runtime refuses a module with more than 512 KiB of bss with `E_FORMAT`, not `E_CONTRACT`; a PATCH plus a floor would name the reason (a choice for review).
- Per device: not today. It is one compile-time constant; per device needs the runtime to read the size from its device record, in `arena`, `invariants`, the manifest and the image check.
- Flash: yes. The claim is in the resident runtime of the OS image.
- Boot time: the arena is cleared by the zeroing hook of operator new (finding 218; 2 MiB is under its limit of a quarter of the heap). From that finding's 5.2 MB in 13 to 15 ms, 2 MiB takes about 6 ms against 1.5 ms. Not timed here.

## Syntakt

Heap 16 MiB (descriptor `0x402d5324`, order 0x14). The cold-boot record holds the boot project load. SAVE PROJECT AS and LOAD PROJECT were then driven by key name on a second boot with the probe armed after it: 47,548 allocations, none refused, the largest 1,432 bytes.

## Cheaper alternatives

Services could take work memory only when used (project about 43 KB, samples 46 KB, machines 26 KB of bss: about 115 KB). That fits today's 512 KiB with little left for modules, adds a failure path at the moment of use, and fragments the arena, so it does not replace a larger one. 1 MiB (`1048544`) holds everything measured here (DT2 uses 663 KB) with about 380 KB spare, and costs 512 KiB of heap less than 2 MiB. The size must stay 2^n minus the 32 guard bytes, or the buddy rounds up to the next power of two.

## Open **[O]**

- Hardware.
- Export or import over USB was not driven. `usb-fast` takes up to 1 MiB (the firmware heap first, then the arena; decision below).
- Sample memory full by bytes; a large project made by a user (the fixtures give the factory preset project with patterns copied; the project objects have a fixed size).
- Syntakt: an old-format load after the claim.
- Bank copy was not driven.
- No test was run with the larger size.

## Decision (2026-12-26)

The arena is 2 MiB on all three devices (`ARENA_BYTES = 2097120`, runtime 0.21.3). The sections above record the measurements taken before the change.

A file whose load fits no 512 KiB arena declares runtime 0.21.3 (`large_arena` in `sdk/decl/version.toml`; patchkit derives it from the arena need the runtime's fit compares, `dkheader::Needs::arena_total`: the module block with its record, its claims and its DSP transfer image), so an older runtime refuses it with `E_CONTRACT` and not with `E_FORMAT`. A module that fits 512 KiB by itself but not beside others gets `E_NOMEM` on an older runtime, which already names the reason.

A boot whose heap has no 2 MiB block stays core-only with `CORE_MEMORY`, with no smaller second size: the measurements found a block on every device, and a fallback size would be a path that no run takes, under which the module floor, the fit sheet and CAPACITY would mean something else.

The system package asks the resident for the arena's size (`ArenaFns::size`) and holds no copy. A package of runtime 0.21.2 or older holds 524,256: on a 2 MiB arena the record of a refused module lies at the top, the package's invariant 5 calls it outside, and every later load gets `E_TABLE` until a restart **[D]** (read from the code; not run on a device). The resident table is therefore major 5 (`resident.rs`), and the new resident refuses such a package at its header: between the flash and the copy of the new package the boot is core-only, `PACKAGE INCOMPATIBLE`, not counted as a crash. It is not a runtime MINOR: `version.toml` names imports, the module file format, the store format and the SysEx protocol.

`usb-fast` asks the firmware heap first for its staging buffer and the arena second. It used to ask the arena first: a 512 KiB arena could never give 1 MiB, but the 2 MiB arena can, and would then hold it for the transfer session, so that a module load at that moment could fail **[D]** (host test `uf-host.c`, no device run).
