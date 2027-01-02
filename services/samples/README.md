# samples service

A service of the digikit runtime that gives a module its sample pool: the nine `dk_sample_pool_*` calls (`sdk/include/dk/sample/pool.h`), per-track stereo samples bound to
one of three storages (the layers below), and bounded peak windows for a picker. A module that has a track table in its DSP section (version 5, record kind 2) owns
one client slot; its tracks are published to the DSP by queued link writes. It follows the template of [services/shortcuts](../shortcuts/README.md): one owner object, its
concepts beside it. It differs from it in having no record kind (so no `Records` part) and a `DspPart`.

## Layers

```text
modules and the picker
SAMPLE POOL   this service: knows samples (file, name, length, planes, peaks). For its caller it is a repository: "give me this sample"
  storage     one port (`pool/storage.rs`), three storages, one chosen at start:
                the stock pool (Digitakt II)        pool/stock_pool.rs over the flashed adapter core/sample-pool
                sound memory (Digitone II)          pool/memory_storage/ over services/sound-memory
                the host's SampleStore (Syntakt)    pool/store_pool.rs
SOUND MEMORY  services/sound-memory (crate dkrt-sound-memory, no service of its own): knows bytes only. reserve(bytes) > region; fill(region, source);
              state(region) > waiting, filling, ready, failed, gone; release(region). It owns the pages, the queue, the worker
              task, the link, resends and the abort of a fill. It cannot import the pool (the crate's border). The service file holds
              the one instance beside the pool (dks/src/sound.rs)
FLASHED PART  core/dsp-memory-port: the road into the DSP's memory, with the page receiver on the card (dks/dsp/page-receiver-dn2.s);
              no knowledge of samples
```

```text
src/samples.rs   the owner `Samples`: private state, the module API that needs the object as methods (`open`, `peaks`, `peaks_window`), `Provider` (start_in), `DspPart` and `Ticker` in one block each
src/peak_windows.rs  the waveform a page asks for: `PeakWindows`, one window for all clients, state in the owner
src/peak_windows/  `peak_job.rs` (`PeakJob` in `PeakJobs`: the one job's data, outside the owner), `window_ask.rs` (`WindowAsk`: what a call asks for, and its checks),
                 `job_link.rs` (`JobLink`: the job cells and the end routine the service file gives the owner at its start, through `JobFile`)
src/pool/        which samples are loaded and where they are read:
  table.rs       `PoolTable` in the cell `POOL_TABLE` (outside the owner): what the pool calls read and write at once, and the bodies of those calls
  tracks.rs      `Tracks`: the clients' slots and their state machine (`dkrt_sdk::sample_tracks`), bound to a file storage and to the table writes (`Device` is its environment)
  file_storage.rs  `FileStorage`: a storage that keeps one card file behind a handle (the calls of `dkrt_pool.h`), under the tracks
  stock_pool.rs  `StockPool`: the stock adapter's calls, found through its table `sample_pool_info` (`StockPool::from_info`), or given by a test
  memory_storage/ `MemoryPool`, the pool over sound memory: `catalogue.rs` which file lies in which region and who uses it (equal files, the
                 cache), `planes.rs` how a sample lies in a region, `source.rs` the bytes of a load, `overview.rs`, `window.rs`, `loaded.rs` peaks
  storage.rs     `Storage`: what the owner asks of any of the three; `storage/tracked.rs` a file storage under the tracks, `storage/store.rs` the SampleStore
  any_storage.rs `AnyStorage`: which of the three holds the data, chosen once at `start`, and `on_storage!`
  store_pool.rs  `StorePool`: the module pools on a platform host's SampleStore, per (owner, index); `store_pool/load.rs` is one load (clear, reserve, write chunks, publish)
  entry.rs       `Entry`: the entry a call names
  answer.rs      `Answer`: the buffer of a caller and its size
  window_source.rs, window_target.rs  what reads the frames of a window, and what a call resolves to
src/pool_size.rs how many client slots and entries each storage has
src/writes.rs    `Writes`: the queued table writes over the DSP link (close, publish), one in flight at a time, and when a client's table may be written
src/events.rs    `PoolEvent`; what the owner does with one is in `samples/reentry.rs`
src/extrema.rs   the arithmetic of a peak
src/files.rs     the sample root of the device and the identity of a file (`probe`)
src/dsp/mod.rs   check, admit and claim of the track-table record of a DSP section
src/lib.rs       docs, `mod` and `pub use` only
service_file.rs  `ServiceFile`: what the owner asks of the file it is linked into (the peak jobs and its sound memory)
dks/             the service file: `lib.rs` (the `service!` call), `exports.rs` (the C entry points and the two pool event slots, which reach the owner), and in the DN2 object
                 only (feature `sound-memory`) `sound.rs` (the file's sound memory), `board.rs` (the link port it runs on) and
                 `memory_pool.rs` (the pool over it), `dsp/page-receiver-dn2.s` (the page receiver), `gen_exports.rs` (generated)
tests/           host tests over `FakeCore`: `contract.rs` (the shared suite on every target; what it needs is in `fixture/mod.rs`), `window.rs` (the waveform from a module's call to
                 the columns, on both storages), `dsp.rs` (admit, claim, loaded, release, tick, the owner made in a dirty slot), `file.rs` (the service file's own code over the
                 cell), `support/store.rs` (a made-up SampleStore). The `dkc_*` imports are `runtime/core/test-support/stubs`. Unit tests sit beside the code in `src/*/tests.rs`.
```

On a device with a peer core the image has a SampleStore (`sdk/include/dk/host/sample_store.h`) and the service uses it as its backing: each module that opens a pool gets its own pool of the store's entries, named to the store by the module's consumer id (its owner). A request for index `i` becomes `reserve`, `write` chunks in order (stereo goes unfolded; the host folds it) and `publish` for (owner, `i`), through a store lease of the file: one call for each tick, except that a step in the write phase hands the store up to 32 chunks, each a full `chunk_frames` read across sector ends, and stops at the first one the host holds back. When several requests wait, the ones made in the latest owner tick go first (a module restoring its pool in `init` is served in index order; a file the user picks goes ahead of the rest); a replaced entry is cleared first and gets a new token, a cleared or released entry is cleared in the host, and `READY` is reported after the host confirmed publication. A store without room is `E_TOO_BIG`; a refused chunk is `E_FORMAT` at publish. The pool keeps one peak overview, of the sample loaded last. This does not change the SHARC path of the other devices or enable the peer transport in hardware images. Assigning the published sample to a machine and triggering it are separate from loading it.

What goes where:

- The owner holds all state as private fields. The file's cell (`DK_SVC_OWNER`) holds the one instance: `Provider::start_in` makes it in the file's `init`, in place (zero bytes plus the
  few non-zero starting values), because the track core is 35 kB. The exports and the event slots reach it with `DK_SVC_OWNER.with(...)`; with no owner they answer `E_CONTEXT`
  (a call) or drop the event.
- The pool calls `dk_sample_pool_add`, `_set`, `_clear`, `_status`, `_info` and `_path` do not enter the owner. They come from the MIDI task and the UI task, and the owner is busy exactly
  when the UI task is inside a tick or a window, so the guard would refuse them. They read and change the pool table (`table.rs`, the static `POOL_TABLE`, a `Shared` cell: sections with
  interrupts masked): per entry the status, the stored path with its 32-bit key, the info of a READY entry, and per client whether it is open. The results are final when the call returns
  (add: the index of the first free entry or of the entry that holds the path; set: 0 or an error; clear: 0, the entry is a hole), and the next `status` shows them. A call leaves a
  request; `Tracks::intake` takes the requests at the start of the tick (also before a loss of the storage) and applies them as `select` and `unbind`; `Tracks::mirror` publishes the status
  and info of each entry after the tick, a loss, a claim and a release, never over an entry with a request waiting. `dk_sample_pool_open`, `_peaks` and `_peaks_window` stay in the owner
  (UI task only). The table is not a field of `Samples` (it holds a reference to the static); a host test gives its own cell.
  Longest sections: `add` scans 16 entries by 32-bit key and compares the bytes of at most one stored path (one of 255 bytes at most, where keys are equal), then copies the path in (16 compares, one 255-byte compare, one 255-byte copy: bounded by that count
  of steps, about a thousand ColdFire cycles at most, a few microseconds; an estimate, not timed on the device). The old code held the mask over the byte compare of every entry of equal length (up to 16 x 255
  bytes). `publish` stores 32 entries (copied outside the section), `take_request` scans one entry for each client slot and copies one path.
- Named statics stay only where something reads them by symbol: `DKRT_SMP_RECORDS` and `DKRT_SMP_CONTROL` (the L2 addresses of the 16 records and 16 control sets of each client;
  read by the device tests of the shot machine). `Tracks::reserve` is the only writer; the logic reads the copies in `Writes`.
- `Ticker::tick` runs in the early phase only. The adapter's `dkpool_tick` is the part's pre-tick step (`Ticker::pre_tick`): the table's tick function runs it first, before the owner
  is entered. It fires the pool events, which reach the owner as typed events (`events.rs`, the `Reentry` part: `PoolEvent::Done`, `Lost` and `PeakDone`): with the owner idle
  `DK_SVC_OWNER.post` runs each at once, so the completions apply before the writes pump and the track step of the pass, as before the owner had a guard. `tests/dsp.rs` covers the order.
- A module goes down through `DspPart::release`: its tracks are unbound without closing them in the DSP, the pool references are released, its peak window is stopped and its client
  slot is free. A write already in flight ends by itself.
- A peak-window job holds no pointer into the owner. Its data (request, result, cursor) is a `PeakJob` cell of the static `DK_PEAK_JOBS` of the file (the owner gets it, with the end routine, at its start), and a phase word hands it
  between the UI task and the job task (`Idle`, `Posted`, `Running`, `Done`; the UI task touches it in `Idle` and `Done`, the job task in `Posted` and `Running`). The job's end
  (`peak_done`, UI task) keeps the status in the cell and posts a `PoolEvent::PeakDone` to the owner, which changes the window under its guard.
- Tests: logic of the tracks, the writes and the windows in unit tests next to the code; the part calls in `dsp.rs` over one owner per test (no lock); the shared suite in `contract.rs` (`service_contract!`).
  A test that needs the stock adapter gives the owner a `StockPool` (`pool::refusing()` and `..` struct update for the one function it watches);
  the memory pool's tests run over `FakeMemory` of the sound memory crate, which its contract test holds to the real one (`services/sound-memory/src/memory/tests.rs`).

Sound memory needs a flashed part in the image (`core/dsp-memory-port`): the DSP's boot window and port block, and the table that
states that road and its memory (`memory_port_info`). The fills read the card through `store_reader_info` (`core/store-reader`). Its design is [docs/design/dn2-sample-pool.md](../../docs/design/dn2-sample-pool.md).
A card read of a fill takes a buffer on a 16-byte border.
