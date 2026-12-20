# The stock Project leaves a field to the power-on clear, and zero on allocate

Issue 1300: on a Digitakt II with the runtime and a card that holds `digikit/system.dksp`, SAMPLING opens the stock Sampling page and the screen stays black. Cause and fix, DT2 OS 1.17.

## The stock fact **[D]** (image read once, confirmed by emulator write watches and by setting the word to 0, DT2 1.17)

- The stock reset code clears bss and the whole heap once (`0x400004b2`, `0x40312000..0x47e28470`). Its heap allocator, operator new (`0x4011e954`), is a buddy allocator that rounds a request up to a power of two and never zeroes (finding 162 section 1; allocator facts below).
- The Project constructor (`0x40044e28`) never writes Project+0xd4. That word is the recorder state (the Recorder singleton keeps Project+0x30 at +0x10, and reads +0xa4 of it: getter `0x40015f6c`). The Sampling page draw (`0x40021de0`) draws only for the states 0-4; any other value returns at `0x40022c6c` with nothing drawn, so the frame is black every frame.
- Stock works because its boot gives the Project (a request of `0x6e3c8`, a `0x80000` block) a block that nothing has written since the power-on clear.
- Early in the boot (about 33 M instructions) `0x400cd0d8` takes two 1 MiB scratch blocks, decompresses into them and frees them dirty. A different allocation sequence puts the Project on one of them: Project+0xd4 was `0x00520204`, written by the decompressor.

## Why the runtime exposes it

The runtime claims its memory from the stock heap at boot (arena, relay pool, the package block): `RuntimeMemory` over `FirmwareHeap`. The claims are correct, but they take the low blocks stock's boot objects would get next, so those objects move, and an object that relied on the power-on clear can land on a block stock itself freed dirty. Claiming from the top of the heap was ruled out (the stock load of an old project and a project copy ask for about 14.5 MB, which the buddy rounds to 16 MiB: only the upper half can supply it). Clearing the free heap once at the first claim covers the boot only: modules and the USB fast path keep allocating and freeing afterwards, so a stock object created later can still meet dirty memory.

## The fix: zero every block operator new gives

A hook at the one exit of operator new (`cf.mem.hook.new.exit`, site `cf.mem.site.new.exit`, offset `0x1ca`, the same function hash on DT2 1.17, DN2 1.11/1.12 and ST 1.42) calls `dkrt_new_exit(block, size)`: when `RuntimeMemory` has switched it on, it zeroes the requested size of a block that is not NULL. `RuntimeMemory::guarantee_zeroed_allocations` switches it on at the arena claim, before the runtime's first claim; before that the memory is stock. `FirmwareHeap` no longer zeroes: its claims go through the same new. The runtime's change of layout then cannot expose a stock object to dirty memory, whenever the object is created.

Only the requested size is zeroed (the buddy's slack beyond it is not part of any object).

### A request above a quarter of the heap is not zeroed

`RuntimeMemory` holds one word, the largest request to zero (0: off, the memory is stock), and the hook reads it. At the arena claim `RuntimeMemory` sets it to a quarter of the heap: the descriptor's block count (+0x14, anchor `cf.mem.site.heap.desc_lit`, read by `platform::fw_heap_bytes`) times 16, divided by 4; 8 MiB on the Digitakt II and Digitone II (32 MiB), 4 MiB on the Syntakt (16 MiB). The count is 2 to the power of the highest order on all three devices, so it is the size the buddy splits. When the descriptor cannot be read the word is the largest number, so every block is zeroed, and the boot logs `heap size unknown`.

A request that is larger rounds up to at least half of the heap. Why it can stay as it is:

- **[D]** Digitakt II: stock's boot objects stay in the lower half and nothing smaller was seen above 8 MiB, with and without the runtime, so only the upper half can hold such a block and no claim of the runtime moves it. Stock takes that place five times in one load (below) and cleans it never, so from the second block on its code meets dirty memory on stock too. The first block after a restart meets clean memory on both.
- **[O]** Digitone II: the same heap size and allocator; where its boot objects lie was not measured.
- Syntakt: the largest stock request known is 4 MiB (finding 162), which is at the limit and zeroed, so the rule leaves out nothing there.

Rule and tests: `memory/zero_limit.rs`.

## Allocator facts (DT2 1.17 and DN2 1.12 **[V]**, read by two agents, the second against the image bytes; ST 1.42 **[D]**, same function hash)

Descriptor (DT2 `0x402b45ac`, DN2 `0x4029f0dc`, ST `0x402d5324`): +0 init, +4 base, +8 bitmap, +0xc the free-list heads (one i32 block index per order, -1 empty), +0x10 highest order (DT2/DN2 0x15, ST 0x14), +0x14 count of 16-byte blocks, +0x18 live count. The bitmap has one bit per block, set on the last block of an allocated chunk. A free chunk holds a node at its start (checksum, previous, next index) and its size in blocks in its last word. operator new takes the heap mutex, rounds, finds a free chunk of the order or splits a larger one, sets the bitmap bit, releases the mutex and returns the block at `0x4011eb0c`; the common exit is `0x4011eb1e` (`movem.l (sp),{d2-d7 a2-a6}; lea 0x2c(sp),sp; rts`), reached with d0 = the block, or 0 when none, and the requested size at 0x30(sp).

## Measured **[D]**

Emulator, DT2 1.17, cold boot from reset, no DSP, the `device` patch set, with a card that holds the system package:

| Point | Zeroing calls | Bytes asked | Instructions |
| --- | --- | --- | --- |
| Boot, from the switch-on to 30 s | 55,391 | 8.54 MB | 13.9 M |
| Opening SAMPLING (idle churn subtracted) | about 15,000 | about 0.24 MB | about 1.3 M |

- 3,538 allocations come before the switch-on and are left as stock. Large blocks cost about 1.25 instructions per byte, and a call about 100 instructions besides.
- At 250 MHz and one instruction per cycle (an assumption; memory stalls add to it) that is about 56 ms over the boot and 5 ms for opening SAMPLING. The time on the device was not measured.
- The largest block seen at boot is the 1,491,968 bytes that stock takes late in its boot.
- **[C]** An earlier version of this finding said that only an old-format project reaches the large blocks. The first project load after a restart does too: stock takes five blocks one after another, 12,842,036, 2 x 12,837,908, 14,521,364 and 14,521,876 bytes (the chain of old storage versions), in one main-loop pause. Zeroing them cost about 1.25 instructions per byte, not 75 ms but about 750 ms in that pause.
- Project+0xd4 reads 0 before and after SAMPLING. With the hook off, the SAMPLING device test fails (black screen); with it on, the page draws.

## Cost of zeroing large blocks **[D]** (emulator, DT2 1.17, 132,000 instructions per ms, 2026-12-20)

- First project load after a restart (`lfo-shape-project`): one pause of 1,479 ms, 751 ms of it zeroing the five blocks above (about 728 ms without it), over the 1,000 ms stall limit of the device tests. A second pause is 927 ms, 138 ms of it zeroing about 5 MB in 850 blocks.
- The later loads make about 89,000 small allocations, with a median of about 100 instructions per hook call, and 1,028 blocks of about 4 KB at 5,194 instructions each.
- Rename and save of a project (`project`, rename pause allowed up to 2,000 ms): 2,538 ms with every block zeroed (1,304 ms of it in the hook, the same five blocks), 1,261 ms with the limit above.
- With the limit (`lfo-shape-project`, DT2, same instrumentation): the five-block pause is 729 ms with no zeroing (was 1,479 ms).
- The clear is `dkrt_zero_block` (`runtime/core/src/cf/tramp.s`): 16 bytes per `movem`, the size rounded up to 16 (a block of operator new is 16-byte aligned and a multiple of 16 long, so it never writes past it). Before it, the clear took 149 ms in the pause after the five blocks (920 blocks, 5.3 MB); with it 13 to 15 ms (894 and 828 blocks, 5.2 and 4.9 MB).
- Stock spread of that pause, two runs each: this build 899 and 840 ms, 15 and 13 ms of it zeroing; the same build with the zeroing off 905 and 846 ms. So the pause is stock's 850 to 900 ms, which varies by about 60 ms between runs with the number of allocations (the earlier 927 and 995 ms were the same spread plus the 138 and 149 ms of the old clear); the zeroing adds about 15 ms.

## On the device **[D]** (Digitakt II, OS 1.17, 2026-12-19)

One unit and one system package, the `device` patch set without and with the hook: without it SAMPLING is black (the screenshot over USB is blank, the runtime answers, no crash record); with it the RECORDER page draws. The recorder state itself was not read on the device, and no recording was made.

## Open **[O]**

- Other stock objects with a field the constructor leaves out were not searched for; the hook covers them. Stack variables that stock leaves uninitialised are not covered.
- The arena is `0x80030` bytes with its guards, which the buddy rounds to 1 MiB: 512 KiB are wasted. `ARENA_BYTES` is part of the module ABI (`runtime/core/abi.toml`, `dkrt.h`, the bss limit of a module image), so it is not changed here (issue 1321).
- A note for the vendor, if reported: the Project constructor leaves the recorder state uninitialised and relies on the zeroed heap of the power-on clear.
