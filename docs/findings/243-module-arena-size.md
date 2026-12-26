# 243: the module arena at 1 MiB and 2 MiB

Question: can `ARENA_BYTES` grow from 512 KiB (`524256`) to 2 MiB (`2097120`) on DT2 1.17, DN2 1.12 and Syntakt 1.42? Measured in the emulator, ColdFire with the DSP link stand-in, on images built with a local `2097120` (not committed). No hardware. Marks: **[D]** measured or read once here, **[O]** open. Nothing is **[V]**.

## Verdict **[D]**

2 MiB fits in the buddy heap on all three: no allocation failed or would have failed in any recorded or replayed sequence. With all services loaded no module is refused (arena used: DT2 663,344, DN2 528,320, Syntakt 452,144 bytes; the module sets differ by port).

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
| smallest free after the claim, 2 MiB | 24,489,616 | 27,127,584 | 10,779,696 |
| largest free block after the claim, any size | 16 MiB | 16 MiB | 8 MiB |

Free blocks at rest with 2 MiB, after the claims (size x count):

- DT2: 16M, 4M, 2M, 1M, 256K, 64K, 16K x3, 8K x3, 4K x2, 2K x2, 1K x2, 512, 256 x3, 128 x3, 64, 32 x2, 16 x5.
- DN2: 16M, 8M, 1M, 512K, 128K, 64K x2, 32K x2, 16K x3, 8K x3, 4K x2, 2K x2, 1K, 512, 256 x3, 128 x2, 64, 32 x3, 16 x4.
- Syntakt: 8M, 2M, 256K, 32K, 4K, 2K, 512 x2, 256, 128, 32 x2, 16 x4.

## The large requests

- **DT2.** An old-format project is converted through five blocks of 12.8 to 14.5 MB, one at a time (finding 218). The run with a boot project seeded from 1.16 made them: each takes the upper 16 MiB half. After the claim that half stays free at every arena size, so such a request succeeds. Those conversions ran before the arena was claimed here; the load of an old project after the claim was not driven **[O]**.
- **DN2.** No request above 1.5 MB apart from our own claims.
- **Syntakt.** The boot project is converted through 13 blocks of 3.6 to 4.1 MB (4 MiB each), before the claim. After the claim one 8 MiB block is free, so two 4 MiB blocks can live at once at every arena size, 512 KiB included; a third could not (without the runtime there is room for three).

Lowest margin: DT2 lower half, 7.7 MB free with 2 MiB (16 MiB held back for the conversion). DN2 10.3 MB. Syntakt 10.8 MB of 16 MiB.

## What depends on `ARENA_BYTES` (static reading) **[D]**

- Source: `runtime/core/abi.toml`, and `[limits] arena_bytes` of the three device files, which `patchkit gen` requires to be equal. Generated: `gen_abi.rs`, `dkrt.h` (`DKRT_ARENA_BYTES`), `abi/src/profiles.rs`, `sdk/gen/catalogue.json`.
- Runtime: the claim, the arena bounds, the invariants, the manifest's fit sheet (CAPACITY and MEMORY figures follow), and a module image's bss limit (`abi/src/image.rs`: larger is `E_FORMAT`). DSP area and DSP transfers are separate (`dsp_area_bytes`).
- Tests read the constant or the device data; the `524288` in the fit tests are their own fixtures. No test was run **[O]**.
- ABI: `runtime-abi` classes a changed constant as breaking, which widens the gate; it is not a version bump by itself. An older runtime refuses a module with more than 512 KiB of bss with `E_FORMAT`, not `E_CONTRACT`; a PATCH plus a floor would name the reason (a choice for review).
- Per device: not today. It is one compile-time constant; per device needs the runtime to read the size from its device record, in `arena`, `invariants`, the manifest and the image check.
- Flash: yes. The claim is in the resident runtime of the OS image.
- Boot time: the arena is cleared by the zeroing hook of operator new (finding 218; 2 MiB is under its limit of a quarter of the heap). From that finding's 5.2 MB in 13 to 15 ms, 2 MiB takes about 6 ms against 1.5 ms. Not timed here.

## Syntakt

Heap 16 MiB (descriptor `0x402d5324`, order 0x14). The cold-boot record holds the boot project load. SAVE PROJECT AS and LOAD PROJECT were then driven by key name on a second boot with the probe armed after it: 47,548 allocations, none refused, the largest 1,432 bytes, so a current-format project loads into objects the firmware already has. An old-format project loaded after the claim was not driven **[O]**; its 4 MiB blocks fit the free 8 MiB block as above.

## Cheaper alternatives

Services could take work memory only when used (project about 43 KB, samples 46 KB, machines 26 KB of bss: about 115 KB). That fits today's 512 KiB with little left for modules, adds a failure path at the moment of use, and fragments the arena, so it does not replace a larger one. 1 MiB (`1048544`) holds everything measured here (DT2 uses 663 KB) with about 380 KB spare, and costs 512 KiB of heap less than 2 MiB. The size must stay 2^n minus the 32 guard bytes, or the buddy rounds up to the next power of two.

## Open **[O]**

- Hardware.
- Sample load into project RAM, SAMPLING recording, and export or import over USB were not driven. `usb-fast` takes up to 1 MiB (arena first, then the firmware heap).
- A project with many samples and patterns made by a user: the fixtures give a small one. The project objects have a fixed size; per-sample allocations were not measured at scale.
