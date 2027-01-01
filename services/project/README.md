# project service

A service of the digikit runtime that keeps the digikit data of one Elektron project in a `.dkp` file of the store (`projects/<number>-<name>.dkp`), reads it when a project becomes
current and writes it at the next successful stock save. The runtime's settings overlay makes module settings per project through it (`docs/design/digikit-project.md`).
It owns no record kind and takes six hooks on the stock project paths. The layout follows `services/shortcuts` (the template); this README lists the differences.

## The five answers

### Owns

The `.dkp` files of the store (`projects/<number>-<name>.dkp`, and `projects/archive/` for the copies of projects that left a slot and for files it cannot read), the image of the current
project, and the table of the runtime's settings overlay. It owns no record kind and no pool; the overlay and the files take memory from the core's arena only.

### Offers

`dk_project_current` and `dk_project_status` (the open project and its state bits), `dk_project_list`, `dk_project_get`, `dk_project_modules`,
`dk_project_settings` and `dk_project_read` (what the Project Manager shows), the record part calls `dk_project_part_register`, `dk_project_part_reserve` (the bytes kept free; it makes no call due), `bytes` and `splice` (one other service keeps opaque bytes of its own in the project: tag 3 and up, its version byte inside; `docs/design/digikit-project.md` section 9), and the settings overlay: the runtime's `dk_settings_get`, `put` and `remove` read and write the
current project's data first (`sdk/sdk.toml`, `surface.toml`).

### Save order

A project file that digikit cannot read and cannot move stays in `projects/`, and the project's digikit data is not saved. The Workbench app cannot download or delete it: move it out of the way with `mise run dk:store -- --port Digitakt mv projects/003-NAME.dkp NAME.old` (`ls projects` lists the files; `rm` deletes one).

A file of the card holds the project as it is when we freeze it, after the stock save: the edits made between the stock save and our freeze are in it (one UI pass normally, up to 30 s with a busy store), and no edit that stock refused (`docs/design/digikit-project.md` section 9, "Save order"). The hook at the save exit records only a successful save (D0.b nonzero). The hook reads the slot, the live stamp (the stamp the slot gets, finding 236 section 7) and the live project's name in that moment, and the first pass after it (`HookRecord::take`) puts them and the clock into a `SaveFact`, the one owner of those facts until the file is written, so nothing waits for the firmware's list, which refreshes seconds later, and no later load, retry or wait changes them. The firmware's records are no source of the name: after a menu rename the live mirror's record keeps the old name until the save writes it (finding 229). A save whose live project cannot be read writes nothing and shows the toast. Loads, saves, clears and pastes
queue in the one order they happened (`Events`; one pass queues load, save, clears, pastes): a save goes before a load that came after it, so the image it freezes is the saved project's. The record part is asked just before the save freezes (the save at the front of the queue, its project bound), never earlier. The write replaces the slot's file under the live stamp and removes the others of the same project in one job. A load takes the file whose slot and stamp both equal the slot's record; between two
files with that slot and stamp the higher write counter wins and the first the listing gave wins a tie. It never renames a file and never matches by name.

A load writes nothing. After it the project has a new live stamp that no file carries, and the slot's file keeps the old one until our write follows the stock save. **A power cut between the end of the stock save and the end of our write** (the gap; `PROJECT_SAVED`
carries `save_exit_to_file_ms` as its fifth argument, the time from the pass that took the fact to the end of the write job) **makes the next start ignore that project's digikit data**: the file stays on the card, stock's own data is whole, and the next save of the slot replaces the file. The same holds for the first save after New and after save-as.
The measured gap is in the design (section 9, "Save order").

What the queue does not guess: a queued save is replaced only by a newer save of the same slot; two saves of two slots both write, each with the live image as it is when its file is written (no load came between them, so it is one project); a save and a load of two slots in one pass write nothing for the save (reason 7, with the load's slot as status);
a full queue logs the event it drops (reason 10). A save the store refused for good, or whose clean-up failed, shows a toast, because a load after it replaces the unsaved project.

A write the store refuses leaves the files as they were, logs the status in `PROJECT_SAVED` and keeps the project dirty; nothing repeats until the next save (a busy store is asked after 100 ms, then every second, for 30 s). What a power cut can still lose is in the design (section 9, "Save order").

### Limits

128 slots (`store_name::SLOTS`); one image of 32 KiB (`dkp::AREA`, the one owner of the limit); 9 archive copies of one name and stamp; 6 queued loads and saves (a load after a load and a save after a save of the same slot are one); at most 9 file operations in one piece of work;
a busy store is asked again after 100 ms and then every second for 30 s (`FIRST_RETRY_MS`, `RETRY_MS`, `DEFER_MS`); the Project Manager keeps one summary, one page of 4 settings and a window of 4096 bytes of another
project's file; the carry of a reload is at most `CARRY_MAX` bytes of layout `CARRY_VERSION`. A record part may reserve (`dk_project_part_reserve`, any time) a minimum of the image for itself (the module list and the settings may not grow the image into it; a write that does not grow the image is never refused, and an image that holds more than the reserve leaves free loads whole); one part at a time, 65535 bytes at most. A save always writes a new write counter; everything else is safe to repeat.

### Firmware

Which project is open is one owner, `OpenProject` (`open_project.rs`): the pair of the slot and the live stamp the image belongs to. The setter's hook and the save exit's hook record (slot, live stamp) at their moment; the save entry's hook records the same at the start of a save, which is when the record part is asked; `compare` says what a recorded pair means (nothing, a load also of the open slot, New, a save of the live project into another or a first slot). A carry keeps the pair; a start without a carry reads the firmware's pair once, also when no slot is current.

Six hooks on the stock project paths (`ports/fw/project.toml`): the setter of the current slot, the start and the end of a save, the end of a clear of one
slot and of many, and the end of a paste. They only record into `HookRecord`. It reads the firmware's slot byte once at a live start, and the firmware's project records
(`ListingLayout`) with no lock. It writes no firmware state.

### Needs

The runtime's store and listing calls, the settings record (`record_get`), the live job for the modules of a project (`live_load`), the log, the toast and
the block clock. No other service.

## Files

```text
src/lib.rs              docs, `mod` lines and `pub use` only; it exports what `dks/` and the tests use
src/project.rs          `ProjectService<H>`: the one root. It holds the four parts and the host; `pass.rs` is the one UI pass and the order of its work, `provider.rs` the
                        `Provider`, `Ticker` and `State` impls, `manager.rs` the calls of the Project Manager, `carry.rs` the state over a reload, `host.rs` the `Host` trait
src/current_project/    `CurrentProject`: the open project's live image, its binding, its file and what is unsaved; `module_list.rs` and `module_set.rs` are the module list of the image
src/project_work/       `ProjectWork`: the hooks' record (`pending.rs`), the save as a fact (`save_fact.rs`), the loads and saves in order (`events.rs`), the queue, the listing (`scan.rs`), the plan (`plan.rs`), the tasks (`task.rs`), the busy clock, the write job
                        (`job.rs`, `writer.rs`, `buffer.rs`); `ProjectWork` itself is `project_work.rs`: one step of the work in a pass (`step.rs`, `listing.rs`, `run.rs`, `add.rs`), which says what happened (`outcome.rs`)
src/record_part.rs      `RecordPart`: the registered part of another service and the calls due to it (`installed` after an image became current, `before_freeze` just before a stock save freezes the image); `project/part.rs` is the calls of its exports; the window into the image is `dkp/part.rs` and the size rule `dkp/room.rs`
src/module_restore/     `ModuleRestore`: loading a project's modules live after a switch
src/live_watch.rs       `LiveWatch`: the end of each live job (the restore tries again after one that may have made room)
src/project_browser/    `ProjectBrowser`: the index of the slots that have a file, the peek cache, and the calls of the Project Manager (`list`, `get`, `modules`, `settings`, `read`)
src/carry.rs, carry/    the reader and the writer of the bytes a reload carries
src/env.rs, env/        what the service reaches outside itself: `Env` and `Files`, and the plain values they pass (`SlotRecord`, `ListRow`, module ids and paths, the live job)
src/listing_layout.rs   where the firmware's project listing keeps a slot record
src/dkp.rs, dkp/        the file format over the record codec, the RAM image and the project scope's get, put and remove
src/store_name.rs       the file names of the store from the stock project names, and `SLOTS`
src/bytes_equal.rs      byte slices are equal (a loop, not `memcmp`, on the ColdFire)
dks/                    the service file: `lib.rs` (the `service!` call), `hooks.rs` and `hooks.s` (the six hooks), `glue/` (`host.rs` the `DkHost` state, `env.rs` and `files.rs` its
                        `Env` and `Files` over the SDK, `scope.rs` the overlay table, `exports.rs`, `sdk_imports.rs`), `gen_exports.rs` (generated: never edit)
tests/                  `service/` (the service over fakes, by behaviour; `repeat.rs` runs each piece of work twice and cuts it after every step), `contract.rs` (the shared suite through
                        `provider_contract` on every device with a DSP), `state.rs` (start and stop over a `FakeCore`), `carry.rs` (the reload bytes), `file.rs` (the file's entries over
                        the owner cell; it compiles `dks/src/lib.rs` by path), `job.rs`, `host/` and `stubs/`; the device tests are `tests/project*.device.test.ts`
```

Differences from the shortcuts template:

- The owner is generic: `ProjectService<H: Host>`. `Host` is the `Env` plus what the file must give (`open`, `begin_pass`, `hook_record`, `job`, `overlay`, `publish`); the file's `DkHost` makes the SDK calls, a host
  test uses a fake. A neutral crate cannot make those calls, and `impl Provider for ProjectService<DkHost>` in the file would break the orphan rule.
- `start_in` fills the cell with zero bytes, then `open`s the host (a failure is the status of `init`) and sets the overlay (`dkc_settings_overlay_set`); `stop` sets it to null.
  Zero is the initial state of the owner and of `DkHost` (`tests/state.rs` drives a zeroed and a new owner through the same project change). No part but the lifecycle is adopted:
  `parts = []`. The pass is the `Tick` part of the owner (`ProjectService::pass`): it runs in the last service phase, after the files tick and before the settings tick, and publishes the state bits for `dk_project_status`.
- The statics that stay, each read by name or by an interrupt: `DKRT_PROJECT_PENDING` (`dks/src/hooks.rs`; written by `hooks.s`, taken by the tick) and `SCOPE` (`glue/scope.rs`; the
  table the runtime forwards the settings calls to). Nothing else is static.
- The write job is not in the owner. Its data (the writer's steps and the file buffer) is `DK_JOB`, a static of the file (`project_work/job.rs`, `StoreJob`), and the listing client's handle for
  the I/O task is a word beside it. The entries `io_step` (I/O task) and `io_done` (UI task) work on those two statics and never reach the owner. A phase word hands the data over:
  `Idle`, `Posted`, `Running`, `Done`; the UI task touches it only in `Idle` and `Done`, the I/O task only in `Posted` and `Running`, and each phase is one aligned word store.
  `ProjectService::pass` gets it from the host (`Host::job`). Everything else uses `with` and answers "no service" on `None` (`E_SET_NOKEY` for a get, `E_SET_OFF` for a put or remove, `E_NOT_FOUND` for `dk_project_current`).
- Nesting: every call into the owner runs under its busy state (`Owner::run`, see "re-entry" in `services/shortcuts/README.md`): the exports and the overlay table answer "no service"
  inside another call, the refusal is counted (`DK_SVC_OWNER.refused()`), and a second `&mut` is never formed. The tick is the only code that runs inside `with` for long, and
  nothing in it calls `dk_project_status`, `dk_project_current` or the overlay table synchronously: a module's settings change only queues a reload (`dkc_settings_changed`),
  which the runtime runs outside the tick. `tests/file.rs` pins the refusal. The service takes no events (no `Reentry` part).
- Re-entry and the I/O task are two cases: re-entry (a call that arrives while the owner is in a call) is refused by the busy state; the I/O task never needs the owner, because the
  state it works on is not in it. Every host write test drives the job cell with a real posted job (`tests/job.rs` pins the phases).
- The record part's calls run outside the owner's borrow: the owner only makes a call due (`take_part_call`), the file's tick (`glue/part.rs`, before the owner's pass) takes it, runs the callback as the registering service
  (`ModuleCallback`, so a service that left answers `E_NOT_FOUND` and is forgotten with its reserve), and tells the owner (`part_fired`). The project service has one record part. A save that is next in the queue, with its project bound, waits until the part has been called for that image, so its bytes are in the image
  before the save freezes it. The registration is not carried over a reload of this service: the part's service is a consumer and reloads with it, then registers again.
- `service-check` requires no `src/records.rs`: the service has no record kind, so it has no rule file and no `validate`.
