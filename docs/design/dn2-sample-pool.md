# DN2 object of core/adapters/sample-pool

Status: accepted by the owner on 2026-11-01 with the recommendations in section 7. Built in lane/sample-pool (ColdFire and DSP objects, allocator, transport, dsp-link chaining) and host-tested. The transport (sections 2.2, 2.3, 4 and 5) was rebuilt on 2026-11-02 as a job on the stock SampleLoader worker task, after the first emulator run showed 30 pages/s (one page per UI pass); section 8 has the static checks behind it. Sections 1 to 8 describe that first build (C, flashed whole, a 16-byte reply extension); its file names and its wire are history. Section 9 is what holds now.

Target: DN2 OS 1.12. Plug-in point: `runtime/platform/sample-pool/src/dkrt_pool.h` (version 1, unchanged except one additive symbol, section 2.6).
Sources read: AGENTS.md, docs/design/sample-api-1.5.md, findings 92, 95, 104, 106, README and sources of `core/dsp-lp0-proof`, `src/cf/dt2/pool.c`, `src/cf/pool_core.h`, `devices/fw/*.toml`, runtime `store.rs`, `tracks.rs`. Marks: [D] read in repo or on 1.12 bytes, [O] open or my estimate.

## 0. What exists

- `pool_core.h` is **not** device-neutral. It holds the DT2 stock slot model (`SP_SLOTS`, key words, record stride, `sp_geometry`, `sp_pick_slot`, `sp_free_frames`). Only `SP_NW32_BASE`, `SP_DDR_PHYS*`, `SP_NATIVE_RATE` and `sp_nw32()` are neutral. Plan: move those into a new `src/cf/pool_nw32.h`; `pool_core.h` includes it. No other change to the DT2 object.
- Profile `[adapter.sample_pool]` for DN2 already has `ddr_base = 0x80531000`, `ddr_bytes = 0x0ff80000` (256 MiB minus 512 KiB, so the range is `[0x80531000, 0x904b1000)`; the top 512 KiB of the former 256 MiB hold the R rings of the stereo machines, `ring_r_base` in the same section, docs/design/dn2-stereo.md). `patchkit gen` kind `gas-sample-pool` already writes them as `.equ SP_*` for ColdFire assembly. The DSP needs the same two numbers (section 2.7).
- The runtime already dedups by file identity and refcounts (design 2.1). The adapter still keeps its own block table, because it also keeps released blocks as a cache (1.4).
- DN2 runtime gaps this object depends on (not adapter code): `tracks.rs probe()` returns `E_CONTRACT` unless `device() == 1`, so `inspect/stat` need a DN2 branch that reads the store table (size and file hash from the store entry, `hash_kind = DK_FILE_HASH_ELEKTRON32`); and the store has no range read (section 2.2).

## 1. Allocator (`src/cf/pool_alloc.h`, host-testable, no firmware access)

**Range.** `[ddr_base, ddr_base + ddr_bytes)` from the profile, never a constant in code. 4 KiB aligned (`0x80531000` is). The stock gap `[0x8052d790, 0x8052fbe0)` lies below `ddr_base`; add a build-time check that `ddr_base >= 0x80531000` (`0x80530be4` is the end of the last stock write, finding 106 canary map) and that the range ends at or below `0xa0000000`. 256 MiB stays a placeholder until the extended soak; the soak result goes into `docs/findings/`.

**Unit: 4 KiB, not 64 B.** Reasons:
1. The transport page is 4096 bytes (1,024 words) and the DSP receive buffer, copy loop and ACK all work per page. With a 4 KiB unit every page write is aligned and complete, so a page needs only a destination page index. No length field, no partial copy, no unaligned DSP copy. The last page of a plane is zero padded by the CF side.
2. A 64 B unit (cache-line size) would need a byte offset and length per page, and a partial-page path in the interrupt handler.
3. Cost of 4 KiB: on average 2 KiB lost per plane. For 256 MiB this is below 0.01 percent per sample at 100 samples. A 0.1 s mono hit (9.6 KB) rounds to 12 KiB, acceptable.
4. Index width: 65,536 units fit exactly 256 MiB. The page tag carries 20 bits so the range can grow to the 507 MiB soak limit and beyond without a protocol change.

**Structure.** Sorted free-extent list (start page, page count), fixed array of 66 entries (at most 64 blocks plus holes), coalescing on free, first fit. No bitmap (8 KiB, O(65536) scan) and no per-page metadata. Block table of 64 entries: `{first_page, pages, state, refs, token, frames, channels, lru, id (root,size,hash_kind,hash[32])}`.

**Stereo.** One block holds both planes: `plane_pages = ceil(2*frames / 4096)`; L at `first_page`, R at `first_page + plane_pages`; one allocation of `channels * plane_pages` pages. Mono: `base_r = base_l`. `base = sp_nw32(ddr_base + page*4096)`. Example: the first page gives `base_l = 0x1014C400`.

**Dedup and cache.** `dkpool_load` with an id whose `hash_kind` is valid (the DN2 store gives the +Drive content hash, kind ELEKTRON32) first looks up a block with equal `(size, hash_kind, hash)` in state READY (refs++, the block keeps its token so that the first holder's handle stays valid, `DKPOOL_DONE` at once) or CACHED (refs = 1, state READY, new token, `DKPOOL_DONE`). A hit never touches the DSP. Without a valid hash there is no sharing. States: FREE, LOADING, READY (refs > 0), CACHED (refs = 0, content valid, evictable). `dkpool_release` decrements; at 0 the block becomes CACHED (not freed). When an allocation fails, evict CACHED blocks oldest first (coalesce after each) and retry; still no fit gives `DKPOOL_E_POOL`. This makes release/reselect reuse free of transfer cost. It is safe because the runtime closes and drains the track generation before `dkpool_release` (design 2.1), and content never changes for an identity.

**Tokens.** One u32 counter, +1 per `dkpool_load` call that returns a handle, from 1; at `0xffffffff` return `DKPOOL_E_CONTRACT` (never wrap), as the DT2 object does.

**free_frames.** The runtime wants mono planes. Return `largest contiguous run of (free + CACHED) pages * 2048`. Total free space would overpromise: a stereo sample needs one run for both planes, and PCM never moves, so no compaction exists.

**check / lost.** DN2 has no external reset of our range (finding 106: 20 scenarios, no stock write above `0x80531000`). `dkpool_check` returns 0 for a current READY handle (`id` = block index, token match) and `DKPOOL_E_LOST` for a stale one. A dead link (status 3) fails new loads with `DKPOOL_E_READ` but does not invalidate loaded samples: their PCM is still in DDR. `dkrt_pool_lost` is never called. [O] Reads and the 1,136 unresolved stores of finding 106 stay open: the hardware read-back later.

## 2. Transport

### 2.1 Reuse of `core/dsp-lp0-proof`

Path: CF reads from card, our own page sender (`send.c`, section 2.2: the byte order of the stock helper `0x400cf2dc`, which sends each word least significant byte first, so the file's big-endian PCM16 becomes the packed little-endian words the DSP kernels read and mono needs no CF conversion), SPI/LP0 into an armed 4,100-byte receive descriptor on the DSP, callback copies to DDR through the NW32 alias, rearms, ACK rides on the reply extension. Proven in the emulator for 235 pages in finding 95 (run b734a462).

Reused **verbatim** (move or include, no logic change):
- the boot window hook `_lp_boot_hook` .. `_lp_boot_restore` (RR4 noncacheable 4,352-byte window around descriptor, state, RX; anchors `dsp.cache.*`) and its status/error words;
- `lp_wire_size` (0xabc to 0xacc) and the DSP `boot_wire_size` write `hex = "840fcc0a"`;
- `lp_stock_copy` wrapper pattern `lp_copy_reply` (ISR, one writer, seqlock snapshot), the 16-byte extension framing;
- `_lp_open/_lp_set_callback/_lp_submit` setup order, `_lp_arm` descriptor words (`XCNT` 0x401, `0x00100000`), callback frame save/restore, local-interrupt mask across rearm, MODE1 restore.

Changed:
- Page tag: `0xD0000000 | seq8 << 20 | page_index20`. `page_index` is relative to `ddr_base`. The DSP derives the destination as `0x10000000 + (ddr_base - 0x80000000)/4 + page_index*1024` (words), checks `page_index < ddr_pages` against profile constants (a bad index writes nothing and reports error 4), copies always 1,024 words. The proof's sequential-tag and byte-count rule (tag must equal pages so far) goes away; any order is legal. `seq8` increases by 1 per page, mod 256; the DSP accepts an exact repeat of the last tag (idempotent copy, so a retry is safe) and rejects other seq values with error 5.
- ACK extension (8 numeric halves, `src/cf/pool_wire.h` has the format): magic `0x5350` and version 2 in halves 0 and 1; half 2 the status (0 unarmed, 1 armed idle, 2 armed after an error, 3 dead); half 3 the error code (low byte) and a count of rejected pages (high byte); halves 4 and 5 the accepted-page count since boot; half 6 the last accepted tag as `seq8 << 8 | page_index & 0xff`; half 7 a checksum of halves 0-6 (`sum mod 65536 xor 0x5a5a`), so a torn read fails closed. CF decodes with a seqlock snapshot like the proof's `lp_ack`. A page is acknowledged when the status is 1, the count is one more than before the send and half 6 names the page; an error is new when the error count differs from the one before the send (a stale error cannot end the next page). Before the first page of a load the receiver must report status 1 or 2 (armed), the rule that finding 92 requires. The next tag continues after the sequence number in half 6, so a load that gave up after a lost page starts right.
- Callback no longer takes `DK_SAMPLE_BANK_LOCK`, no reader publish, no 960,000-byte bank, no canary check (tests keep canaries host-side).

### 2.2 ColdFire range reader and conversion

The store file is contiguous sectors (`store::read_sectors(first, n, buf, cap)`), so a range read is sector arithmetic. Finding 104's `STAGE_BYTES` (128 KiB, whole file with sha check) cannot hold a long sample. Add to the runtime, additive, C ABI in `dkrt.h`:
- `int32_t dkrt_store_stat(const uint8_t *path, dkrt_store_file *out)`: `{first_sector, size, sha[32]}`. Uses `find()`; leaves the staging buffer dirty, so call only at load start.
- `int32_t dkrt_store_read(const dkrt_store_file *f, uint32_t sector, uint32_t count, uint8_t *dst)`: no staging buffer, no sha, bounds checked against `f->size`.
`dkrt_store_stat` runs in the UI loop task; `dkrt_store_read` also runs in the worker task (section 8.2).
- `int32_t dkrt_store_lease(const uint8_t *path, dkrt_store_file *out)` and `void dkrt_store_unlease(int32_t id)`: `dkrt_store_stat` that also leases the file's sectors. `dkpool_load` takes the lease (instead of calling `dkrt_store_stat`) and `sp_unlease` ends it when the request ends: DONE, a failed header or read, a cancel, a drop of a queued request. While it lives the runtime refuses to replace or delete the file or CLEAR the store (`E_FILE_IN_USE`) and gives no new file its sectors, so the extent in `SpReq.file` is the file the load started with (a commit would free the old extent and the next upload could reuse it under the running load). The table holds `DKRT_STORE_LEASES` (24, abi.toml) leases: the 16 requests plus a reserve of 8, checked at compile time in `xfer.h`; when it is full `dkpool_load` fails with `DKPOOL_E_POOL`. The lease ends with the load, so a loaded sample can be replaced. `dkpool_window_step` (worker task) therefore leases the path for the length of one step and compares extent, size and hash with `sp_files`; a different or missing file ends the window with `DKPOOL_E_CHANGED` and nothing is read at the old extent.

Adapter buffers: static `.bss` in the adapter object, one 64 KiB read buffer (128 sectors, the most `dkrt_store_read` takes) and two 4,096-byte output pages (the converted chunk), 72 KiB in all. Do not borrow `DKRT_STAGE`. One read covers whole chunks: 15 mono or 7 stereo (`spw_span_of`). Chunk j of a read is at byte `64 + j * chunk_bytes` of the buffer, because a chunk is a multiple of 512 bytes.

**Page sender (`src/cf/dn2/send.c`).** It replaces the stock sender `0x400cfb0e` (anchor `cf.link.fn.bulk_send`, no longer used by this module). The stock sender locks a mutex (`0x42441964`), sends the tag and 1,024 words, then sleeps 100 units on a timer. The only code that touches the port is the word helper `0x400cf2dc` (the tag always, the data when the sender's format argument is nonzero; argument 0 selects `0x400cf368`, which sends b1 b0 b3 b2 and is not what the DSP expects). Our loop does the same per word: write 0x0080 to `0x8c00000a`, poll bit 0 of the half at `0x8c000002`, then write 8 halves to `0x8c000002`: for the bytes b3, b2, b1, b0 of the word as it lies in memory, `byte << 8 | 0x80` and then `byte << 8`. The mutex protects nothing else on DN2 (no other code writes the port), the 100-unit wait is replaced by the acknowledgement, and the ready poll is bounded: 8,192 reads of one word, then the page stops and `sp_raw_send` returns -1 (the load counts it in `sp_stuck_sends`; the page is lost and the acknowledgement timeout sends it again). The port addresses are constants in `send.c`; the host test replaces the three access functions with a model of the port. Cost per page: 1,025 words with 9 port accesses each; 0.29 to 0.89 ms depending on the wait states of the external bus (3 to 20 CPU cycles per access, 264 MHz) [O, unmeasured]; one frame is 0.667 ms.

Per **mono** page k: file bytes `[64 + 4096k, 64 + 4096(k+1))`; the page is the chunk's bytes copied (the tail of the last page is zero). Per **stereo** chunk c (2,048 frames, source `[64 + 8192c, +8192)`, sectors from `16c`): deinterleave halfwords into an L page and an R page (file order L R L R, planar output), then send L page `L_first + c`, R page `R_first + c`. Halfword order stays big-endian; the sender's byte order treats both planes like mono. Last page of each plane: zero from the PCM end to the page end (the trailer and bytes beyond are not PCM). CF cost for deinterleave is about 4,096 halfword moves per chunk [O: CF clock].

The header (64 bytes, sector 0) is parsed by the adapter again with `dkrt_sdk::sample::native_header` semantics (channels 1 or 2, 48 kHz, PCM16, `size == 64 + P + 16`); mismatch gives `DKPOOL_E_FORMAT`. Full-file hash verification is **off** in v1: the store verified the file at upload, the runtime checks the table's file hash against its snapshot, and the CF file hash over 5.76 MB would add about 0.04 s [O] to a 30 s load (7 instructions a byte). Option flag later.

### 2.3 The job, the UI tick and the acknowledgement

One transfer at a time (one link). `dkpool_load` (UI task) allocates the block, parses the header, returns `DKPOOL_QUEUED` (or `DONE` on a cache hit) and keeps the request in a queue of 16. `dkpool_tick` (UI task, once per UI pass) does two things only: when a job has ended it delivers the result (`finish`: allocator calls, `dkrt_pool_done`; never from the job or the interrupt), and when no job is active it starts the oldest queued request: it fills the job record and queues a job on the SampleLoader worker (`cf.samples.fn.worker.queue`, the same std::function layout as the DT2 adapter). `job.state` is the hand-over: the UI task sets RUN last, the job sets DONE last, the UI task sets IDLE after `finish`. A cancelled request that has not started is finished by the tick without a job.

The job runs in the worker task (`run_job`): it reads 64 KiB, converts a chunk into one page (mono) or two (stereo), and for each page: waits until the receiver is armed (before the first page), sends the page, then looks at the acknowledgement snapshot every 100 us (`cf.rtos.fn.sleep_us(100)`, section 8.2) until the page is acknowledged. The acknowledgement path is unchanged: the hook `sp_copy_reply` decodes the reply extension in the interrupt into a seqlock snapshot, and `spw_poll` (pool_wire.h) judges it. Bounds: armed wait 300 blocks (200 ms); acknowledgement 75 blocks (50 ms) per attempt with 3 resends of the same page; and a count of 6,000 sleeps per wait, which ends the wait when the block clock does not run (`dkrt_blocks` is 0 without core/health). A reply with status 2 (DSP error) ends only the current load (`E_FORMAT` for error 4 or 5, `E_READ` otherwise); the link stays armed. Status 3 (rearm failed) marks the link dead: the load ends with `E_READ`, and all later loads fail with `DKPOOL_E_READ`; the runtime diagnostics record it; recovery needs a boot.

Cancel and supersede: `dkpool_cancel` sets `cancelled` (a volatile word) in the request; the job reads it before a card read and before each page. A page in flight is always settled first (acknowledged or failed), so the receiver's counters are known when the next load starts; then the job ends with `E_LOST`. A superseding `dkpool_load` only queues. A cancelled job's block is freed by `finish`, which also reports `E_LOST` once.

The job touches only its own buffers and record, the acknowledgement snapshot, the card read and the port. The allocator, `dkrt_pool_done` and `dkrt_store_stat` stay in the UI task.

Fallback, not built: the page send in the block interrupt (`sp_copy_reply` sends the next page after decoding an acknowledgement; ring of 32 pages; the job's role reduced to card reads). It reaches the frame rate (about 1,500 pages/s with a gap of two frames) but puts 0.29 to 0.89 ms of port writes into every other frame interrupt, which has no precedent in the stock firmware (stock sends pages from tasks) and may delay the ESDHC and USB interrupt handlers. Build it only if the worker job proves too slow on hardware.

### 2.4 Abort and supersede

Built: `dkpool_cancel` and `dkrt_store_stat` / `dkrt_store_read` exist with the final signatures in sample-api-1.5.md section 6 (the runtime calls cancel when no track waits for a load; the DN2 probe works). The text below is the design they follow.

`dkpool_load` has no cancel today and the design says the old transfer finishes and its result is dropped. For 30 s samples that is up to 1 to 3 s of wasted link time. Recommend an additive optional symbol `void dkpool_cancel(uint32_t req)`: marks the load cancelled; the in-flight page finishes (it cannot be recalled), no further page is read or sent, the block is freed, and the adapter calls `dkrt_pool_done(req, DKPOOL_E_LOST)` once (the runtime drops a stale req). Old content in a freed block is harmless: nothing reads an unpublished block.

### 2.5 Coexistence

- Normal audio: pages are sent from the worker task, copied by the LP0 callback in interrupt context (about 1,030 cycles for 1,024 words plus cache fill, at most 1,500 pages/s). The DSP only writes blocks that no voice reads (LOADING or evicted-CACHED, both unreferenced).
- `core/dsp-link`: both claim `dsp.link.site.block_tail` on the DSP today (that is why the proof conflicts). Fix: dsp-link's DN2 tail calls an optional extern `_dl_tail_chain` (added to its `optional` list like `_dl_win1_base`; 0 when no pool). The pool does its per-block work (first-block open, reply extension write) there. No second claim. The CF side needs no change: proof ops use `cf.link.hook.reply_copy` and `cf.link.hook.boot_wire_size`; dsp-link uses `cf.link.hook.block_isr.frame_call` and the literal `reply_copy_lit` (different sites, claims must be checked by `patchkit` once).
- `core/runtime`: owns `cf.view.hook.ui_loop` and calls `dkpool_tick`; the proof's `tramp.s` and its own UI hook are dropped.

### 2.6 Drop from the proof

`lp_sampler` machine and `DK_PARAM/PAGE`; `readers.s` (A/B diagnostic readers, snapshots, `_lp_close_*` records); the fixed 960,000-byte bank at `0x80800000` and the 1 MiB-style canary guard loops; the CLOSE tag (`0x01014243`) and its mailbox/ACK kind; `lp_mail`/`lp_close_mail` host mailboxes (the external test driver); the 65,536-poll CLOSE budget; "errors need a fresh boot" for data errors; module `requires` (`core/rows`, `core/rows`, `core/dsp-voice`) and `conflicts` (`core/dsp-link`, `core/runtime`, `core/dsp-ddr-proof`); `_sp_status`, `_sp_error`, `_sp_errcount`, `_sp_pages` and `_sp_last` are the small test oracles (the proof's `_lp_bytes` is gone: pages are counted, not bytes). The hard assumption "private pre-init cold-idle fixture" is no longer manual: finding 95 records that the harness now initializes changed DSP code from raw `cold.state`.

### 2.7 DSP range constants

New gen output for SHARC: `SP_DDR_BASE_NW32` and `SP_DDR_PAGES` (from the same profile fields). Extend `devgen.rs` kind `sharc` (or add `sharc-sample-pool`); one source of truth.

## 3. Coherence

Checked on DN2 1.12 bytes with `fw.py disasm 0x1c07e4 -i dn2-1.12 --cpu sharc`: the helper entry is **0x1c07e4** (0x1c07e3 is the preceding reserved parcel). R4 start and R8 end are read at entry (`I12 = R4`, `I14 = R8`); R12 goes to R14 as mode. It is a framed function (saves R10, R11, R13, R14, R15, I5, I14, I15, I12 on I6/I7 frames, `RETURN` at `0x1c08fe`), reads CFG (`0x3e000`) and exits early when bit 8 is clear, assumes the startup modifier constants M5=0, M6=1, M7=-1, M9, M13, runs a hardware `DO ... UNTIL LCE` loop per 64 B line, clears and restores MODE1 IRPTEN (bit 12) around each line, calls `0x1c0214`, `0x1c0241` and `0x1c0903`/`0x1c002a` for address conversion, and rewrites range 0 and CFG2 without restoring RR0. Mode zero is writeback only, nonzero writeback plus invalidate (finding 95, matches the code shape). Callable from the receive callback: yes in principle, because the callback's own rearm (`_lp_submit`) reaches the same helper through the stock nested submit (finding 95, `0xb8e259`; I did not re-trace that hop). But the address-conversion forms (`0x1c0807`, `0x1c081b`) are the unresolved Type 7a encoding of finding 95: the emulator cannot show whether DDR ranges are converted correctly, and a post-DMA writeback can overwrite newer data. Not provable here.

**Recommendation: neither in v1.** Reasons:
- DDR in our range has one user, the SHARC core, which writes pages through the NW32 alias and reads PCM through the same alias and the same cache. A single cache is coherent with itself, so no writeback is needed for audio. Dirty lines are written back later by normal eviction; nothing else writes this range.
- RR4 as a noncacheable DDR window is the wrong tool: RR4 is already the RX window (one range pair per selector, `0x604`), and making PCM noncacheable puts every sample read on the DDR path.
- Fallback if the hardware read-back shows stale data: one writeback plus invalidate per **load** (whole block, mode 1) from the block tail, outside the interrupt handler and with range-0 ownership, never per page. Needs a new anchor use only (`dsp.cache.fn`-style entry for `0x1c07e4`, rule `sharc_func`), and an encoding proof first.
Keep RR4 for the L2 RX window as proven.

## 4. Load-time ceiling

Pages (4 KiB each, both planes): stereo 5 s = 960,000 B = 236 pages (118 per plane); stereo 30 s = 5,760,000 B = 1,408 pages (704 per plane).

The first transport sent one page per UI pass (about 30 per second, measured: 376 pages in 18,636 blocks). The job does not wait for the UI pass. Its rate is set by the send time and the wait for the next reply: a page is sent, the DSP copies it in the LP0 callback and writes the acknowledgement into the reply of a later block (latency L frames, 1 to 3 [O]), and the job looks every 100 us. The host model (`runtime/platform/sample-pool/tests/pool-transport.test.ts`, test "page rate") gives, in pages per second for a 3 s stereo load:

| send time per page | L = 1 | L = 2 | L = 3 |
| --- | --- | --- | --- |
| 0.30 ms | 1,166 | 656 | 456 |
| 0.89 ms | 656 | 457 | 350 |

The rate is the same with a UI pass every 3 ms or every 267 ms. The card read (one multi-sector read per 7 or 15 chunks, about 2.5 ms for 64 KiB at 26 MB/s [O]) is 14 or 15 pages' worth of data per read, so it adds about 0.2 ms per page to the slow case. Stereo 5 s takes 0.2 to 0.7 s and stereo 30 s 1.2 to 4 s by this model. The floor of the emulator test stays 200 pages/s. For comparison, `core/dsp-link` is 72 KB/s on DN2 (finding 104): 80 s for 30 s stereo. [O] Unknown until hardware: the port wait states (the send time), L, the card read time, the LP0 link clock. Pipelining two pages needs a second RX descriptor (a chained descriptor changes the STOP ownership result of finding 95): not in v1.

## 5. Threading

Three contexts, one writer per field. UI-loop task: `dkpool_load/release/check/free_frames/cancel`, `dkpool_tick`, the allocator, the block table, `dkrt_pool_done`, `dkrt_store_stat`. SampleLoader worker task: `run_job` (card reads with `dkrt_store_read`, conversion, the raw send, the sleeps, `spw_x`). Interrupt: `sp_copy_reply` writes the acknowledgement snapshot only. Shared words are `job.state` and `job.result` (job.state is the hand-over), `cancelled` (UI writes, job reads) and the snapshot (interrupt writes, job reads with the seqlock). Every shared word is a volatile u32. The worker is the stock task of the stock Digitakt II loader; the job runs there because that task already exists, has a queue, and the stock firmware sends its pages from it. DSP side: the LP0 callback is an SEC interrupt handler; init and rearm-recovery run from the block tail (AudioTask) as the proof does.

## 6. Files, anchors, tests

Add:
- `modules/core/adapters/sample-pool/src/cf/pool_nw32.h`, `src/cf/pool_alloc.h`
- `src/cf/pool_wire.h` (page tag, ACK format, page state machine, header, chunk and read geometry, deinterleave), `src/cf/dn2/xfer.h`, `src/cf/dn2/pool.c` (plug-in symbols), `src/cf/dn2/xfer.c` (the tick, the worker job, the two link hooks `sp_wire_size` and `sp_copy_reply`, written in C: no hook.s), `src/cf/dn2/send.c` (the raw page sender), `src/cf/dn2/device.s` (range from the profile equ file)
- `src/dsp/dn2/boot-window.s` (verbatim split), `src/dsp/dn2/sample-pool.s` (receiver, callback, reply, `_dl_tail_chain`)
- `module.toml`: `ports += "dn2-1.12"`, `[targets] "dn2-1.12"`, two `[[object]]` (cf `devices=["dn2"]`, dsp `place="dsp.l2"`), externs `cf.link.fn.reply_copy`, `cf.rtos.fn.sleep_us`, `cf.samples.fn.worker.get`, `cf.samples.fn.worker.queue` (CF) and as the proof ( `dsp.cache.fn.cache_range`, `dsp.link.fn.lp0_*`, `dsp.link.value.lp0_record`, `hook.dsp.cache.site.cache_enable.return` (DSP)), `[[op]]` hooks `cf.link.hook.reply_copy`, `cf.link.hook.boot_wire_size`, `dsp.cache.hook.cache_enable`, write `dsp.link.site.boot_wire_size`, claims as the proof except `dsp.link.site.block_tail` and `cf.view.site.ui_loop`.
Change:
- `modules/core/adapters/dsp-link/module.toml` and `src/dsp/dn2.s`: optional `_dl_tail_chain` call in the tail.
- `modules/core/runtime`: `dkrt.h`, `store.rs` (stat and range read), `tracks.rs` (DN2 `probe`; optional `dkpool_cancel`), `dkrt_pool.h` (additive `dkpool_cancel`).
- `devices/digitone-ii.toml` (comment: object now exists), `packages/patchkit/src/devgen.rs` (SHARC equ).
- Anchors (`devices/fw/link.toml`, `devices/fw/dsp/link.toml`, `devices/fw/dsp/cache.toml`): add `"core/sample-pool"` to `users` of the existing entries: `cf.link.fn.reply_copy`, `cf.link.site.reply_copy`, `cf.link.hook.reply_copy`, `cf.link.site.boot_wire_size`, `cf.link.hook.boot_wire_size`, `dsp.cache.fn.cache_range`, `dsp.cache.site.cache_enable`, `dsp.cache.hook.cache_enable`, `dsp.link.fn.lp0_open`, `lp0_set_callback`, `lp0_submit`, `dsp.link.value.lp0_record`, `dsp.link.site.boot_wire_size`. Rule kinds stay `cf_func`, `sharc_func` (reloc_hash), `sharc_literal`. `cf.samples.fn.worker.get` and `cf.samples.fn.worker.queue` (declared for DT2) now list DN2 as well, and `cf.rtos.fn.sleep_us` is new (DN2, `devices/fw/rtos.toml`); all three are `cf_func` rules that resolve on 1.12. `cf.link.fn.bulk_send` is used by `core/dsp-lp0-proof` only. A `sharc_func` anchor for `0x1c07e4` only if the fallback in section 3 is needed. DN2 1.11 port: not in scope; the hashes are 1.12 only.
- Retire `core/dsp-lp0-proof` only after the DN2 test passes; its boot fixture test stays until then.

Tests:
- Host (`runtime/platform/sample-pool/tests/pool-transport.test.ts` compiles `pool_alloc.h`, `pool_wire.h` and the real `pool.c`, `xfer.c` and `send.c` against `tests/fixtures/sample-pool-dn2/harness.c`, which runs the block interrupt, the UI task and the worker job on one simulated clock; `sample-pool-dsp-receiver.rig.test.ts` runs the assembled receiver against stand-ins of the stock driver): first fit and coalescing; stereo R follows L and plane arithmetic; range and 66-extent bounds; CACHED eviction order; dedup refcount and token uniqueness (no wrap); `free_frames` as largest run; `sp_nw32(0x80531000) == 0x1014C400`; page tag encode/decode and seq rule; stereo deinterleave and last-page zero padding against a Python reference; ACK decode torn-read cases (reuse the stand-in harness of `test_dsp_lp0_proof.py`).
- One DN2 emulator test (a new Vitest file `sample-pool-dn2.test.ts` in `tests/regression/runtime`, bounded by `--seconds`, existing ready-pair cache): upload one stereo file (about 3 s) and one mono file to the store, select on two tracks, assert:
  1. status goes QUEUED, then READY, with the right token; `dk_sample_pool_entry` words (frames, channels, `base_l`, `base_r`) match;
  2. DDR planes read back byte-equal to the file's L and R planes (via the daemon DDR peek), and pad bytes after the last frame are zero;
  3. dedup: the same file on a second track gives equal bases and no new pages (page counter unchanged);
  4. release then reselect: the second select returns READY without transfer (counter unchanged), content unchanged;
  5. supersede mid-load: start a long file on track 2, select another file on track 2 after about 20 pages; a tone playing on track 1 stays finite and non-silent through the whole window (the proof's held-audio check); the old block is freed (free_frames returns);
  6. pages per second = accepted-page counter delta over the DSP frame counter delta; report, and fail only below a floor of 200 pages/s. Also report: the blocks per page, `sp_stuck_sends` (must be 0) and that the worker job ran at all (the first load creates the worker task).
  Failure cases in the same file only if cheap: a bad path gives `NOT_FOUND`; a pool of too small size is covered on the host.

## 7. Open questions for Em

1. ACK channel and the wire-size change (0xabc to 0xacc, all DN2 SPI2 descriptors, boot only). Recommend: keep it for the emulator-first v1 (proven), and before any hardware step decide whether to move the ACK into spare words of the dsp-link diagnostic record (no wire change). Finding 88 says exclusive ownership and hardware safety are unproved.
2. Add `dkpool_cancel` (additive)? Recommend yes; without it a superseded 30 s load holds the link 1 to 3 s.
3. Keep released blocks as a cache? Recommend yes (cheap, makes project switching and reselect free); evict LRU on pressure.
4. Verify the file hash of the streamed file? Recommend no in v1 (store already verifies at upload; costs about 0.04 s per 30 s sample); revisit after hardware.
5. Coherence: no maintenance in v1, per-load helper call as fallback, only after a hardware read-back shows staleness and the 7a encoding question is closed. Recommend this order.
6. DN2 range size: 256 MiB now; note a 30 s stereo sample is 5.8 MB, 256 MiB holds about 23 min stereo. Recommend keep and raise only with the soak.
7. Who owns the DN2 `probe` and the store range read (runtime change, small but outside the adapter)? Recommend do it in the same lane, as the adapter has no use without it.

## 8. Static checks behind the worker job (2026-11-02, DN2 1.12, one reader)

### 8.1 Does the stock FM Drum use PCM that overlaps our range?

Question: the FM Drum engine has a transient, and the DN2 SampleLoader worker might exist to load PCM for it. Result: **no evidence of that, and none of an overlap with `[0x80531000, +256 MiB)`** [D, bounded].
- DN2 has no sample-loading code to match the worker: the strings `SampleLoaderBgWorker` exist only as RTTI names (no direct users), there is no "SAMPLE POOL" string, and the DT2 loader's functions have no DN2 pair (finding 90 names the worker, not a producer). The worker singleton accessor `0x4019eb1a` has one caller, `0x4005e28a` (a status or Loading-toast path); the entry `0x400f28e6` is referenced only by the constructor `0x400f2870` (data reference at `0x400f2884`). The accessor builds the singleton on its first call (`tst.l 0x44648a20; bne` then construct), so on DN2 stock the worker task may never exist unless that path runs [O: whether it runs at boot was not traced]. Our first load creates it.
- The FM Drum voice on the SHARC (`0x1c778b`, finding 53; callees `0x1c8832`, `0xb81368`, `0x1c06ba`, continuation `0x1c79cb`) holds no literal address in DDR: its tables are at `0x2673a8`, `0x267428` and `0x266ce0` (internal memory, below `0x300000`), and its jump table is internal. The "Drum Transient" and "Transient Level" strings are CF parameter names with no users in code. So the transient is computed or read from internal tables, not loaded from the card.
- Limits: a literal scan of five functions, not a closure over the pointer tables, so a DDR access through a computed pointer is not excluded. Finding 106's canary soak never selected FM DRUM, so the soak does not prove the engine leaves our range alone. One FM DRUM selection in the next soak closes that for little cost.
- Nothing to reuse: there is no stock FM Drum transport or pacing on DN2. The only stock model for a task-sent page stream is the Digitakt II loader (finding 109 and the comparison below), which the job follows.

### 8.2 The job in the worker task

- Worker: constructor `0x400f2870` passes, among other words, `0x4000`, `3`, the entry and two statics to the task base constructor `0x400f22b4` (read as a stack size of 16 KiB and a priority of 3 [O: the argument roles were not traced]). Singleton `0x44648a20`; enqueuer `0x400f25f8(worker, name, job, done)` (the same signature the DT2 adapter uses, same rule hash on both devices); loop `0x400f2498`. The job runs as a std::function invoker: the layout is the DT2 adapter's (storage, manager, invoker).
- `dkrt_store_read` in the worker: it computes a sector span from its arguments (`file_span`), then calls the firmware's `block_read` (`dkfw::storage::block_read`). It uses no staging buffer and no shared state beyond `init_once` (idempotent after boot) and `card::state()` (a read). The firmware block read takes the ESDHC mutex and waits on a semaphore (finding 36), as every task that reads the card does (project saves run on the stock BgWorker the same way). The runtime holds no lock around it. The comment "run in the task that owns the card reads" in `store.rs` is a convention: a concurrent read by the UI task (a module load or upload) is serialised by the ESDHC mutex. `dkrt_store_stat` stays in the UI task (it uses the staging buffer).
- Sleep: stock `0x4013492c(us)` (anchor `cf.rtos.fn.sleep_us`; DT2 `0x40136544`) is a general short sleep with eight stock callers. It locks its own mutex (`0x4463fc54`), loads timer DTIM1 (`0xfc074000`: mode `0x841b`, prescaler 0x84, about 1 MHz; `0xfc074004`: the count) and blocks the task on a semaphore (`0x4463fc4c`) until the timer interrupt. The first call installs the interrupt handler and the timer setup (`0x4463fc60` is the set-up flag, taken with SR at 0x2700). So `sleep(100)` is 100 us, task context only; the stock LP0 sender calls it after each page; stock DT2 pages out of its worker with the same call.
- Other tasks sharing the mutex wait up to the sleep (100 us); nothing in an interrupt calls it.
- Stock DT2 for comparison (comparison note B, 2026-11-02): its loader reads 32 KiB, sends 8 pages from the worker, sleeps 100 us after each page, has no acknowledgement and no interrupt send. Our job adds the acknowledgement (our DSP copies in the LP0 callback once per block) and reads 64 KiB.

## Estimate

Agent time: allocator plus host tests 3 to 4 h; DSP receiver change from the proof 4 to 6 h; CF transfer state machine, deinterleave, runtime store range read, DN2 probe 6 to 8 h; dsp-link chaining 2 h; emulator test and debugging 6 to 10 h. Total about 1.5 to 2.5 days. Outcome risk: emulator acceptance low to medium (the transport is proven; new work is pacing, claims and the DN2 runtime path); hardware outcome unknown and not claimed (wire change, coherence, stock sender with no timeout, throughput all [O]). Payoff is high: it is the only DN2 route to samples longer than 8,192 frames.

## 9. Samples on a real Digitone II (OS 1.12)

**STOP: DO NOT FLASH.** A fault of the memory port was found on 2027-01-02 (9.3, "A frame with no receiver") and its fix changes the
flashed part. The stop is lifted when the rig tests of the orders, the Digitone II device runs and CI are green on the new core, and the
new flashed assembly has had an independent reading.

Status 2027-01-02: built and proven on the emulator; not flashed, no unit contacted. The flash needs the owner's separate yes. Marks: [D] measured or read on the emulator or the rig, [O] open.

Before this work SHOT played samples on a Digitone II only in the emulator: `core/sample-pool` was in no flashed patch set and the samples service requires it. A real Digitone II ran an image of ours on 2026-11-01 (`44c2d5d6d0341420`, findings 102 and 103), so this is not its first flash. Which image the owner's unit holds is read by `wb info`.

### 9.1 The layers, and what is flashed

| Layer | Where | Knows |
| --- | --- | --- |
| Modules (SHOT; later wavetables, reverb rooms) | modules | their own use |
| Sample pool | samples service (`src/pool`) | samples: file, name, length, planes, peaks. For its caller a repository: "give me this sample", never where it lies |
| Sound memory | `services/sound-memory` (a crate, no service), held by the samples service file | bytes only: `reserve(bytes)` gives a region; `fill(region, source)`; `state(region)` is waiting, filling, ready, failed or gone; `release(region)` |
| Flashed part | `core/dsp-memory-port`, with the page receiver on the card | the road into the DSP's memory: boot window, port block, two slots |

The pool has one port for what holds the sample data (`pool/storage.rs`) with three storages, one chosen at start: the stock pool of the Digitakt II,
sound memory on the Digitone II and the host's SampleStore on the Syntakt. Identity is the pool's: its catalogue maps a file to a region, counts who
uses it and keeps released regions as a cache. The sound memory gives a region to whoever asks. A stereo sample is one region: the left plane padded
to whole pages, then the right one. The sound memory owns the queue of fills, the worker task, the link, resends and the abort of a fill: a released
region stays `filling` until the page in flight is settled, and is `gone` then.

| Flashed (`core/dsp-memory-port`) | Why |
| --- | --- |
| DSP boot window: the noncacheable window of the receive buffer, and the port block | it runs before the stock cache enable; the port outlives the service |
| `_memory_page_entry`, the callback the stock LP0 driver holds, and its slot `memory_page`; the tail slot `block_tail` of core/dsp-link | no pointer into code of the card outlives it (9.3) |
| `_memory_arm`, the one place that submits a receive; the card's receiver calls it | the port goes on also with no receiver: no order of the card's writes can stop it (9.3) |
| `memory_port_info`: what the road can do and where the memory lies (`core/dsp-memory-port`) | the card must know it before it loads code for the road |
| `store_reader_info`: the store's leased reads (`core/store-reader`, a module of its own) | a service file cannot link the store calls |

Everything else is in the samples service (`services/samples`, DN2 object with the feature `sound-memory`). The DT2 keeps its flashed adapter
`core/sample-pool` and the stock pool.

Sizes [D]: against main, `mise run size:budget` gives +2,540 B of DN2 image and +4,724 B of bss (limits 236,544 and 585,728): the boot window, the port block, the page entry, the arm routine and the two info tables, and 4.7 KB of DSP buffers that are reserved and not carried in the image (the page receiver zeroes the driver state before it opens the port). The DN2 samples service is 77,984 B (limit 79,872; 58 KB before the pool).

The core [D, 2027-01-03, with main's #1703 and #1698 joined]: DN2 `547500ffa05c00c6`, DT2 `e1b924065f1b1d34`, runtime 0.22.0. The DN2 image is 235,959 B and its bss 584,604 B; main's are 233,419 B and 579,880 B. The join did not change the flashed part: the objects of the memory port, `core/dsp-link` and the store reader are byte for byte those of the assembly that was read.

#### The port grows at its end only

The flashed part stays on a unit for a long time. The card changes with every release. So the road states what it is, in two places with the
same numbers (`sdk/dsp/contract/dk_memory_port.inc`):

| Where | Words, in order |
| --- | --- |
| `memory_port_info`, the ColdFire table (the card's service reads it before it loads anything) | magic `DKMP`, bytes of the table (32), version (1), bytes of the port block (92), bytes one receive buffer holds (4,160), receive buffers (1), base, bytes of the range |
| The port block, DSP memory | bytes of the block, version, buffer bytes, buffers; descriptor, link state, buffer, boot status, status, error, error count, received, last tag, handle, opened, armed; base, pages; four spare words; frames dropped with no receiver |

Rules: a new word goes at the end and the stated size grows; the version changes only when a word changes its meaning; a card reads the words
that it knows. `PortInfo::read` (`services/sound-memory/src/port_info.rs`, host tests for an older, an equal and a newer port) refuses only:

| Port | The service refuses to start with | Text |
| --- | --- | --- |
| A table, block or buffer smaller than the card needs, no buffer, or an older version | `E_DSP_IMPORT` | the DSP part needs a newer core: flash digikit |
| A newer version (a word changed its meaning), or another magic | `E_SVC_ABI` | update the system package |
| Larger sizes, more buffers, same version | nothing: it runs | |

SHOT is then refused as `E_MISSING`, as for a core without the port.

In the flashed part for a later card, because it is words and no structure: the buffer's size and count, and four spare words that are zero at
boot and outlive a service file (16 bytes of DSP memory). Not in it, with what each would cost (all need a flash):

| A later user wants | Cost |
| --- | --- |
| A page larger than 4 KiB (a frame over 4,160 bytes) | a larger noncacheable window: about 4 KiB of DSP memory for each 4 KiB more of page; the boot window code takes its size |
| A second receive buffer (a ring: one page copies while the next arrives) | 4.2 KiB of DSP memory each, inside the same window; the card's receiver can then lay out the descriptors, no new flashed code. After a dropped frame the flashed entry submits the one flashed buffer, so such a receiver must take a completion of that buffer too |
| A second kind of frame (another user of the road) | nothing flashed: one receiver dispatches on the tag prefix (0xD page, 0xC request; the others are free) |
| A second callback slot, or a second link port | a slot and a second entry like `_memory_page_entry` (about 100 bytes); another port needs its own window and driver set-up |
| A larger or second range | the range is generated from the device file: a new value, not new code |

### 9.2 The wire

The acknowledgement is four words in the reply record, in the `memory_ack` words of `[dsp.reply]` (sdk/decl): the least significant bytes of some samples of the slot rows, which also go to USB (finding 257). The DSP writes them only while the sender asks: a frame with tag `0xC…` asks and carries no page, and every frame of the sender keeps the request up for 750 blocks (0.5 s). With no request the record is stock's but for `+0x1a` and `+0x1b`. The wire keeps the stock length. While a sample loads, core/dsp-link's own acknowledgement (its `ack` words) stands in the same way while the load's track table is written. Proof [D]: `digikit/shot` `shot-reply-record` (loaded, playing and loading) and `core/dsp-link-reply-record-tests` (the service loaded and idle), both against stock.

### 9.3 Release: unload and reload

The stock LP0 driver holds only `_memory_page_entry` (flashed). It jumps to the receiver through the slot `memory_page`; the block tail reaches it through `block_tail`. The platform owns both slots: `core/dsp-link` writes them after the code is acknowledged and writes zeros before the code is freed, on unload, on a refused start and on a load that failed half way. It writes them one after the other, some blocks apart, in the order of the service's `[[fill]]` lines: `memory_page` (the interrupt's receiver) first, then `block_tail` (which opens the port).

**A frame with no receiver** (a receive completes while `memory_page` is zero): the flashed entry drops it, counts it in the port block
(`DK_MEMORY_DROPPED`, the last word) and submits the receive again with `_memory_arm`. It does so only for a complete receive on a port
that is not dead, so one more interrupt needs one more whole frame from the ColdFire, and it cannot loop. A driver that refuses the submit
leaves the port dead with error 9. The driver also calls the callback for a port or DMA error, with the error bits as the event; with no
receiver nothing is submitted then, and the next receiver that starts submits one. (A receiver that is there treats such an event as the
end of the port, as before.)

What this rests on, about the stock driver:

- [D, static, DN2 1.12] Its completion path calls the callback with event 4 (`0x1cae10`, indirect jump at `0x1cae16`); its error
  interrupt calls it with the error bits (`0x1cac96`).
- [D, finding 92] A callback may submit again from inside itself: the DT2 1.17 application's LP0 callback (`0x1c7e43`) rebuilds the
  descriptor and submits. No such caller was found on the DN2.
- [O] The time of `lp0_submit` is not measured; it runs with interrupts off, once for each frame. The sender sends a request again every 50 ms and a page three times; with no answer the load ends with a
reason (200 ms before the first page, and for each page) and no load waits for ever [D, host tests of the sound memory].

The fault that this replaced [D, emulator, 2027-01-02]: the entry dropped the frame and submitted nothing, and the receiver submitted only
when it started. `block_tail` was written first. A load that the ColdFire started at boot (SHOT's slot list in a settings record) had its
request waiting; the tail opened the port, the request completed at once, `memory_page` was still zero, and the port stayed unarmed until a
restart. The firmware was up and idle (ColdFire in `health_idle_hook`): the emulator's cold boot did not end only because it waits for the
link port to be quiet. A real unit has the same order of writes, so it could have lost sample loading after a boot, a restart or a live load
of SHOT (not the boot itself: every wait of the sender is bounded, and the DSP returns from the interrupt). It needs the request to land
between the two writes, which the emulator does always (it holds a frame until a receive is submitted) and a unit perhaps only sometimes
[O]. The device tests did not see it before because no Digitone II run with the DSP's code and this port had a load at boot;
`digikit/shot` `loop-load` and `wave-playhead` came from main with one. The rig tests of `core/dsp-memory-port` now go through every order of
the two writes, blocks and requests, in load, unload and load again; they fail on the old assembly.

**A load before the receiver is there** [D, emulator, 2027-01-02]: the same boot showed a second fault behind the first. The runtime installs
a service file's DSP code over the first passes of the UI loop, after the file's ColdFire part already runs. The boot-time load sent its
requests in that time, got no answer for 200 ms and stayed failed: with the port armed again, the same two tests booted and played
silence. The port log of one run showed the four requests of the whole 200 ms delivered together when the port first opened, and no page.
Now the sound memory starts no fill while the runtime's DSP loader installs code (`DspState.phase`, which a service can already read):
the region stays waiting, and the 200 ms count from a moment when a receiver can answer. The loader ends every load, so nothing waits for
ever [D, host tests of the sound memory]. This is card code.

Other moments, with the port as it is now:

| Moment | What happens |
| --- | --- |
| Unload during a load | the load is cancelled, and the service stays until the page in flight is settled; a frame after the zero is dropped, counted and submitted again |
| Reload of the samples service | a live reload is refused (below): unload and load; the new receiver finds a receive submitted and submits no second one |
| Pattern or project change | no slot and no port word changes: only regions are released and loads cancelled |
| SHOT loaded from the menu while the sequencer runs | the same writes as at boot, in the same order |

No interrupt is still inside the old code when the memory is given back: `_memory_page_entry` masks interrupts from the read of the slot until the flashed return, so the block handler, which writes the zero and acknowledges it, cannot run while the receiver runs, and after the zero nothing enters it.

A live reload of a service with DSP code is refused by the core (`E_BOOT_ONLY`: a restart reloads it). For such a service the "hot reload" of the platform means unload and load: unload the modules that need it, it leaves with them, load them again. The page receiver loaded next finds the port open in the flashed block and submits a receive only when none is pending. A load that fails after some pages are out (the card read fails, the DSP rejects a page or does not answer) frees its region: the entry shows the load error, nothing plays the part that arrived, and the next load goes on from the receiver's counters [D, host tests of the sound memory]. A load that runs when its modules leave is cancelled, and the service stays until the job has ended; a sample is never shown ready in part. Proof [D]: `digikit/shot` `shot-pool-reload` (a voice held, and a load in flight), and the rig tests of the receiver.

On a core without the flashed part the samples service is refused at its DSP imports (`E_DSP_IMPORT`: "the DSP part needs a newer core ... flash digikit"), and SHOT then as `E_MISSING` [D]. The service ABI is unchanged, so older cores keep running the rest of the package; the new DT2 and DN2 cores are declared `still-runs`.

The other way round, a card whose `samples.dks` is from before this change, on the new core: the core refuses the file with `E_SVC_ABI` ("a service file does not fit this core ... update the system package"), because the file fills the stock adapter's slots and this core has none; SHOT is then refused as `E_MISSING`. What to do: update the system package (`mise run flash` writes it; by hand, `node tools/devtools/wb.mjs --port Digitone transfer update`) [D, an assembly test run of a file with those fills; no `E_FORMAT`].

Which card goes with which core:

| Card package | Core | What happens |
| --- | --- | --- |
| from main (no Digitone II receiver) | this one | `samples.dks` of main fills the stock adapter's slots, which the core does not have: refused with `E_SVC_ABI`, "update the system package" |
| this one | main's, or a released one without the memory port | `samples.dks` is refused with `E_DSP_IMPORT`, "flash digikit"; SHOT as `E_MISSING`; the rest of the package runs |
| this one | `7a46cff2bd0b6e00` (this branch before the fix, never flashed) | the same refusal: it has no `_memory_arm` |
| a later one on the same port | this one | a receiver that submits nothing after a drop still works: the flashed entry has submitted |

### 9.4 Memory

At load the samples service takes about 327 KB of the DN2's module arena of 2,097 KB (DT2: 91 KB) [D]. With SHOT, an effect and MIDI MAPPINGS loaded, 1,282 KB stay free on the DN2 and 1,511 KB on the DT2 [D]. Of the 266 KB of bss: overviews 131 KB (64 entries of 512 columns), the read and page buffers of a fill 69 KB, pool and memory bookkeeping 18 KB (10 KB before the layers), and 48 KB that the DT2's service has too.

Two savings, not taken (the memory is enough, and the first drawing would wait). For the day that they are needed:

| Saving | Gives | Costs |
| --- | --- | --- |
| Count the overview when a page asks, with the service's peak job, and keep one | 129 KB | the first drawing of a sample answers "not ready" and asks again |
| Read 16 KB at a time in place of 64 KB | 48 KB | 4 times the card commands of a load (about 0.5 ms each) |

### 9.5 The memory range

The pool is `[0x80531000, 0x904b1000)`; the stereo rings of SHOT are the 512 KiB above it, to `0x90531000`.

Proven:
- No stock write in `[0x80531000, 0xa0000000)` in 20 emulator scenarios, by canary (finding 106). The boot loader's fill ends at `0x8052fbe0`.
- No stock read or write there in six scenarios with a watch (2027-01-01): the four machine and effect auditions and the project save and load scripts.
- DRAM content is undefined at power-on, so stock code cannot depend on a value in the range that it did not write [inference].

Missing: computed pointers (1,136 stores of the static pass have no known address), a long FM DRUM run, and any observation on a unit. Call the range "not seen in use", not "free", until steps 5 and 6 below have passed.

### 9.6 Timing: what was measured

Nothing of ours may change the firmware's sound or note timing. Measured on 2027-01-02, and again on the layered build and on the build with the port that grows, DN2 1.12, the emulator with the SHARC core, the same image and key sequence twice: tracks 2 to 16 play stock machines with a trig on every step and their effect sends up; once with no load, once while six files (1,155 pages) load into SHOT's pool one after the other. Track 1 holds SHOT with no trig, so every output sample is stock sound. Commands: the head of `shot-load-timing.manual.device.test.ts` [D].

| Over 10 s (15,000 blocks of the window, 16,650 frames) | No load | While loading |
| --- | --- | --- |
| Output, 532,800 stereo frames | reference | bit for bit the same |
| Note-on frames and their masks | 133 | 133, the same frames |
| Stock bytes of the frames to the DSP | reference | the same in every frame (only the `core/dsp-link` tail differs: the track table) |
| Largest block, mean block (the DSP's block time word: stock's own work) | 348,820, 334,920 | 348,498, 334,920 |
| Frames lost, pages rejected | none, none | none, none |

**The block time word does not see our code.** It is stock's measure of its own work: the mean is the same to the instruction with and
without 1,155 pages, and the 1,155 blocks beside a page are no larger than others. The largest block differs from run to run by a few
hundred instructions in either direction (348,498 and 348,820 with no load; 348,905 and 348,498 while loading), so the "+407" of an earlier
reading was this variation and no cost of ours [D].

What we add, measured on the rig (the page receiver with the flashed entry, driver stand-ins) [D], before the arm routine moved into
the flashed part (a callback now also reads the status there, about 3 instructions):

| Code | When | Instructions |
| --- | --- | --- |
| Tail, no request | every block while the service is loaded | 283 |
| Tail, writing the acknowledgement | every block for 0.5 s after a frame of the sender | 405 (+122) |
| Callback with a page: flashed entry, 1,024-word copy, rearm | at most once in two blocks (the sender waits for each page) | 2,254 |
| Callback with a request only | once a load | 168 |
| Flashed entry with no receiver (the drop) | a frame after an unload, or between the two slot writes | 29 before it counted and submitted again; not measured since |

The worst block of a load has one page callback and a reporting tail: 2,254 + 122 = **2,376 instructions** more than with the service idle
(0.71 % of stock's block). The callback runs with interrupts off, so the block handler can start that much later; the copy writes only pool
memory and gives every register back, so the handler computes what it would have. No sample and no note moves in the emulator, so the copy
was not cut up. While a load's track table is written, core/dsp-link's tail adds its own copy (the bytes of the frame from 0xa80).

**The stop rule for the unit** (step 8) is a recording of the stock sound. It fails when a load moves a note start or changes a note's level.

Pattern: 120 BPM. Track 1 holds SHOT and has no trig. Track 2 is a stock machine with a short, sharp sound (silent again before the next trig), trigs on steps 1, 5, 9 and 13, effect sends at zero. Tracks 3 to 16 are stock machines with a trig on every step and effects up: they are the work of the DSP. In Overbridge, record the channel of track 2 only. Make three recordings of 40 seconds each from the same saved pattern; start each recording, then press PLAY:

1. `quiet1.wav`: no load.
2. `quiet2.wav`: no load again. The difference between 1 and 2 is the jitter of the recording itself.
3. `loads.wav`: after the fourth note, load six long files into SHOT, one after the other. All six must be ready before the recording ends.

```sh
node tools/devtools/note_compare.mjs quiet1.wav quiet2.wav loads.wav
```

It compares the first 64 notes (`--notes`): each note start, counted from the first note, and the level (RMS) of the first 100 ms of each note, with the onset threshold at -40 dBFS (`--threshold-db`) and at least 50 ms of quiet between notes (`--gap-ms`). It uses `@digi/signal` to read the file and to measure the level.

| Result | Exit | Meaning |
| --- | --- | --- |
| `PASS` | 0 | no start differs from both references by more than their jitter (zero samples when they are equal), and no level by more than their spread plus 0.1 dB |
| `FAIL` | 1 | stop |
| `NO RESULT`, or too few notes | 2 | not a pass: the jitter is one DSP block (32 samples) or more, or the recording has fewer than 64 notes. Correct the recording and do it again |

Tried on test data (80 tone bursts): the same file passes; one note 32 samples or 1 sample late, one note 0.9 dB quieter and one added click each fail. The emulator recording of the measurement above has a continuous sound and gives "1 notes found" (exit 2); the comparison has not run on a recording of a unit [O].

What the recording does not see: a fault in a track or an output that is not recorded, a wrong sample inside a note that changes its level by less than the limit, a delay of the block handler that stays inside its block, and MIDI timing.

**For information only: 24,000 cycles.** This is an upper estimate of what we add to the worst block: the 2,376 instructions at 10 cycles each (3.6 % of the 666,667 cycles of a block at 1 GHz). At the measured DN2 factor of 1.326 cycles an instruction (`devices/cycle-factors.json`) they are 3,200 cycles; the rest allows for the 2,048 uncached reads and DDR writes of the copy, whose cost nobody has measured. The Performance drawer's largest block can be noted with and without loads, but it cannot stop anything: it is the block time word, which does not see our tail or our callback.

What the emulator cannot show [O]: the caches, the real DMA and the cost in cycles of the noncacheable reads and DDR writes. Step 8 below tests their effect on the sound; it does not measure their cost.

### 9.7 A second user of the sound memory, without a flash

A wavetable or a reverb room needs regions of the same range. It is not built. The DDR range and its one allocator have one owner: the service
file that holds the sound memory, which today is `samples.dks` (`dks/src/sound.rs`: the instance; `Sound`: the way to it, which the pool takes).
A second allocator over the same range would give one page to two users. So a second user goes through that file:

1. `samples.dks` exports the four verbs beside the pool calls: reserve, fill, state and release. Each runs the same `Sound` facade that the pool
   takes. The file's UI pass already moves the memory on (`tick`), so a caller has no step of its own.
2. A region crosses the module boundary as a number (slot and generation, which `Region` holds now), and its word address is a fifth call.
3. A fill needs the caller's bytes. The file's one source type (`SampleSource`) becomes a choice of two: the sample file, or a callback of the
   caller with a context word (`next_page(ctx, page) -> index`), which the worker task calls. The release of a region waits for the page in
   flight, as now, so a caller keeps its context until `state` is `gone`.
4. The cache of the pool drops its oldest released sample when a reservation does not fit (`MemoryPool::reserve`). A second user must get
   the same: an exported reserve that answers `Full` asks the pool to drop one and tries again. The pool stays the only owner of that choice.

All of this is card code: no flash, no new core. The crate `services/sound-memory` is ready for it; it knows no samples. A service of its own
would be the next step only if samples and the second user must load and unload apart, and then the file that holds the range is that service.

### 9.8 The first unit, step by step

You need: the Digitone II, its power supply, a USB cable, a MIDI DIN interface (a computer output to the unit's MIDI IN), a computer with this checkout and Elektron Transfer, and the stock file `firmware/Digitone_II_OS1.12.syx`. The whole session takes about 3 hours, of which 1 hour is waiting. Do the steps in order. **Stop at the first "stop if"**: write down what the screen shows, copy `dk/fault` from Workbench, and do not go on. Every command runs in the repository root.

**Before the day** (about 10 minutes, no unit): `mise run flash -- firmware/Digitone_II_OS1.12.syx --dry-run` ends without an error, and `mise x -- node_modules/.bin/nx run digikit/shot:pack` builds the SHOT module.

| # | Do | Good | Stop if | Time |
| --- | --- | --- | --- | --- |
| A | **Back up the +Drive.** In Elektron Transfer open the +Drive of the unit and copy every project and every sound to a new folder on the computer. Count the projects on the unit (LOAD PROJECT) and the files | the same count, and no file of 0 bytes | a file is missing, or Transfer reports an error | 20 min |
| B | **Check the backup.** Transfer one project from the folder back to an empty slot, load it and play it | it plays as the original | it does not load | 5 min |
| C | In the stock OS set USB CONFIG to Overbridge; record 10 seconds of silence and of a pattern in your DAW (the reference for the Overbridge check) | the unit records | no recording: fix the computer first | 10 min |
| D | `node tools/devtools/wb.mjs --port Digitone info` and write the output down | stock: no digikit fields. A digikit core: note its core name or image id; the ids that the package runs on are the `[dn2] cores` list of `packages/patchkit-module/src/syspkg/cores.toml` (`image:6f34213390c9113a`, `0df8ae96a527f45a`, `1897d93e1a9ee32a`, `481a84c9c524af4f`, `547500ffa05c00c6`). SHOT needs the last one, which step 1 flashes | no answer | 2 min |
| 0 | **Try the way back first, on the stock unit.** Power off. Hold FUNC, power on, press TRIG 4 (OS UPGRADE). Send the stock `.syx` over **MIDI DIN** | the unit takes it and boots stock | it does not work: flash nothing | 15 min |
| 1 | **Flash.** `mise run flash -- firmware/Digitone_II_OS1.12.syx --port Digitone --set device --modules digikit/shot --yes`. It flashes the core, puts the services and SHOT on the card, writes the system package and restarts. Keep power and cable in | `Card files updated: N.` and no `Not updated` line | boot hang, no sound, a refused step | 15 min |
| 2 | `wb info` again (as in D). SETTINGS > DIGIKIT: INFO and MODULES | the core name is `547500ffa05c00c6` (the last one of the `[dn2] cores` list); SHOT and the samples service are loaded | SHOT or the service is refused: read the text. "flash digikit": the core is not the one of this package; "update the system package": run `node tools/devtools/wb.mjs --port Digitone transfer update` | 5 min |
| 3 | Make a **new scratch project**. Never open a project you care about until step 9. Play stock machines and effects for 5 minutes | stock sounds as before | noise, halt, stuck note | 5 min |
| 4 | The Overbridge check below, without SHOT | as there | as there | 5 min |
| 5 | The memory probe. `mise run dk:run -- test/ddr-probe --port Digitone`. Wait for `ddr pass 1` with nothing playing; turn BAD up, wait one pass, turn it down | `ddr wrong words 0`, then 1 at `0x80532348` | a wrong word with BAD off, or none with BAD on | 10 min |
| 6 | With the probe loaded: play each machine and each effect at high levels; save, load, new project, change patterns, open menus. Then leave a busy pattern for an hour; power off and on; run the probe again | the count stays as after step 5; normal boot | a new wrong word, halt or noise | 75 min |
| 7 | Remove the probe (MODULES). Put SHOT on track 1. Load one mono and one stereo file, select each again, zoom the waveform, save and load the project | the right sound, the zoomed waveform draws, no stall | wrong sound, load error, halt | 10 min |
| 8 | **Timing.** The three recordings and the comparison of 9.6. Optional, for information: Performance drawer, **Include DSP block costs**, the largest block with and without loads | `PASS` | `FAIL`. Exit 2 is no pass: record again, and stop if you get no result | 20 min |
| 9 | SHOT on 16 tracks, all trigging, stereo files; play 10 minutes. Then the whole Overbridge check | no dropout; as there | any dropout or buzz | 20 min |

Take the probe off before SHOT loads a sample: it writes the whole range. A fill and one pass of it take about 3 minutes.

#### Overbridge check (about 5 minutes)

USB is not proven in the emulator: it has no host, so the packets are never built. Only a unit shows what the computer records. Before the flash, set USB CONFIG to Overbridge and check that the computer records the unit.

1. **Turn the monitors and headphones down.** A fault of this kind can be loud.
2. In Overbridge or a DAW, arm the delay, reverb and chorus returns (host channels 35 to 40) and the track channels.
3. Record 10 seconds with nothing playing.
4. Record 10 seconds with a pattern playing that has SHOT and sends to delay, reverb and chorus.
5. Record 10 seconds while a long sample loads (start the recording, then pick the file in SHOT's slot list).
6. Look at each recording with a meter or the waveform, then listen with the monitors up a little.

| Recording | Good | Stop |
| --- | --- | --- |
| nothing playing | returns and idle tracks silent (no louder than on stock) | a steady high tone (1.5 kHz and its harmonics), or any level above -80 dBFS |
| pattern playing | the returns hold only the effects, each track only its sound | a tone or a buzz that is not in the main outputs |
| while a sample loads | at most a floor below -85 dBFS on the returns for the load and half a second after | anything you can hear, a level above -80 dBFS, or anything that stays after the load |

Stop means: stop the recording, save it, restore the stock OS (the way back below).

#### The way back to the stock OS

1. The unit runs (digikit starts): Workbench, Firmware page, **Restore stock**; or `uv run python -m tools.patchkit.patchkit flash firmware/Digitone_II_OS1.12.syx --port Digitone --restore`; or SETTINGS > SYSTEM > OS UPGRADE with the stock `.syx`.
2. The unit does not start: hold FUNC at power-on, press TRIG 4 (OS UPGRADE), send the stock `.syx` over **MIDI DIN**. USB does not work in that menu. About 13 minutes.
3. Afterwards: `wb info` shows no digikit fields, and your projects load.

**Worst case.** The unit does not boot: a DSP image that the SHARC does not accept hangs the boot, because the ColdFire waits with no timeout. The flash changes the MAIN OS and the DSP image; patchkit never changes the bootstrap, the updater or section 8, so the STARTUP menu stays. A wrong assumption about the memory damages only SHARC memory [inference]; a power cycle clears it.

#### Projects with SHOT tracks, on the stock OS

**Not measured with SHOT** [O]. A try on the emulator (2027-01-02) saved a project with SHOT on track 1 on our image and booted stock 1.12 on a copy of that card; stock listed no saved project, so the copy did not carry it and nothing was learned.

Measured for other machines of ours on the Digitone II 1.11 ([findings/02](../findings/02-machines-and-parameters.md)) [D]: stock loads such a project with no fault, the track is FM TONE, and the parameter values are kept and read as FM TONE's. So expect each SHOT track to come back as FM TONE with other values than you would set, and no sample. The way to avoid the question: put SHOT only in the scratch project of step 3, and delete that project (or take SHOT off its tracks and save) before the way back. Do not save such a project on the stock OS if you want SHOT back: the backup of step A holds the projects as they were before digikit. Before the way back, transfer the projects that use SHOT to the computer too.

### 9.9 Open

- [O] Whether the stock LP0 driver on silicon takes the sender's frames as the emulator does (ready polling, a frame dropped with no receive pending).
- [O] Whether bytes that the DSP writes into the record arrive when the core's cache is on (finding 257).
