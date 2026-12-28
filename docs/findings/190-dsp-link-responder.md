# 190: what the ColdFire reads of the DSP reply, and the link responder

The DSPI2 reply record (2,748 bytes, copied by the ISR to `0x8000488c` on DT2 1.17 and `0x800053a4` on DN2 1.12) is what a
test without a DSP has to fake. `--dsp link` (`periph::link_peer`) fakes it with the fields below and nothing else.

## Static read (DT2 1.17, DN2 1.12)

- **[V]** The stock ColdFire has no DSP restart or stall detection in this repo's runtime: `dsp_restarted`
  (`runtime/core/link/src/lib.rs:189`) has no event source. The stall check is the heartbeat watch
  (`runtime/core/src/rs/src/watch.rs:258-282`): it acts only on a record whose word 0 low half is `DIAG_MAGIC` and `n > DIAG_HEARTBEAT`,
  and it needs diag word 1 to grow (a larger value is a beat; the other record of a stopped DSP is not).
- Stock readers of the record copy (refscan, `--base 0x40000400` over `section_3_MAIN_OS.bin`; **[D]**: the table below was also checked
  against the disassembly of each site by one agent, a second one has to check it before it is [V]):

  | image | copy | site | what it does | reads |
  | --- | --- | --- | --- | --- |
  | DT2 1.17 | `0x8000488c` | `0x4002dd60` | `pea`: the block ISR passes the buffer to the SPI driver | the copy |
  | DT2 1.17 | | `0x4002d3a8` | `lea`, then halfwords at `+0x1c`, `+0x1e`, `+0x20` of a 0x54-byte row | slot rows |
  | DT2 1.17 | | `0x4002f0dc` | `addi.l`: 8 halfwords (16 bytes) at `+0xa9c` or `+0xaac` (by a toggled word), copied to `0x409667cf` | 16 bytes; nothing reads the copy |
  | DT2 1.17 | | `0x4002f108` | `lea +0x16` (`0x800048a2`): one halfword, copied to `0x409667df` | no reader of the copy |
  | DT2 1.17 | | `0x4002ef90`, `0x4002f148`, `0x4002f1b8`, `0x4002f1cc`, `0x4002f1f6` | `pea +0x1c` (`0x800048a8`); at `0x4002f148` it is the source of a 0x20-byte copy to `0x40966798` | slot rows, from `+0x1c` |
  | DN2 1.12 | `0x800053a4` | `0x40025e8a` | `pea`: the ISR passes the buffer to the SPI driver | the copy |
  | DN2 1.12 | | `0x4002540c` | `lea`, then halfwords at `+0x1c`, `+0x1e`, `+0x20` of a row (the same function as DT2 `0x4002d3a8`) | slot rows |
  | DN2 1.12 | | `0x400277ac`, `0x40027978`, `0x40027a08`, `0x40027a10`, `0x40027a34` | `pea +0x1c` (`0x800053c0`) | slot rows, from `+0x1c` |
  | DN2 1.12 | | `0x4002795a` | `lea +0x16` (`0x800053ba`) | one halfword |

  **[C]** The earlier text listed `0x4002540c` as a reader of word 0 and `0x4002f0dc` as 16 halfwords. `0x4002540c` reads `+0x1c` and up
  (so "no stock reader of word 0" stands), and the `0x4002f0dc` loop moves 8 halfwords, 16 bytes (the 16 bytes at
  `+0xa9c`/`+0xaac` of [125](125-dsp-cycle-counter-consumers.md) line 54). That finding's "exactly three references" counts only the
  buffer base; the scan finds 9 hits on DT2 (3 of the base, the rest at `+0x16` and `+0x1c`). Coverage 96.8% (DT2) and 96.6% (DN2): a lower
  bound, a pointer held in memory is not seen.
- No stock reader of word 0 (the cycle delta). The readers at `+0x1c` take the fields of the slot rows; the diagnostic words sit at
  `+0x44`/`+0x48` of those rows, further than the `+0x1c..+0x20` fields and the 0x20 bytes the `pea +0x1c` sites hand on (not traced
  past the copy).
- Word 0 (cycle delta) and the diag block are read by `core/health` and the watch only (this repo's runtime).

## What the responder writes

Cycle word (a 3-frame idle pattern), diag magic `0xD1A6|32<<16`, heartbeat (diag w1, one per frame), and the code-channel
acknowledgement at `0x60` computed by `link_receiver` from the tx tail (finding 31: idx order, new transfer at idx 0, LAST, END,
bad check count, window ranges). The ack follows its chunk by two frames (measured). Everything else stays zero: registers,
breadcrumbs, voice heartbeat, ring addresses, fault words, stats pages. DSP code never runs.

**Acceptance rules.** `Windows` (`periph::link_receiver`) is the one owner of "does this write fit": window 0 is the slot block
(16 words, a chunk that starts in it must end in it) and then the area (`dsp_area_bytes / 4`), window 3 the 3 stats control words, and
windows 1 and 2 are bounded by `24 * rows` words, where `rows` is what the image linked for `window1.count` and `window2.count` (the
DSP's `_dl_win1_rows`, `_dl_win2_rows`; 0 when no registry is bound, so every write there is refused with status 3). A chunk past its
window stops the transfer with status 3; a bad check word counts in nerr and the chunk is dropped; an empty non-END chunk counts as a bad
check (the DSP reads the check word through a register that only a payload sets). The DSP holds the counts only as immediates linked into its code (`R3 = _dl_win1_rows`), so the responder takes them from the
same link: the daemon re-applies the image's record modules to the stock image (`runtime_patch::dsp_window_rows`) and reads
`Plan::dsp_window_rows` (`window1.count`, `window2.count`). An image that is not what those modules build now is refused at
`--dsp link`, as is one without the code channel hook; the image and its patch record carry nothing extra for it. The check runs
when an image is seen for the first time by this patching code; later loads take the stored answer.

## Shadow comparison (`DIGI_LINK_SHADOW`, `link_replay`)

The SHARC+ peer is wrapped, every reply is compared with the responder's, and the stream is recorded; `link_replay` reruns it
(`.dkls` v2 holds the window row counts). The acknowledgement slot is compared from the first transfer start on (a restored session
carries the real DSP's last transfer).

- **DN2 project-reload:** acknowledgement, heartbeat counting and fault words identical on every frame; 37 offsets differ, all
  unmodelled fields: cycle word bytes 2/3, diag registers (w3 to w13), voice heartbeat, breadcrumb, ring addresses.
- **DT2 project-reload:** same set, plus byte `0x15` (constant 2 in the real record) and `0xa9c` to `0xabb` (constant `0xff`
  fill), both unread (above), and the cycle word bytes 1 to 3.
- **fx-routes-popup (shadowed, stays on `sharc`: it reads the DSP row words through `dspBytes`):** DN2 6,868 frames, DT2 4,989 and
  3,909 frames: the acknowledgement slot never differs. The extra differing offsets are diag w24 (`D_FXLAST`, read by `merge_stop` only)
  and w26 (read by nothing).
- **Refusal cases (`DIGI_LINK_SHADOW_PROBE=1`, `link_probe`; fx-routes-popup session, both devices, rows 8 and 3 in windows 1 and 2):**
  once the tail has been idle, the shadow injects 13 chunks (24 with their ENDs) into the tail of the frames both peers see. The real
  DSP answered: window 1 or 2 last word taken (status 1), the word past it status 3; window 3 word 2 taken, word 3 status 3; window 0
  past the area, a chunk crossing the slot block, an oversized chunk: status 3; a bad check word: nerr 1 and the resend taken
  (cum 1, nerr 1); a chunk after a refusal: stays stopped. **The ack slot differs at no offset on DN2 (6,770 and 4,553 frames) or DT2
  (5,096 and 4,097 frames).** The cases found two rules the first responder had wrong, now fixed: it took every write to windows 1 and 2,
  and it took empty chunks that the DSP counts as bad. **[O]** An image without a registry (`rows` 0) was not run against a real
  DSP: no patch set builds one (all carry `core/dyndsp` and `core/dynfx`); it is the same bound with `rows` 0 and has a unit test, so it
  rests on the DSP source (`dsp-link.inc`, externs 0 when unbound) and not on a shadow run.

**The sample pool's wire extension is answered; any other widening is refused at load.** An image that widens the wire (`core/sample-pool`,
`cf.link.hook.boot_wire_size`: 16 bytes, 0xabc to 0xacc) gets the extension from its DSP: the receiver ack of the page protocol (magic, version,
status, error and count, pages accepted, last tag, checksum). `LinkPeer` answers it from the page frames the ColdFire sends to link port 0
(`Peer::link_bytes`, `periph::sample_pool_ack`), following `spw_dsp_rule` and `sample-pool.s` (`_sp_reply`); the pool's page range comes from
`[adapter.sample_pool] ddr_bytes`. `Plan::dsp_wire_extensions` lists each widening (site and size from the DSP literal); `--dsp link` refuses an image
with a widening `sample_pool_ack::plan_extra` does not answer, and `LinkPeer` panics on a frame of another length instead of padding it. The shadow
counts the frames it did not compare (`uncompared_frames`). Not modelled: status 3 (dead), which a healthy DSP never reports.

**[V]** `live-service-start` (DN2, shadow on the SHARC+ run of the same image): 0 ack-slot differences, the same 37 unmodelled offsets (diag words, cycle
word). The E_BUSY seen on link was not a wire difference: the load ends `E_BUSY` at the lifecycle step `install` of the machines service, the installer's
gate (`loader/install.rs` `Gate::clear`, `Refusal::Busy`) that refuses a firmware hook while the BgWorker is inside a job. The boot's project load still runs
when the runtime reports ready. **[V]** Measured on DN2 (same image and patch set `device`, emulated clock, from runtime ready to the BgWorker waiting at its job
loop): the job runs about 612 ms on `link` (3.8 ms to 615.5 ms) and 602 ms on `sharc` (3.8 ms to 606.1 ms), a 1.6% difference. So the E_BUSY is not a missing
DSP answer: a load placed in the first 0.6 s after ready meets a busy BgWorker in both modes, and the earlier "a 2 s pause let it pass" is this window. The
individual waits of the job were not traced; equal duration shows it waits on nothing the responder answers differently (cycle word, health, acks).
The gate's refusal is covered by `park_tests` (`loader/tests/park_tests.rs`); no test places a load inside the window, the device test waits it out. The test now waits until the BgWorker
waits at its job loop (the gate's own rule), in emulated time. **[V]** `native-page` failed with "at_instr is in the past" because `scheduledTurns` read the
clock and sent absolute instruction counts, and the daemon runs on between the two calls; `input.schedule` takes `from_now` (counts from the elapsed count at
placement) and the helper uses it.

**Routes into link mode, all through the `firmware_patched.rs` refusal (`image.wire_widened`) [V, read after the rebase onto #997]:** a boot and a snapshot
restore are one function (`load_patched` computes `link_rows` before the cache, so the check precedes both; the snapshot key carries the mode). A stock image with
`dsp: link` reaches `attach`, which refuses link without a patched load. `load_stock_over` and a hot load keep the running runtime, whose MAIN (and so its wire) is
unchanged. The shadow path (`patch_job.rs`, `DIGI_LINK_SHADOW`) runs on the SHARC+ and only compares: a widened image there is not refused, its longer frames are
counted in `uncompared_frames`, and the shadow process now exits with status 3 naming that count (`ShadowPeer::drop`). No automated shadow test exists.

**[O]** The differing fields are logged or used by `merge_stop` only. A module reading them (a debug view of the registers) must
use `sharc`.

## Gaps: what `dsp: 'link'` never gives a test

- The cycle word is a fixed idle pattern and the diagnostic block holds only the magic and the heartbeat: a link test must not assert
  DSP load, health, a fault word or a stall; `mem.read` of a DSP record reads these constants (or zero).
- No DSP code runs: a module whose DSP code crashes, hangs or computes wrongly passes. No audio, no PCM, no effect buses, no
  stats pages (window 3 is acknowledged, never produced). `pcm.*`, `dsp.*`, `audio.*` and `sharc.*` fail in a test session.
- The acknowledgement follows the rules of the DSP's hook for a DSP that works; a DSP that halts or restarts is not modelled
  (`dsp_restarted` has no event source, above).

## Link counts as coupled (tests moved off the SHARC)

`Session.start` takes `startEmpty` on a reusable session of any mode that acknowledges the code channel (`acksCodeChannel`: `sharc`, `link`), and
`expectModuleLoad` (`tests/conformance/assert-load.ts`) accepts `link`. A DSP RPC (`pcm.*`, `dsp.*`, `audio.*`, `sharc.*`) still throws on `link` with
a named error (`DSP_ONLY_RPC`), so a test that moved wrongly fails loudly. **[V]** Each moved file below passed on `link`.

| file | test | old -> new | reason | min/week of the audit |
| --- | --- | --- | --- | --- |
| diag/memaudit | the clean, stray and full sets | sharc -> link | ColdFire write watch; the machines service needs the code channel acknowledged | 211 |
| boot/boot-restart | select, restart, boot | sharc -> link | voice rows now read from the ColdFire pool `machines.voice_rows` (CAPACITY); the per-row type check read the DSP registry and is dropped | 209.9 |
| boot/safe-mode | counter, flag, power cuts, reset in init | sharc -> link | `dsp.peek` of the rows replaced by the pool read | 80.6 |
| boot/safe-mode-key | cold boot with REC held / released | sharc (kept, split out) | `initial_buttons` is refused without the coupled engine (`firmware_load/inner.rs`), not a DSP read | 127.7 |
| capacity/inferred-needs | MODULES against CAPACITY | sharc -> link | CAPACITY and MODULES are ColdFire | 88.3 |
| machines/machine-rows-dn2, frametype-hook | tables, rows, frame type hook | sharc -> link | ColdFire tables and the frame-type interrupt | 83.0 |
| machines/roundtrip, src-page-dt2 | project round trip, SRC page | sharc -> link | page and row assertions on ColdFire | 57.5 |
| modules-capacity | MODULES, CAPACITY lists | sharc -> link | ColdFire | 7.2 |
| fixtures/module-load, conformance load-dn2, load-dt2 | module loads | sharc -> link, `patchSet: 'device'` | nothing from the DSP is compared; the emulator set widens the wire, link refuses it | 148.7 |
| introblank | no boot screen, boot screen selected | sharc -> link | intro frame hash and tick counter (ColdFire) | 61.3 |
| introblank-note | a note plays | sharc (kept, split out) | PCM peak | (in the line above) |
| bootscreen-safe | REC held | sharc (kept) | `initial_buttons`, as safe-mode-key | 53.0 |
| bootscreen-fault | a fault in the intro callback halts | sharc (kept) | on link the halt reaches the client as `RpcError: Halted (code 6)`, on sharc as `guest fault during boot: Halted`: a difference of the daemon's halt report, not of DSP state | 17.4 |
| fx-track-route-kit test 2 | project save controls | sharc (kept) | the shared booter `inspectFxBoot` compares DSP image bytes and starts a PCM tap | 65.1 |
| shot/smp-turn (dn2, dt2) | the slot box and the knob glyph | sharc -> link | the box shows a number for a pool entry the DSP took; link acknowledges the pool pages (2026-12-20) | not audited |
| shot/shot-picker (dt2) | the slot list, the browser, a file loaded into a pool slot | sharc -> link | SMP is read from the stock sound object instead of the DSP word `_dv_params`; shot-user-samples (dt2) and shot-supersede (dn2) prove on sharc that the value reaches the DSP | not audited |
| reload/reload-bookkeeping (dn2, dt2) | the code-only reload, the transport refusal, a project load without its machine | split from reload.device | ColdFire state only; the cases that compare sound stay on sharc in reload.device | not audited |
| fx/route-persistence, fx/signed-knob (dn2, dt2) | route words, pages, row words, the kit round trip | sharc -> link | ColdFire state only; they ran on sharc through a hidden default of `withPreparedFxSession`, now removed | not audited |

Moved: about 947 recorded minutes of the 4,712 on sharc (20%; the records span 5.1 days, so a week is more). **[O]** `initial_buttons` on link
(the cold boot with a key held) would move safe-mode-key and bootscreen-safe, about 181 minutes; **[O]** the halt report of link.

The Syntakt's DSP is a peer CPU, not a SHARC: its `link` mode answers the peer's mailbox instead of the DSPI2 record ([209](209-syntakt-link-mode.md)).

On 2026-12-18 another session's runtime log check found that `dk:dev --module digikit/shot` boots on DN2 and DT2 link with no runtime log error specific to link. Its only error, `MOD_LOAD ... result=1`, is the same on sharc; result 1 is DKRT_LOADING, and #1304 stops flagging it.
