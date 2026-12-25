# The `samples` service by concept (plan step 3h, second half)

Status: built (2026-12-25), as agreed with Em. Rules: [architecture rules](architecture-rules.md), [service standard](service-standard.md).

## 1. What this step leaves alone

Em agreed a design for loading samples in the background on 2026-12-21 (#1347, not merged, not started). It gives the entries of the pool one owner, `Entries`, and replaces the state that now lies in `pool/table.rs`, `pool/store_pool/` and `pool/tracks.rs`, how a load starts, and the seam to the pool adapter (`pool/backing.rs`, `pool/adapter.rs`). Their inside is not touched here. They do move into the folder of their concept, so that the service has the shape of the others now and #1347 finds its place ready.

## 2. Today

- **Four import loops.** Two exist only because constants (`CLIENTS`, `ENTRIES`, `STORE_CLIENTS`) live in a file that also needs their reader. One exists because `events.rs` holds both the event type and what the owner does with it.
- **`PeakWindows::window` takes twelve arguments.** Two never vary (the job cells and the job's end routine), one says where the samples are, four are the question (`WindowAsk` holds them already and is taken apart before the call), two say where the answer goes.
- Two types are named `Req`; one is a pool request, the other a window request. (Step 3: `PoolRequest` and `WindowRequest`.)
- Three test-only methods in the window code.
- The old contract tests, not the standard suite.

## 3. After

```text
services/samples/src/
  samples.rs           the owner: checks the caller, asks a part; samples/reentry.rs: what it does with an event
  peak_windows.rs      the waveform a page asks for: PeakWindows
  peak_windows/        peak_job, window_ask, job_link
  pool/                which samples are loaded and where they are read: table, the two backings (tracks, store_pool/),
                       backing, adapter (pool.rs before), entry, answer, window_source, window_target
  pool_size.rs         client slots and entries of each backing: the pool and writes.rs read it
  dsp/                 the DSP section of a module: check, claim, admit
  writes.rs            the queue of table writes over the DSP link
  extrema.rs           the arithmetic of a peak: pure
  events.rs            PoolEvent, the type only
  files.rs             sample paths
services/samples/dks/src/
  exports.rs           the nine calls (`glue.rs` before)
```

| Owner | Owns | Verbs |
| --- | --- | --- |
| `Samples` | the parts, the lifecycle | the verbs of the exports |
| `PeakWindows` | the window cache and the one job in flight | window, overview, finish, reset |
| `Writes` | the queue of table writes to the DSP | publish, pump, drained, close |
| `PoolTable`, `Tracks`, `StorePool` | the entries and their loads, until `Entries` of #1347 | unchanged |

**One job each.** The test: say what a part does in one sentence without "and".

| Part | Its one job | What leaves it |
| --- | --- | --- |
| `Samples` | passes a request to the part that answers it | nothing is decided or computed here |
| `PeakWindows` | keeps the last window of a client and says whether it answers a question | folding goes to `PeakJob`, arithmetic to `extrema`, reading to `WindowSource` |
| `PeakJob` | folds one window, step by step, off the UI task | posting its end (the service file does it) |
| `WindowAsk` | one question, checked: range, columns, buffer size | the checks now in `window` |
| `Backing` | picks the store or the card | asking for an overview (`Samples` does it) |
| `Writes` | sends table writes over the link, one at a time | - |

`Tracks` still does three jobs: the client slots, the loads and the mirror for the DSP. That is the part #1347 splits (`Entries`, `Loader`), so it is named here and not split twice.

**Boundaries, one direction only:** `samples` -> `peak_windows` -> `pool` -> `writes`, `extrema`, `files`; `dsp` -> `pool`. Read from today's imports, five places break this and are cut:

1. The shared constants go to `pool_size.rs` (two loops). It stays at the top, like `extrema.rs`: `writes.rs` reads it too, so in `pool/` the folders `writes` and `pool` would import each other.
2. `Tracks` is one of the two backings of the pool, not a table of the DSP: it lies in `pool/`.
3. `Fold` is used by the store and by the windows: `extrema.rs` stays at the top.
4. `Backing` got the whole `PeakWindows` to stop a window (`detach`, `release`). `detach` answers with the client it freed and `release` calls back for each, and `Samples` stops the window. `Target`, `WindowSource` and `Counted` (the overview a job counted) say where samples are read or kept, so they lie in `pool/`.
5. `PeakJob::end` builds a `PoolEvent` itself; the end routine in the service file posts it.

```rust
// before: twelve arguments
self.peaks.window(core, jobs, done, target, index, token, first, frames, columns, out, capacity)

// after: what is asked, and where the answer goes
self.peaks.window(core, target, &ask, answer)
```

`PeakWindows` gets the job cells and the end routine once, when the service starts. Both belong to the service file, so the owner type names its file (`Samples<File>`, `JobFile::job_link`), as the sequencer names its firmware seams; `Provider::start_in` has no argument for it. `answer` is the caller's buffer with its size, checked in one place. The owner file is `peak_windows.rs` beside `peak_windows/`, so no module has the name of its parent.

**Not changed: the calls that do nothing without a pool adapter.** Read on 2026-12-25: a service without its adapter is refused at the start, `add` and `set` refuse already, and a refusal in `tick` or `release` would break the clean-up of a module. So this is no silent failure that a user can meet. A comment at the adapter says so.

## 4. Not in this step

The pool limits in the ledger (3c), background loading (#1347), and any change of what a module calls. `Backing::peaks` (`pool/backing.rs`) still takes eight arguments: they are the parts of the pool it reads, which belong to the inside of `Backing` and wait for `Entries` of #1347. The nine `dk_sample_pool_*` calls keep names, arguments and answers.

Two methods stay for tests:

- `Samples::on_store` makes the owner over a given store. `Provider::start_in` finds the store in an image table of function addresses, which a 64-bit host build cannot read. It is public because the integration tests are crates of their own.
- `Writes::table` (`cfg(test)`) gives the record and control addresses of a client slot, so a `Tracks` test sees that each slot keeps its own. The other sights of these words are the link writes of a publish, which need a ready image and a pump, and the two statics that exist for device tests.

## 5. Tests

- **Unit (most):** the 103 tests move with their part. `PeakWindows` is tested with a made-up `Target` and a buffer: cache hit, a newer question while a job runs, a job that fails, a reset, a buffer that is too small. No service start and no test-only method.
- **Contract:** the standard service suite, on all three devices. On the Syntakt, which renders on its peer CPU, a module opens a pool over a made-up store instead of bringing a track table (`Samples::on_store`; a host build reads no store from an image).
- **Integration (one, new):** through the built file's exports: add an entry, ask for a window, run the job, take the columns; then unload the module and ask again. Real code from the call to the columns, only the store or the adapter is made up (`tests/window.rs`, once for each backing; the runtime behind the imports is a `FakeCore`). Before this only SHOT's device tests saw this path.
- **Device:** the two files of this service prove how samples are stored on the card; unchanged.

## 6. One PR

| Step | Content | Proof |
| --- | --- | --- |
| 1 | The five cuts | host tests; no import loop, between folders too |
| 2 | Moves into the folders | same bytes; moved-lines check |
| 3 | `window` with four arguments, names, the window's test-only methods gone | host tests; size |
| 4 | The standard suite and the integration test | tests only |

Device run after step 3: SHOT's waveform on each device (`wave-playhead` on the Digitakt II and Digitone II, `syntakt/second-page`), about 15 minutes [estimate]. No more memory; the code should shrink.
