# Syntakt 1.42: the peer sample heap grows from 3,000,000 bytes to the free peer DDR

Marks: **[V]** verified against image bytes by a second agent, **[D]** measured or read once here, **[O]** open, **[C]** corrects an earlier claim. Date 2026-12-11.
Image: st 1.42 (`section_6`, `section_7` of `out/sections/st-1.42`, peer db `fw ... --device syntakt --firmware 1.42 --core dsp`). Addresses are peer addresses unless "MAIN".

## Result

- **[D] The peer has its own DDR, so MAIN's 4 MiB ring (finding 138, 0x47c00000..0x48000000) does not bind the peer heap.** Finding 138's ring is in MAIN's SDRAM. The peer runs from private SDRAM 0x40000000..0x48000000 (finding 136; `peer_cpu.rs` `SDRAM_BYTES` 128 MiB). The earlier note in `devices/syntakt.toml` and the reservation at 0x47d10800 were placed by "top of DDR", not by a free-space study (no earlier finding about the peer heap placement exists: `git log -S` of `heap_bytes`/`pcm_base` gives only e8a31dbfb and 6318e4b3b, whose messages carry no layout analysis).
- **[V] The peer's DDR is 128 MiB.** Section 6 (stage 1) programs the DDRMC with DDR_CR04 0x00010101, CR15 0x02000103, CR16 0x02000407 (the same values as the DT2/DN2 bootstraps): 14 row bits, 10 column bits, 8 banks = 134,217,728 bytes (128 MiB). Decoded from `section_6` range 0x160..0x340 with `tools/coldfire/ddr_geometry.py` (load base 0x80000000, writes 0x80000160..0x80000340); the tool's default range does not fit `section_6`, so pass the range. Whether the real chip on a Syntakt board matches the register values is **[O]** (hearsay: Nanya NT5TU128M8HE).
- **[D] Peer DDR map (static):**

| Range | Owner | Evidence |
| --- | --- | --- |
| 0x40000400..~0x40057670 | stock section 7 (code ends 0x40009f1c, data above, vector table 0x4004005c) | finding 136 |
| 0x4004f6e0..0x4404f980 | **[V]** stock bss, cleared at entry (64 MiB) by FUN_40000512; end loaded by `move.l #0x4404f980` at 0x40000520 | finding 136; startup clear loop |
| 0x4404f750..0x4404f95c | stock variables at the bss end (other references 0x4404f750, 754, 758, 954, 958) | `datarefs` of the peer db: 448 refs below 0x80000000 |
| 0x4404f980..0x44200800 | **no reference**; stack room 1,773,184 bytes (1.69 MiB) | same query; computed pointers are not excluded **[O]**, so the canary below |
| 0x44200800 | stack top of the patched image. **[V]** stock: `move.l #0x48000000,A7` (opcode 0x4000107a, operand 0x4000107c); `runtime/platform/peer-audio/src/main/image.c` `dk_peer_image_extend` rewrites that operand to `renderer_base` | disasm of section 7 at 0x40001070 |
| 0x44200800..0x44213800 | renderer 0x44200800 (0x800), receiver 0x44201000 (0x1800), state 0x44202800 (0x1000), voice 0x44203800 (4 x 0x4000); **[V]** all bases 16-aligned | `devices/syntakt.toml` `[adapter.peer_audio]` |
| 0x44213800..0x48000000 | PCM heap, 64,931,840 bytes, ends at ddr_end. **[V]** pcm_base + 64,931,840 = 0x48000000 | same |

- **[D] The toml comment "the stock stack starts below the reservation" is right, and it is the only coupling to the stack:** the stack grows down from `renderer_base`. Everything below it up to the stock bss end is free stack room. So the whole reservation can move down; the stack goes with it.
- **[D] Canary run (emulator, st 1.42, patch set `emulator-peer`, peer CPU running, `dist/bin` ColdFire daemon):** the SDRAM above 0x4404f000 is zero at reset. After boot and 2.46 G instructions of buttons (trigs, transport 36/37/38, page, mode, arrow, confirm keys, encoders) the only nonzero 4 KiB pages in 0x4404f000..0x48000000 are 0x4404f000..0x44050000 (stock bss end) and 0x47d10000..0x47d13000 (our renderers, receiver, state). **Nothing between 0x44050000 and 0x47d10000 was written.** The stack touched only the page below `renderer_base` (depth under 2 KiB). A second scan of 0x40040000.. after boot shows only 0x40040000..0x40050000 touched below the bss end: the 64 MiB stock bss is not written during boot either.
- **[D] Pattern canary (emulator, st 1.42, same load and scenario as above, new `mem.peer.write` RPC):** after boot (1.19 G steps, main UI reached) the range 0x44050000..0x47d10800 (62.9 MB, 0x3cc0800 bytes) was filled with a per-word hash of the address (`((addr * 2654435761) mod 2^32) xor 0x5a5a5a5a`, ORed with 0x01000001: every word non-zero) and read back whole (no difference). The scenario then ran to 3.52 G steps (trigs 1/5/9 and transport 36/37/38, then keys 38, 19, 20, 22..35, 40, 29..31, 39, 28, 32..34, 17, 18, 2..4 with encoders 1 and 9 on the page keys, 20 s of audio in between; about 108 s of wall time). Reading the range back, **the only words that differ are 0x47d10784..0x47d10800 (31 words, the top 124 bytes of the range, directly below `renderer_base`): that is the stack, so its low-water mark in this scenario is 0x47d10784, 124 bytes of depth.** Every other word, 0x44050000..0x47d10784, still holds the pattern, which excludes stock writes of zeros that the zero-versus-nonzero scan could not see. The run counts steps of the engine's `step` (instructions of the main ColdFire; the peer runs alongside it).
- **[O]** The scenario is the same short one: a sample-heavy or long session may reach more stack or the 64 MiB bss; only 0x44050000.. up is shown free.
- **[O]** The scenario played no content machines with sample load; no sample was loaded; the stock sound's real-hardware use of the 64 MiB bss (MAIN's boot sample upload, finding 136 "64 sample slots") is not shown by the emulator.

## Applied

**[C]** The draft's heap size 65,259,520 was a miscalculation (it ends 0x50000 past `ddr_end`; `patchkit gen` refuses it): `0x48000000 - 0x44213800` is 0x3DEC800 = 64,931,840 bytes.

`devices/syntakt.toml` `[adapter.peer_audio]` now holds the layout below (the reservation moved down, the heap runs to `ddr_end`); `layout.{inc,h}` regenerated by `patchkit gen`:

| Key | Was | Now |
| --- | --- | --- |
| `renderer_base` | 0x47d10800 | 0x44200800 |
| `receiver_base` | 0x47d11000 | 0x44201000 |
| `state_base` | 0x47d12800 | 0x44202800 |
| `voice_base` | 0x47d13800 | 0x44203800 |
| `pcm_base` | 0x47d23800 | 0x44213800 |
| `heap_bytes` | 3,000,000 | 64,931,840 (0x3DEC800; multiple of 16; ends at 0x48000000) |

- Heap: 64,931,840 bytes = 32,465,920 mono PCM16 frames = 676.4 s (11.3 min) at 48 kHz, 21.6 times today's 3,000,000 bytes (31.25 s).
- **[C]** The highest DDR address referenced by peer instructions is 0x4404f95c, not 0x4404f958: `lea (0x4404f95c).l,A0` at 0x4000197a followed by `move.l D0,(0,A0,D3*4)`, an array of at most 9 words below the bss end while D3 < 9.
- **[C]** Stack room is 0x44200800 - 0x4404f980 = 1,773,184 bytes = 1.69 MiB, not 1.9 MiB.
- **[O] Risk:** stock code writes by computed pointer inside its 64 MiB block with no bound in code: a 0x800-byte copy (FUN_400010e4, called at 0x40000fba..0x40000fc2 in the function at 0x40000db4) to 0x4004f750 + (u16 field at A2+0xc << 11), inside the block only while the index < 0x8000; and a 64-entry pointer table at 0x4004f754 (0x40000d58) advancing by 4 + 2*length with a data-driven length. Values beyond what stock MAIN sends would write past 0x4404f980 into the heap. The old 3 MB heap was in the same range; the new one covers more of it. "No stock write above the block" stays **[D]** (emulator canary only); the hardware check is the next evidence.
- Margins: 1.69 MiB of stack room between the stock bss end (0x4404f980) and `renderer_base` 0x44200800. The measured stack depth is under 2 KiB; voice code stacks (`stack_bytes` of the machine desc) are small by the SDK limits **[O]: check the maximum**. A smaller alternative (not applied): keep stack room 256 KiB, `renderer_base` 0x44090800, heap 0x3F6F800+ (about 66.0 MB).
- Touches: `devices/syntakt.toml` (the five bases and `heap_bytes`) and the regenerated `runtime/platform/peer-audio/build/gen/layout.{inc,h}` (`patchkit gen`). The patchkit checks (`devgen.rs` ~:240-263: order, `voice_end <= pcm_base`, `pcm_end <= ddr_end`, `heap_bytes % 16`) pass. No peer image, wire or SDK change: all PCM fields are u32 (`dk_sample_store_v1.heap_bytes`, pool `frames`), the pool is first-fit over 64 extents. Rust tests that hold 3,000,000 are fakes (`runtime/core/sdk/src/sample_store/tests.rs`). The comment in `devices/syntakt.toml` and `runtime/platform/peer-audio/README.md` carry the new numbers.
- Costs and risks: (1) a bigger heap does not speed loads: one 224-frame write per mailbox round, so filling the heap takes minutes, as for any large sample; (2) the stage-1 DDR size on real boards is read from the register values only; a 64 MiB board would already break `pcm_base` 0x47d23800, so the existing hardware proof (if any) covers the top of DDR only, not the new low range **[O]: one hardware read-back of a sample at the lowest heap page**; (3) cache attributes: the entry sets `itt0` 0x4007e020 (0x40000000..0x47ffffff), the data side was not checked **[O]**; (4) stock behaviour on boards that use the 64 MiB bss for sample slots stays untouched because the new region starts above the clear end.
- Confidence: high that the region is unused by stock code (static: no instruction references DDR above 0x4404f95c, but computed-pointer writes in the stock block are unbounded in code, see the [O] risk; emulator: no write); medium on hardware (DDR size, data cache, stack headroom).
- Next step: one hardware load of a long sample, and a read-back at the lowest heap page (0x44213800) and the last (0x47fffff0).

## Method and tools

- Static: `fw sql` over `datarefs` of the peer db; `ddr_geometry.decode_cr_writes` on section 6 (range 0x160..0x340, base 0x80000000; the default range does not fit section 6); disasm of section 7 with `tools.coldfire.disasm`.
- Runtime: `mem.peer.write {addr, hex}` (new, beside `mem.peer.peek`, at most 64 KiB per call, `PeerMem::write_private`) and `digi-emud-nodsp` ColdFire daemon, `firmware.load runtime=true patch_set=emulator-peer dsp=true replace=true` (a DSP-off load starts the mailbox responder, not the peer CPU, and `mem.peer.peek` then fails with "no peer CPU running"), `step`, `input.tap`, `input.turn`, then `mem.peer.peek` in 64 KiB calls. Boot plus fill plus scenario plus verify about 2 minutes.
- `tools.coldfire.regions confirm` (finding 138's canary) fills MAIN memory only and has no peer.
