# Device memory dump and views (plan, 2026-12-13)

Goal: read device RAM into a file, and look at it with an LLM-friendly CLI and with workbench views, so a bug that only hardware shows can be
found from bytes instead of from a guess. Agreed with Em on 2026-12-13. Sources: [debug module](../../modules/tool/digikit/debug/README.md)
(PEEK 0x21, profile commands), [peer audio](../../runtime/platform/peer-audio/README.md) (mailbox, STATS), [INSTRUMENTATION](../INSTRUMENTATION.md),
[ADDRMAP](../ADDRMAP.md), [debug mode and probes](debug-mode-and-probes.md), [observability](observability.md).

## Motivation

Three Syntakt bugs showed only on hardware and were found by reasoning, not by reading memory: the boot upload, the `0xBEEF` fill of a region
that should have held data, and a 4 KB window that repeated. Each is a question about bytes at a known place at a known moment. Today the only
tool is PEEK (512 bytes a call, one address at a time, no file, no comparison).

## Decisions

- **Device side: a `DUMP` command of the debug module.** It streams named RAM ranges from the device file (`[digikit] peek` today, then named
  ranges with a label per range). Never MMIO: a read can clear a FIFO or a flag. Transport is usb-bulk where the device has it, SysEx as the
  fallback. Every chunk carries a hash, so a bad chunk is retried alone. A dump is taken at a defined point (after boot, or on a trigger event
  from `runtime-events`), and it is **not atomic**: the file records the read time of each chunk, and the CLI marks ranges that changed while
  the dump ran (a second read of a sample of chunks).
- **Syntakt peer DDR.** A peer read command in the peer-audio receiver copies chunks into the shared window and the mailbox, and MAIN streams them
  as above. It works only while the receiver runs (after the first audio frame); a dump before that is refused with a reason, not empty.
- **DT2/DN2 SHARC memory** later, as a producer into the existing DSP-dump workbench artifact through the DSP link (captures per target, joined
  with sharcdb at view time; never merged into sharcdb).
- **One file format, one implementation.** A dump file holds a header (device, image id, firmware version, the ranges with labels, per-chunk read
  times, hashes) and the bytes. One TypeScript implementation in `packages/workbench-core` reads, writes, diffs and classifies it; the CLI and
  the views both use it. No second reader in Python or Rust.
- **`wb mem` CLI, written for an LLM.** Summaries first, bounded output, `--format json` everywhere.
  - `dump`: take a dump from a device or the emulator into a file.
  - `map`: per region, a byte-class breakdown (zero, 0xFF, RAM-test patterns, ASCII, low and high entropy).
  - `diff A B`: changed runs merged and ranked by size, with the symbol (cfdb, sharcdb) and the region; the output is capped and says what was cut.
  - `find`: bytes, a string or a pattern, with hits and context.
  - `read ADDR --type STRUCT`: decode a struct from the declarations.
  - `symbol ADDR`: the name and offset.
  - `watch`: poll a range and write a JSONL series that a `dk.profile` producer reads (profiling stays through dkprof).
- **Workbench views (Pixi, as `DspBlocks.tsx` and `TraceTimeline.tsx`).**
  - A Hilbert-curve byte-class map of a dump, with the device-file regions and the cfdb/sharcdb symbols as overlays.
  - A diff map: device against emulator at the same point, or before and after an action.
  - A struct panel and a hex panel beside the map.
  - SHARC buffers as waveforms.
- **Speed.** About 200 KB/s over SysEx (128 MiB is about 11 minutes), about 1.5 MB/s over bulk. The CLI therefore defaults to named ranges, not
  the whole of RAM, and shows an estimate before it starts.

## Phases, effort, payoff, confidence

| Phase | Content | Effort | Confidence |
| --- | --- | --- | --- |
| 1 | File format and TS implementation, `DUMP` in the debug module, `wb mem` dump/map/diff/find/read/symbol, Syntakt peer read command | 2 to 3 days | high |
| 2 | Pixi views: Hilbert map, diff map, struct and hex panels | 2 to 3 days | high |
| 3 | SHARC memory as a producer of the DSP-dump artifact, waveform view | 2 to 3 days | medium |
| 4 | `watch` as a dk.profile producer | 0.5 day | medium |

Payoff: every future "the device differs from the emulator" question becomes a diff of two files at one point. Phase 1 alone pays for the three
Syntakt cases above. Phase 3 is the weakest: the SHARC link has limited bandwidth and the lifecycle is unproven on DT2/DN2 (follow-up below).

## Rules for the work

- Device facts (ranges, labels) come from `devices/*.toml`; code branches on capabilities, not device names.
- No MMIO range is ever listed. The list is checked by a unit test over the device files (a decision test, not a wiring test).
- A device test asserts only what the firmware shows; a dump test waits on a runtime event, not on time.
- The emulator side of a diff uses the same file format, produced by the daemon, so the diff code has one input type.

## Follow-ups agreed with Em

- Peer event channel: done.
- Faster peer load: done.
- SHARC lifecycle probe on DT2/DN2: open (needed before phase 3).
- Card-matches-build check: open (the card's modules against the build that produced them, reported by the CLI and the workbench).

## Open questions

- Where the trigger point of a dump comes from for a user (a CLI flag naming a runtime event, or a menu entry of the debug module).
- Whether the dump file is compressed on disk (zero and 0xFF runs are most of RAM); a chunk hash is over the raw bytes either way.
- How the diff aligns a device dump and an emulator dump whose heaps differ in layout (by region and symbol, or by raw address only).
- Whether `find` and `diff` run over a dump in a worker for the views (large files) or only in the CLI process.
