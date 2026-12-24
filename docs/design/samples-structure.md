# The `samples` service by concept (plan step 3h, second half)

Status: proposed 2026-12-25, waits for Em. Nothing is built. Rules: [architecture rules](architecture-rules.md), [service standard](service-standard.md).

## 1. What this step leaves alone

Em agreed a design for loading samples in the background on 2026-12-21 (#1347, not merged, not started). It gives the entries of the pool one owner, `Entries`, and replaces the state that now lies in `table.rs`, `store_pool` and `tracks.rs`, how a load starts, and the seam to the pool adapter (`backing.rs`, `pool.rs`). Restructuring those first would be thrown away. They keep their files and names here.

What is left is small: the waveform windows, the import loops, and the tests.

## 2. Today

- **Four import loops.** Two exist only because constants (`CLIENTS`, `ENTRIES`, `STORE_CLIENTS`) live in a file that also needs their reader. One exists because `events.rs` holds both the event type and what the owner does with it.
- **`PeakWindows::window` takes twelve arguments.** Two never vary (the job cells and the job's end routine), one says where the samples are, four are the question (`WindowAsk` holds them already and is taken apart before the call), two say where the answer goes.
- Two types are named `Req`; one is a pool request, the other a window request.
- Three test-only methods in the window code.
- The old contract tests, not the standard suite.

## 3. After

```text
services/samples/src/
  samples.rs           the owner, with samples/reentry.rs: what it does with an event
  pool_size.rs         clients and entries: the constants both backings and the table share
  peak_windows.rs      PeakWindows: the waveform windows a page asks for, and their cache
  peak_windows/        peak_job, window_ask, window_request, window_source, extrema
  events.rs            PoolEvent, the type only
  table, tracks, store_pool, backing, pool, writes, entry, files, dsp   unchanged
```

```rust
// before: twelve arguments
self.peaks.window(core, jobs, done, target, index, token, first, frames, columns, out, capacity)

// after: what is asked, and where the answer goes
self.peaks.window(core, target, &ask, answer)
```

`PeakWindows` gets the job cells and the end routine once, when the service starts. `answer` is the caller's buffer with its size, checked in one place.

**Not changed: the calls that do nothing without a pool adapter.** Read on 2026-12-25: a service without its adapter is refused at the start, `add` and `set` refuse already, and a refusal in `tick` or `release` would break the clean-up of a module. So this is no silent failure that a user can meet. A comment at the adapter says so.

## 4. Not in this step

The pool limits in the ledger (3c), background loading (#1347), and any change of what a module calls. The nine `dk_sample_pool_*` calls keep names, arguments and answers.

## 5. Tests

- **Unit:** the 103 tests stay with their part; the window tests build `PeakWindows` with plain arguments, so the test-only methods go.
- **Contract:** the standard service suite, on all three devices.
- **Device:** the two files of this service prove how samples are stored on the card, not the pool; unchanged.

## 6. One PR

| Step | Content | Proof |
| --- | --- | --- |
| 1 | Constants, the event's two halves, moves into `peak_windows/` | same bytes; no import loop |
| 2 | `window` with four arguments, names, test-only methods gone | host tests; size |
| 3 | The standard suite | tests only |

Device run for step 2: SHOT's waveform on each device (`wave-playhead` on the Digitakt II and Digitone II, `wave-detail` on the Syntakt), about 15 minutes [estimate]. No more memory; the code should shrink.
