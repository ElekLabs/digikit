# digikit project: settings overlay, reload rule, service and `.dkp` format

Status: step 3, 4 and 6 built on `svc/project` (host proofs); the record part (section 9, "The record-part interface") and the save order (section 9, "Save order") are built in `services/project` on `lane/dkp-part`; the fx side that uses them (rows, defaults, hooks, `live.dkp`) is planned, nothing of it is built. Words and paths: [taxonomy](taxonomy.md). Store: [digikit-store](digikit-store.md). Hook sites: [finding 110](../findings/110-project-identity.md) section 4.

## 1. Modules stay unaware of projects

No module changes, no new module API, no project event. A module calls `dk_settings_open`, `dk_settings_get`, `dk_settings_put` and `dk_settings_remove` as before. While the `project` service is loaded the runtime puts a **project overlay** over the module's settings handle; without the service nothing changes.

The runtime offers a settings overlay: a layer over module-owned settings keys that one service provides (`runtime/core/src/rs/src/package/settings_overlay.rs`, called from the resident core's `settings::module_get`, `module_put` and `module_remove` and, for a write in the project scope, from `Settings`, `package/settings.rs`). The runtime knows nothing of projects; the project service is the overlay's only user. The reload of modules whose settings changed is as generic (`settings_reload.rs`). It touches module-owned keys only: the key of a module handle is always `<module id>/<key>`. The runtime's own keys (effect routes and sends, the selection, sticky numbers) are device scope: a service names their owner and scope in its `CoreApi` call, which goes through `Settings`, and the resident core writes its own through `settings::get` and `settings::put`; a module cannot name them. A project can also hold the keys of a reserved `~` owner (`~fx/route/<module id>`), which read the device's `fx/route/<module id>` when the project has none; the fx service writes the route (section 9). Send amounts have no project key: they will be saved per kit (part 2).

| Call | With the service loaded |
| --- | --- |
| `dk_settings_get` | The current project's value if its `.dkp` holds the key, else the settings record's value (`DK_E_SET_NOKEY` if neither). A project value that does not fit `cap` is `DK_E_SET_VALUE`. |
| `dk_settings_put` | Three steps in this order. First the record is asked whether it can take the change (key valid, value at most 1024 bytes, room after it replaces the key's entry, settings on); if not, its `DK_E_SET_KEY`, `DK_E_SET_VALUE`, `DK_E_SET_FULL` or `DK_E_SET_OFF` is the result and nothing is written. Then the current project's image takes the value (written to the `.dkp` at the next successful stock save); `DK_E_SET_OFF` from the service (no current project) means it has nothing to layer and counts as OK, every other negative answer is the result and the record stays as it was. Last the record takes the value (the last used one, so a new project starts from it); it cannot refuse for the reasons of step one. A module that gets an error reads back what it read before. |
| `dk_settings_remove` | The same order: the record is asked (key valid, settings on), then the key leaves the current project (`DK_E_SET_OFF` is OK, another negative answer is the result and the record keeps the key), then it leaves the record. |

- Key 1-47 printable bytes including `<id>/`, value at most 1024 bytes, as the record. A `put` of the value the project holds changes nothing and sets no dirty flag. No current project (slot -1 or 0x80): the service answers `get` with `DK_E_SET_NOKEY` and `put` and `remove` with `DK_E_SET_OFF`, which the overlay treats as "the record decides".
- A load without a save discards the project image's changes; the record keeps them.
- The service gives the runtime one table, `SettingsOverlay { version, get, put, remove }` (`dkrt_abi::service`), with `dkc_settings_overlay_set` in its `init`; the runtime holds one provider's table and drops it when the service's record goes away. The service knows owner-prefixed entries and nothing of modules.

### Reload rule

A project change (LOADED, an unload to no project, a clear of the current project) installs a new image. In the same step the service compares the old and the new image for every key of either (`BoundProject::install` in `current_project/project/install.rs`). What a module reads under a key is the image's value, else the record's value, else nothing. A module differs when any of its keys reads another value with the new image current, or reads a value in one image and none in the other. The service calls `dkc_settings_changed(owner)` once for each such module id. The runtime marks the module if it opened its settings (`dk_settings_open` in `init`) and is loaded, and reloads the marked modules one at a time with the E5 live job (`reload::dkrt_live(LIVE_RELOAD, path)` from `ReloadQueue::poll` in `settings_reload.rs`, once per UI pass). A change that names the module while its reload runs is kept and gets its own reload (a generation count per module). The module's `init` then reads the new values through the overlay. A module that waits holds no other back: each pass takes the first one that does not wait. While a SETTINGS page of a module is open no job is queued for it; it goes when the page is left. A reload refused because the transport plays waits until it stops (load on stop) and counts for no try; a paused or unreadable transport counts as playing. A reload the job refuses for another reason (an open upload, safe mode) or that fails is tried again after about a second, three times; then it is dropped (the module keeps running with its old values until the next restart). A module that did not open its settings, or is not loaded, is never marked.

A new project starts from the record, which holds the last used values (every put wrote through), so for the usual case, a project without a `.dkp`, nothing differs and nothing reloads.

## 2. Events

None for modules. The service writes `PROJECT_LOADED`, `PROJECT_SAVED` and `PROJECT_MODULE` to the runtime log (section 6); the runtime reloads the modules whose settings changed (section 1). `dk_project_current` and `dk_project_status` (section 3) are for the tool module `digikit/project-manager`; a module that only keeps settings calls neither.

## 3. The `project` service

`module.toml`, as `services/lfo/dks/module.toml:1-17,80-93`:

```toml
[module]
id = "core/services/project"
role = "service"
service = "project"
type = "raw"

[[hook]]
name = "cf.project.hook.slot_set"
entry = "project_hook_slot"
[[hook]]
name = "cf.project.hook.save_exit"
entry = "project_hook_save"
[[hook]]
name = "cf.project.hook.clear_one_exit"
entry = "project_hook_clear_one"
[[hook]]
name = "cf.project.hook.clear_many_exit"
entry = "project_hook_clear_many"
[[hook]]
name = "cf.project.hook.paste_exit"
entry = "project_hook_paste"
```

- Six hooks (`ports/fw/project.toml`, mode `replace` with `tail`, users `core/services/project`): the slot setter entry, the save's entry, and the exits of the save, of the project clear (single and multi-slot callbacks) and of the paste. The paste and the clears are jobs of the firmware's BgWorker thread that finish their card write and listing refresh inside the job, and the service tick (UI task) can run before the job ends; a hook at the entry could read the slot record before it is final (old name and stamp, or zeroed by the refresh), so a paste would find no source file and lose its digikit data. The three hooks therefore sit before the rts of their functions [V] (finding 110 section 5; that the jobs run on the BgWorker thread stays [D]). Both devices have the setter, the save exit and the two clears (same strict hash; setter DT2 `0x400c11ca`, DN2 `0x400bb7fa`; save exit `0x40043b1e` / `0x4004027e`; clear one exit `0x400a1368` / `0x4009b4de` (function + 0x4a); clear many exit `0x400a13e6` / `0x4009b55c` (function + 0x70)). The paste exit (function + 0x11c: DT2 `0x400f55aa`, DN2 1.12 `0x400f6f86`, DN2 1.11 `0x400f6dba`) is in a function with another strict hash on each device (the project size is an immediate), so it is found from the `jsr` at +0x16 of the paste job callback, whose strict hash is the same on both (`cf_call` rule with `offset`, below) [D]. No delete or format hook: a file that no longer belongs to its slot is archived at the next write to that slot (section 5). `cf.project.fn.mmcfs` (DT2 `0x4019dbda`, DN2 `0x4018e0a8`, the getter of the card file system singleton, found by strict hash) gives `MmcFs`; the service reads the slot record in it directly (`+0x10 + slot * 0x1c`: byte 0 nonzero when the slot exists, name at +8, stamp at +0x18) [V]. The `ProjectCache` singleton is a separate 0x20-byte object and holds no records.
  - `slot_set`: the setter, 6 bytes displaced, slot at SP+4 (finding 110 section 4, "Slot setter"). It records the slot and the live stamp of that moment (`*(*(*project_ptr + 0x10) + 8)`, `cf.project.value.project_ptr`; the setter is the last write of a load of the card). The save exit records the slot and the live stamp the same way.
  - `save_exit`: before the rts, inputs D0 and D3, keeps D2-D4/A2-A6 (finding 110 section 4, "Save exit").
- The routines are one `hooks.s` (the displaced bytes and the stacks are the same on both devices; port step 3 moves them). They store only to the service's static `Pending` (`project_work/pending.rs`: the setter's argument and a flag, the slot of a successful save and a flag, one bit per cleared slot and per pasted slot). `save_exit` records only when D0.b is nonzero and D3 is at most 127; `paste_exit` records the destination slot D6 only when D0.b is nonzero; the clear exits always record (a failed clear then archives a `.dkp` that is still needed, which is recoverable; the opposite is not). The clear-many exit re-reads the vector from the job at 0x38(SP). They save the registers and the flags they use (strict liveness proves none of them dead, except D1 and the flags at the setter).
- `service!` takes `tick = path` (the service has `tick = glue::tick`): the runtime calls it once per UI pass with the module context; `ModuleDef` has the `tick` field (`dkrt-svc-rt`).
- Tick, in order: (1) a job that ended; (2) the next piece of work, first the files of cleared and pasted slots, then the loads and saves in the order they happened (a save goes before a load that came after it, so the image it freezes is the saved project's; a load and a save of one slot in one record go load first; of two slots the save writes nothing, see section 9): `dk_files_list` of `projects/` with the slot's prefix, `dk_files_read` of the candidates (a load only while `dkc_live_op()` is 0: the read stage is shared with the loader), then the install (section 1: compare, name the modules whose settings changed, log LOADED); (3) a save freezes the image (16-byte aligned) at the first pass after the save's exit, with no wait for the firmware's list, and posts the write as `dk_io_post` jobs; (4) the retry timer, (5) the module restore (`ModuleRestore::tick`, section "Module list and restore").
- I/O step (`files` from `dk_files_open` in init, `files.h:1-3`): `dk_files_create(files, DK_FILES_STORE, path, used, NULL, DK_FILE_REPLACE)`, one `dk_files_write`, `dk_files_close`; for a rename `dk_files_delete` of the old name. The old file stays whole until close (`files.h:53-56`). The runtime gives a service file these calls as it gives them to a content module: the owner of its listing client (init scope only), I/O jobs and tick is its loader record, which follows the module records, and all of them end when the record is unloaded or its `init` fails.
- `DK_E_BUSY` or `DK_E_FILE_IN_USE`: return `DK_IO_MORE`, rerun after 1 ms (`files.h:64-66`); after 1000 reruns the step fails. The tick retries after 100 ms the first time, then every second. After 30 s: one `PROJECT_DEFERRED`, image stays dirty, the next save writes. `E_INUSE`, `E_NOSTORE`, `E_FULL`, `E_WRITE`, `E_HASH` end the attempt with no retry loop; `PROJECT_SAVED` carries the code.
- Exports for `digikit/project-manager` (`provided = true`, `service = "project"`, `absent = "missing"`, as `sdk/decl/imports/project.toml`): `i32 dk_project_current(u32 *slot, u8 name[16])` (`DK_E_NOT_FOUND` without project); `u32 dk_project_status(void)` (bit 0 file loaded, 1 dirty, 2 store deferred, 3 file ignored). Bit 2 is set when the store stayed busy for 30 s and the work gave up (a listing, a read or a write), and stays set until the next write succeeds; bit 3 is set while the bound project's own file was refused for a file reason (`PROJECT_IGNORED` reasons 1 to 4), not for reasons 5, 6 and 7 (a refused store, a skipped save and a dropped save are no file's reason). `i32 dk_project_list(u32 first_slot, void *out, u32 max)` (since 0.13.5) writes up to `max` `dk_project_entry` (19 bytes: slot, flags, name length, 16 name bytes; `<dk/platform/project.h>`) for the firmware's projects from `first_slot` upward and returns their count (empty slots skipped; the next page starts at the last slot + 1). Slot, name and the current flag come from the firmware's records (`Env::slot_record`, read twice), no I/O; flag bit 1 (has a `.dkp`) comes from the `DataIndex` (`engine/browse/data_index.rs`, 16 bytes): one listing of `projects/` after the start (`ScanFor::Index`: the queue starts it when nothing else waits; a refusal is asked again after 5 s on its own clock, no log), then kept by the work that changes files (a load sets it from the usable file, a save from the written file, a clear clears it, a paste sets it when a source was copied). Flag bit 2 means the first listing has not ended (bit 1 is not known yet). The bit tells that a file of the slot's number is in the store; only the current project's file is checked against its stamp. `i32 dk_project_get(u32 slot, void *out)` (since 0.13.5) writes a `dk_project_summary` (name, stamp, write counter, up to 8 modules with id, store hash, number of settings entries of the owner and a state): for the current project at once from the live image (0); for another slot the first call queues a read (`ScanFor::Peek`: the listing of the slot's files, the usable file as the loader picks it, one read of it; it waits for the idle stage and for `live_op`, and reads nothing else) and returns `DK_E_AGAIN`, as does every call until it ended; then 0, or `DK_E_NOT_FOUND` (no usable file, no firmware record). `PeekCache` keeps one summary, the last slot asked for; another slot replaces it and a load, save, clear or paste of the slot drops it. The module `state` is 1 when the module is loaded (`Env::loaded_module`, no I/O) and 0 otherwise: the card is not searched for the file or its hash (that read is the restore's, section "Module list and restore"). `i32 dk_project_settings(u32 slot, const u8 *module_id, u32 id_len, u32 version, u32 cursor, void *out, u32 max, u32 *next)` (since 0.13.5) writes the entries of that module's tag 2 section from entry `cursor` into `out` (`dk_project_setting`, 116 bytes: key without the owner prefix, full value length, first 64 value bytes) and returns their count; `*next` is the cursor of the next page, 0 after the last entry. `version` is the write counter of the project (`dk_project_get`): another counter returns `DK_E_CHANGED`. The current project answers from the live image; another slot is read like `dk_project_get` (`DK_E_AGAIN` until read), and the read keeps one page of up to 4 entries in the `PeekCache` (a request for another module or cursor reads again); `DK_E_NOT_FOUND` for no file or a module the project's module list does not hold.
- Overlay forwarding: see section 1. The service gives the runtime the `SettingsOverlay` table with `dkc_settings_overlay_set` in `init` and names modules whose settings changed with `dkc_settings_changed(owner)` (both in `dkrt_abi::core_imports`; `SVC_ABI` covers them). The runtime's names are generic: it offers a settings overlay and a reload of modules whose settings changed, and the project service is the only user. The runtime clears the table when the service record unloads, so no service `fini` is needed.
- Anchor for the paste: `cf_call` of `tools/patchkit/port_resolve.py` (`hash`, `ordinal`, `call` = bytes from the caller's entry to a `jsr (xxx).l` or `jsr d16(pc)`, `offset`, `len`): the code anchor on the function that call reaches. `offset` is added to the resolved callee (the paste exit is at +0x11c). It resolves DT2 1.17, DN2 1.12 and 1.11 without a per-device rule, and a later firmware whose callback keeps its hash.

### Lifecycle

The service is the owner `ProjectService` (`project.rs`). Its tick reads in three steps: take the hook records, finish a job that ended, advance the stage. Each part owns its state and does its own work:

| State | Owner | Meaning |
| --- | --- | --- |
| no project | `BoundProject` (`current_project/`), `Binding::None` | The scope is off: `get` is `E_SET_NOKEY`, `put` and `remove` are `E_SET_OFF`. The static is all zero, so it sits in `.bss`. |
| load failed | `BoundProject`, `Binding::LoadFailed { slot, retry_at }` | The store refused the load of `slot`, at the listing or at the read of the winner's file (a refusal that is no busy answer, or 30 s of busy). The scope is off as for no project, and the image is empty. The firmware stays on that slot and calls the setter no more, so a stock save into `slot` must not be taken for a save of an empty project: the queue skips that save (no write, no archive, the slot's files stay as they are), logs IGNORED with reason 6 and loads the slot again instead, so the slot's file is never archived or replaced from here. After such a save the firmware's stamp of the slot changed, so the load that follows reports a stamp mismatch (reason 4) and leaves the file in place (the mismatch rule); the data stays on the card. A load that failed is also tried again quietly every 30 s (`LOAD_RETRY_MS`) while the stage is idle and no live operation stages; a refusal of a slot that failed before is not logged or shown again. A setter call (any slot) or a save into the slot loads again; a setter call to another slot leaves the state until its load ends (`Bound`, or `LoadFailed` of that slot). |
| bound | `BoundProject`, `Binding::Bound(slot)` | A slot is current. It holds the live image, the source file, the change counter, `dirty` and `ignored`. It binds, unbinds (`leave` for the setter with -1 or 0x80), freezes the image for a write (`freeze_into`) and marks itself written. A plan changes it only through an `Effect`. A save into another slot takes the image with it: the slot has no file yet and the image counts as changed (`BoundView::adopted_for_save`, the one rule the planner reads and `apply` installs). |
| open project | `OpenProject` (`open_project.rs`) | The pair (slot, live stamp) the live image belongs to, whether the start still waits to read the firmware's pair, and the pair of the last save while its slot's record may lag behind it. One plain function (`compare`) says what a recorded pair means: the same pair is nothing; another stamp and a slot is a load (also of the open slot); another stamp and no slot is New (no project open); the same stamp and another slot, or a first one, is a save of the live project into that slot. The table is a unit test. |
| queued work | `WorkQueue` (`queue.rs`), `Events` (`events.rs`) | The loads and saves in the order they happened (six at most; a load after a load and a save after a save of the same slot are one; a full queue drops its oldest event and logs it), and one bit per cleared and per pasted slot. `next()` gives one `Work`: Clear, Paste, then the first event (Load, Leave or Save). A save never waits. |
| a save | `SaveFact` (`save_fact.rs`) | The pass that takes the hooks' record reads, once, the saved slot, the live mirror's record (name and the live stamp, which is the stamp the slot gets), and the clock. The fact travels through the queue, the scan, the plan and the task run unchanged, also through a busy store's retries, so a load that came after the save, a rename or a wait changes none of it, and `save_exit_to_file_ms` counts from this clock. The hook (assembler) writes only the slot; the pass is the first Rust that can read the mirror. When the same pass also takes a load of another slot, the mirror may already be the new project's: the save writes nothing and is logged (`SaveNoRecord`, the load's slot as status) [O: read the mirror in the hook to close it]. The scan keeps the fact itself, not copies of its fields. |
| listing | `Stage::Listing`, `SlotScan` (`scan.rs`) | The store folder is polled for the files of one slot. It ends in a `ScanResult`: the slot's files with their checks, and for a paste the source file. |
| loading, saving, clearing, pasting | `Stage::Running`, `TaskRun` (`task.rs`) | The pure planner (`plan.rs`) turned the scan result and a copy of the bound project's facts into a list of file operations (`Task`) and an `Effect`. The run does one task at a time (each prepares its own job) and logs SAVED at its end. |
| writer idle, posted, ended | `StoreWriter` (`writer.rs`), `JobPhase` | One job is posted at a time; the I/O task runs `io_step`, then `io_done` hands the status back. The writer only writes the file buffer. |
| file buffer | `FileBuffer` (`buffer.rs`) | The one buffer of `dkp::AREA` bytes: scratch for a probe, a load and an archive or copy read, and the bytes a job writes. The UI task lends it only while no job holds it (a debug assertion checks that). |
| busy, retry, deferred | `BusyClock` (`clock.rs`) | A busy store holds the tick for the retry time (1 s); after 30 s of busy store it logs one DEFERRED and gives up, and the image stays dirty. The deferred state ends with the next successful write. |
| module list, restore | `BoundProject` (the list in the image, `module_list.rs`), `LiveWatch` (`live_watch.rs`), `ModuleRestore` (`module_restore/`) | The list is tag 1 of the live image. `LiveWatch` owns the live job under watch. `ModuleRestore` owns the pending list, the entry it is at, its `Step` (`Next`, the zero state: the file of the entry is not found yet; `Queue`; `Running`; `Waiting { until }`), the serial of its last job and whether one more quiet pass is due. It starts nothing in the tick that sees a new project. See "Module list and restore". |

A scan that the store refuses at `list_start`, that fails half way (`ListPoll::Err`) or whose read of a file answers busy (a busy read is never "no file") with a busy status (`E_BUSY`, `E_FILE_IN_USE`) goes back to the queue and starts again after the retry time, for up to 30 s. One rule for every busy answer, of a listing, a read or a write: after 30 s the work gives up, and the deferral logs one DEFERRED event (slot, status, seconds), once until a write succeeds (`BusyClock`). The read of the winner's file at the bind is a second read after the listing's: its busy answer takes the same retry path, and any other refusal ends the load like a refused listing (`Applied::Refused`). Only `E_NOT_FOUND`, or a file that fails the checks or has another header than the listing saw (it changed or vanished between the two reads), binds the slot empty without an event. Any other status is an answer, not a deferral: it logs IGNORED with reason 5 (slot, 5, status), resets the busy time (`answered`) and ends the work. A load that ends either way leaves the project `LoadFailed` and warns (`Env::toast`, reason 5: `PROJECT DATA NOT READ`, once per failure, not per retry); a clear or a paste is dropped. A scan of a paste with no record of its slot is dropped.

Two rules of the tick: the DEFERRED slot argument is the slot of a save, and 0 for a run of other work (a refused scan names its own slot); and while the stage is idle the tick starts no work before the retry time of a piece of work that was put back, and it does not reset the busy time on the way, so the 30 s count runs over the retries.

Start: the stock setter is not called for a project that was already current when the service starts. Until a setter call or this read names the current project, each tick reads the firmware's pair (its slot byte (`cf.project.value.slot_byte`, the absolute operand of the setter's first instruction, anchor kind `cf_literal`; the address is checked on DT2 1.17, DN2 1.12 and 1.11 and Syntakt 1.42 [V], and the byte holds the last persisted slot [D], finding 110) with the live mirror's stamp) and, when the firmware's list holds the records of that slot and of the mirror, compares the pair with the one the image belongs to (`OpenProject::start_pair`, the same function as for a setter call; a stamp means nothing across a restart, so a carry keeps the pair of the image and a start without carry has none) and queues a load. The slot byte may hold no slot: the pair is then (no slot, live stamp), nothing is loaded, and the first save of that project is known as a save of the live project, not as a load. Every start without carry reads it, at boot as in a live bring-up (`ProjectService::import_state`); a carry that is taken keeps its own binding and its pair (a dropped carry logs and toasts as before). Where the port does not resolve `cf.project.value.slot_byte`, a live start that took no carry fails with `E_MISSING` (the loader reports a start failure and rolls back).

A record that lags: the firmware's record of a slot keeps the stamp of before a save until its listing is refreshed, seconds later. The save exit hook's pair is the newest fact about its slot, so a load of that slot takes the file with the save's stamp although the record does not show it yet (`OpenProject::load_stamp`). The pair is forgotten when the record shows the stamp, at a clear or a paste of the slot, and it is not carried.

Archive names: `projects/archive/<name>-<stamp>.dkp`. A paste copies name and stamp, so two files can archive to the same path. An archive file is never replaced: the task chooses its path once, when it first runs, and keeps it. The probe reads each candidate whole, like every read of the device: `E_NOT_FOUND` means free; a file that passes `dkp::check` and has the source's write counter and crc32 is the archive copy already (a cut after the copy was written, so only the source is removed); a busy answer means try again later, never "taken"; any other file (also one whose header matches and whose body is damaged: it must not stand for the source) or status is taken, and `-2` to `-9` follow in turn (`<name>-<stamp>-2.dkp`; one digit keeps the longest path at 48 bytes). With none free the file stays in its slot and is archived by a later write to that slot.

A save that archives the stale file of the current slot (the file that made the project `ignored`) clears `ignored`. `install` names a module once per project change; past 16 owners it looks at the earlier entries of the same pass.

### Module list and restore

The module list is tag 1 of the image (section 4): the content modules of the project. It is what the project remembers: only the user takes a module out of it, by unloading or unticking it, or by deleting its file. A module that is unticked and still loaded (it goes at the next restart) is loaded at a save, so the save lists it again. The runtime's module records hold them; a service file's record is never one (the records of `dkc_module_path` are the content modules, the provider records are another range).

- **Save.** When a save scan ends and the firmware's record of the slot is there, `CurrentProject::record_modules` (`current_project/module_list.rs`) builds the list with `ModuleSet::of_project`: the image's entries in their order, then the loaded modules that the image does not name (record order). An entry that is loaded takes the store hash of its file (`Env::store_hash`). An entry that is not loaded (refused, or never tried) keeps its old hash and stays, unless the user removed it (below) or its file is not on the card (`Env::find_module_file` answers `E_NOT_FOUND`; any other answer, and a live job that stages, keep it). `dkp::set_modules` writes a list that differs; a changed list marks the image dirty, so the save writes, and the same set gives the same bytes. With no entry, no loaded module and no data the save writes nothing. When not all fit (`MODULES_MAX`, the runtime's 64, or the room of the image) the loaded ones go first: each entry that is left out is one `PROJECT_MODULE` what 5 (status `E_SEL_COUNT`) and the toast `<NAME> NOT KEPT`. An image too full for the loaded modules alone keeps its old list.
- **Removal by the user.** An unload that happened (DIGIKIT > MODULES, a host's UNLOAD) and a row saved unticked in MODULES take the module's entry off the open project's list at once, in RAM: the runtime calls `SettingsOverlay::module_removed(path)` and the service drops the entry whose file name it is (`CurrentProject::forget_module`). The restore starts no entry that left the list, a stock save writes the list as it is, and another project, or the same one loaded again, brings its own. A removal that no save wrote is lost at a restart, like every unsaved change. A removal after a save froze the image is written by the next save.
- **Refused reload.** When a reload starts, the loaded modules are put into the list (`LiveWatch`, `live_watch.rs`, sees the job), so a module whose load is refused (a route move with no cell) is remembered even if no save saw it. A module that the runtime takes down without a job (a DSP part that fails) stays if a save had listed it.
- **Load.** `BoundProject` counts the installs of an image (`epoch`). `ModuleRestore::tick` (one line of the service tick) sees another count, replaces its pending list with the list of the image that is bound now (`ModuleSet::of_image`: none for a stock project, no project or a failed load) and starts nothing in that pass, so the restore never begins in the tick of the install. In the next passes it takes the entries in order, one at a time:
  1. A module that is loaded already (`Env::loaded_module` of a record has the id; no store read): nothing, next. A loaded module that the list does not name is never touched; the service has no unload call.
  2. The file: the id with `/` as `-` and `.dkm` (`ModuleId::file`), searched once per entry under `modules/` by `Env::find_module_file` (`dkc_store_find`, which reads the whole store table; the kind folder is not the service's business). The search reads the store, so it waits while a live job stages (`Env::live_op` is not 0: the staging buffer is shared with the loader). `E_NOT_FOUND` after the whole table: `PROJECT_MODULE` what 3, `Env::warn_module(Missing)`, next. `E_BUSY` (an upload holds the store): the same entry again in the next pass. Any other status (a read error): what 4 with the status, `warn_module(Refused)`, next; the module is not said to be missing. The path found stays in `ModuleRestore::file` for the entry's retries. The hash in the list is not compared: the file on the card loads.
  3. `Env::live_load(path)` (`dkc_live(LIVE_LOAD, path)`). `OK`: `Step::Running`, what 1. `E_BUSY` (another live job: the menu's, or the reload of changed settings) or `E_STATE` (an upload or a store write): the same load again in the next pass, no count. `E_CARD_BUSY` (the card is being written): asked again after `CARD_WAIT_MS` (1 s), at most `CARD_TRIES_MAX` (3) times for the entry, as `settings_reload.rs` counts other refusals; then it is a refusal. `E_RELOAD_PLAYING`: `Step::Waiting`, asked again after `PLAY_WAIT_MS` (1 s), until the transport stops, no count (the job reports it at its check step, the queue call may too). `E_LOADED`: next. Any other status: what 4 with the status, `warn_module(NoFit)` for a fit refusal (`E_NOMEM`, `E_TOO_BIG`, `E_POOL`, `E_PLAN_FIT`, `E_DSP_NOSPACE`), else `warn_module(Refused)`, next; no restart is offered.
  4. `Running`: `Env::live_job()` (`dkc_live_state`). A job that is queued or running is waited for. When it ended and the module is loaded: `Env::selection_add(path)` (`dkc_selection_add`), what 2 with the status of that call, next. When it ended with a refusal of a load: step 3 with that status. A state that is another job's (not a load) means the load is asked again.
- **Limits.** Two ids can map to one file name: `a-b/c` and `a/b-c` are both `a-b-c.dkm` in the card layout (`<author>-<name>.dkm`, taxonomy). The restore searches by file name and loads the first file in table order for either id, so the file that loads may belong to the other id: the entry then asks again, the runtime answers `E_LOADED`, and the entry ends with no warning while the module the list names stays unloaded. A `.dkp` that a newer upload replaces between the listing and the read binds the slot empty (the header the read sees differs from the listing's; the mismatch rule of section 5 applies), so the module list of that file is not restored.
- A project change replaces the list (also one that arrives while a load runs: that job goes on in the runtime and the next load waits for it with `E_BUSY`).
- **Coming back.** When a live job that the restore did not queue has ended and either ended well or took a module down (`JobEnd::changed_room`; a job whose end the next job hid counts too), the restore goes through the list once more after its own pass (`ModuleRestore::job_ended`): loaded entries are skipped, the others are tried again. This pass is quiet: a refusal or a missing file is a log line and no toast; a success is as before. The restore's own loads start no pass, so modules that never fit cannot loop. A job refused before it changed anything (a playing transport) starts none. There is no timer. The restore starts a load two passes after the job ended, so the menu's next job of an apply goes first. The restore starts no entry while any module change waits or runs (`CoreApi::module_changes_pending`): the reloads for changed settings, the route moves that wait for the stop and the gap between the jobs of one apply (`LIVE_MORE`) go first, so a restore never takes the send cell that a loaded effect is to leave or to get.
- **Selection.** The runtime's live load updates neither the selection nor the settings record. `digikit-menu` does: `apply` in `menu.c` calls `dkrt_selection_set` (and `dkrt_settings_flush` for the route changes) before it queues the jobs. A load of the service behaves the same: the module ends in the saved selection (`dkc_selection_add`, which writes the selection as `selection_set` does, no write when the path is in it, `E_SEL_COUNT` when all eight places are taken), so a restart keeps it. The service adds it after the load ended well, not before: a module the runtime refuses stays out of the selection (the menu saves first and offers a restart on a refusal; the service has no such offer). The live load takes a path of up to 63 bytes, the selection one of up to 55 (`SEL_PATH`) and eight places. A path that is too long is known when the load is queued: one `PROJECT_MODULE` what 5 (status `E_SEL_PATH`) and the warning `NotKept`, and the module loads live all the same. A full selection or an unreadable record is known only at `dkc_selection_add`: the same what 5 and warning after the load, with its status.
- **Warning.** `Env::warn_module` shows one toast (`dk_ui_toast`, upper case, at most 31 characters) with the module's own name (the id after the author, as the menu shows it): `MODULE MISSING: <NAME>`, `<NAME> DOES NOT FIT` (a fit refusal, the menu's wording) and `<NAME> NOT LOADED` (any other refusal, also a store that could not be searched) and `<NAME> NOT KEPT` (the module is loaded, but the selection cannot hold it: it is not loaded again at the next boot). `dk_ui_open` and `dk_ui_toast` are optional imports of `core/ui` (`requires` in `sdk/decl`, so the need is optional): `setup` opens the handle, and without `core/ui` the handle stays null and only `PROJECT_MODULE` carries the facts.

## 4. `.dkp` format

Big-endian, version 1, header 42 bytes.

| Offset | Size | Field |
| --- | --- | --- |
| 0 | 4 | magic `DKPJ` |
| 4 | 2 | version (1) |
| 6 | 2 | device id (`[digikit] id`) |
| 8 | 1 | slot (0-127) |
| 9 | 1 | name length (0-16) |
| 10 | 16 | name, zero padded, as read |
| 26 | 4 | stock save stamp (listing record +0x18) |
| 30 | 4 | write counter (1 for a new file, +1 per write) |
| 34 | 4 | `used`: 42 to 32768 (`dkp::AREA`; 16384 before 2026-12-31) |
| 38 | 4 | CRC-32 (zlib) over 0..38 and 42..`used` |

- Sections from 42: `u8 tag | u16 length | body`; unknown tags are skipped.
  - Tag 1, module list: `u8 id length | id | u32 hash` (store hash of the file, `files.h:26-30`).
  - Tag 2, module data: `u8 owner length | owner | entries`; entry `u8 key length | key | u16 value length | value`, key starts with `<owner>/` (`digikit-store.md` "Record").
  - Later: filter choices.
- Codec: `dkrt_sdk::settings` encode and decode take magic, header length and size limit as parameters; its vectors (`runtime/core/vectors/settings-vectors.json`) stay, with new `.dkp` vectors.
- Two 16-byte aligned images of `dkp::AREA` bytes in RAM: the live image and the write buffer, which holds the frozen copy while a job writes it. The create size is `used`; the store pads the tail sector (`files.h:61-62`).
- A scan finds for a slot no file, a readable one or an unreadable one: above `dkp::AREA`, damaged, another version or another device (`project_work/scan.rs`, `probe_file`). Any other read error says nothing about the file: the scan is tried again as for a busy store, then `PROJECT DATA NOT READ`.
- A write replaces a file only when it holds what the project loaded from it or wrote to it (write counter and crc32, `BoundView::seen`). Every other file at the target path (unreadable at the load, not listed by the scan, new since) goes to the archive first; if it cannot, nothing is written.
- An unreadable file is not used (`PROJECT_IGNORED`, one `PROJECT DATA IGNORED` at the load) and never written over. A save of data, a clear and a paste first move it to `projects/archive/<name>-unread.dkp` (`-2` to `-9` follow), named from its file name. A paste with no readable source copies an unreadable file of the same name unchanged.
- The store has no rename and reads a file whole, so a file above the buffer (or with damaged store data) cannot be moved or copied. Such a file, and any with no free archive name, stays: a save, a clear or a paste shows `PROJECT DATA NOT SAVED` and writes nothing. To move it by hand: [service README](../../services/project/README.md).

### Versions and migration

- The header carries the file's version (tags 1 and 2 follow it); a record part carries its own version byte.
- A newer digikit reads older versions and converts at the load, one small function for each step from n to n + 1.
- It writes the new form at the next save. A file from a newer version is never written over.

## 5. File naming

`projects/<number>-<name>.dkp`, the number `001`-`128` is the firmware slot plus one, the slot number the stock menus show (the firmware slot 0 to 127 stays in the header, the engine and the log events). A store path is 1-159 bytes of 0x20-0x7E (`digikit-store.md:74`); the longest file name is 33 bytes.

- Name and stamp come from the slot listing record (`MmcFs + 0x10 + slot*0x1c`, name +8, stamp +0x18), because the live name stores bytes >= 0x80 as 0 (plan "Firmware facts"). The tick runs after the stock save returns (open item 5).
- Stock table bytes stay: `A-Z`, `0-9`, `~!@#$%^&()_+-=`, space. `c5 c4 d6 dc df c6 d8 c7 d1`, 0x00 inside the name, `/` and any byte outside 0x20-0x7E become `_`. Trailing spaces and zeros are trimmed. An empty name gives `013-.dkp`.
- Stamp equal, name different (stock rename of a project that is not current): write under the new name with counter+1, then delete the old file. A rename of the current project keeps its stamp too (finding 229 measured it, correcting finding 110 section 4); the save of the bound project into its own slot treats the file it was loaded from or last written to as a superseded copy of the same project whatever its stamp: it is deleted with the write, not archived. After a cut two files can carry the slot's number: a load takes the one that passes the checks and has the record's stamp; with the same stamp the higher write counter wins and on a tie the first the listing gave wins, and the others of the slot with that stamp are removed. These removed files are superseded copies of the same project, not orphans.
- Stock New saves only the mirror slot 0x80 in `initializeNewProject`; the real slot is saved by the save wrapper, so the save exit hook sees the slot ([finding 110](../findings/110-project-identity.md) section 5). `0x40041c96` (DN2 `0x4003e38c`) is only a change notification, not a hook site.
- No orphan `.dkp` is deleted for good. A file that no longer belongs to its slot moves to `projects/archive/<name>-<stamp>.dkp` (stamp as 8 hex digits): (a) at a save into a slot whose existing file has another stamp (the slot was deleted, formatted or overwritten and a new project saved there): archive the old file, then write the new one; the one exception is the file the bound project came from or was last written to (`BoundView.file`) in a save into its own slot, which is a superseded copy and is deleted (the service never deletes a file it did not bind from); (b) at a stock clear (hook; clear keeps the stamp, so without the hook the cleared project would get the old modules back). The archive write uses the safe order of a rename: write the archive copy, then remove the old path.
- At a stock paste (hook) the service copies the source slot's `.dkp` to `<dest>-<name>.dkp` (paste copies stamp and name), so the copy keeps its digikit data. The paste exit hook sees only the destination, after the stock copy, card write and listing refresh are done: the source is the usable file of another slot whose name part is the destination's name and whose header stamp is the destination's stamp (the highest write counter if several; none: a file of that name that cannot be read, unchanged, else nothing). The copy's header carries the destination's slot, name and stamp and counter 1; the second name of the destination is removed with the other files; the destination's old files with another stamp are archived first. A stock move (cut and paste) gives the source the clear-like reset (archived) and the destination a copy.
- At a load with a stamp mismatch the file is ignored and left in place (no restore).
- Purpose of the archive: when the `.dkp` later holds the Elektron project content as well, project-manager can list `projects/archive/` and rebuild a project into a slot.
- Stamp different: ignore all files of the slot, leave them on the card. Save-as writes `<new number>-<name>.dkp`. A file is written only when the module list is not empty or a section exists; no `.dkp` means no digikit data. A save of a project whose data was all removed archives the slot's file (it would bring the data back at the next load).
- A save writes when the data changed or the header the file carries changed (stamp, name, slot): the stock load makes a new live stamp, the next stock save writes it into the slot, so a file must follow it even when no module put anything.
- Save-as and New project look alike to the hooks (the setter with a new slot, then the save of that slot). The setter's pair tells them apart: the live stamp changes at a load and at New and never at a save or a save-as (finding 236 section 7, finding 229), so the same stamp with another slot, or a first slot, is a save of the live project (nothing to load: the save takes the image), and another stamp is a load. A project in no slot (after New or a start) is bound to the slot as its first save starts, before the part's `before_freeze`, so the file holds what the parts keep for the live project; its module settings written while it had no slot went to the settings record (device scope) and stay there, as before. A rename keeps the stamp (finding 229 section 4). The one function is `compare` in `open_project.rs`; the table is its unit test.

## 6. Errors and log events

No new status code. Used: `DK_E_SET_*` (`sdk/decl/protocol/status.toml`), `DK_E_BUSY`, `DK_E_HOOK_STOCK` (-82, `sdk/decl/runtime.toml`: the service is refused before init).

New `[[log.kind]]` ids 48-51 (last id is 47, `sdk/decl/version.toml`):

| Name | Args | Emitted |
| --- | --- | --- |
| `PROJECT_LOADED` | slot, bytes, modules, counter | After the install, also for a slot without file (bytes 0). |
| `PROJECT_SAVED` | slot, bytes, counter, result, `save_exit_to_file_ms` | When the write step ends. The last argument is the time from the pass that took the save's record to this event. |
| `PROJECT_IGNORED` | slot, reason (1 CRC or format, 2 device, 3 version, 4 stamp, 5 store, 6 save skipped, 7 save dropped), status (reason 5 only) | When a file is not used, also `dk_project_status` bit 3 (reasons 1 to 4). Reason 6 is no file's reason either: a stock save into the slot whose load failed was skipped, and its load goes again. Reason 7 is no file's reason either: the save was dropped because the firmware's list had no live record at the save's exit (nothing is written, the slot's file stays the one that matches). Reason 5 is no file's reason: the store refused the slot's listing or read with a status that is no busy answer, so no bit. The toast (`Env::toast`) is `PROJECT DATA IGNORED` for reasons 1 to 4, once per load, and `PROJECT DATA NOT READ` for reason 5, once per failure; reason 6 shows none. |
| `PROJECT_DEFERRED` | slot, last status, seconds | Once after 30 s of busy store (a write, a listing or a read), and not again until a write succeeds (`dk_project_status` bit 2). |
| `PROJECT_MODULE` (63) | slot, what, status, index, id hash | One event per step of the restore of a listed module that is not loaded: `what` 1 the live load was queued, 2 it ended well (`status`: the result of adding the module to the saved selection), 3 the module is not on the card, 4 the load was refused or failed, or the store could not be searched (`status`: the refusal), 5 the module is loaded and cannot be kept in the saved selection (`status`: `E_SEL_PATH`, `E_SEL_COUNT` or the read error). `index` is the place in the list, `id hash` the FNV-1a (32 bits) of the module id (`name_hash` of the SDK). A module that is loaded already has no event. Device tests wait on what 2 for each module they listed. |

Device tests wait on LOADED and SAVED, not on fixed times.

## 7. Invariants and proofs

| Invariant | Proof |
| --- | --- |
| Service not selected: stock bytes at every site; module settings are the record alone. | Assembly: card without the service, no site written. Unit (runtime): overlay absent, record only. |
| No `.dkp`: no toast, write or delete; empty image. | Unit with fake store; device: no popup. |
| Stamp mismatch: one warning, files untouched. | Unit. |
| Hook refused at the byte check: no service, stock works. | Assembly with a changed site byte: `E_HOOK_STOCK`. |
| Hooks write only the service's `Pending` and call nothing. | Assembly: run routines over fake firmware memory and a recording fake core. |
| Write only after a successful save, never slot 0x80. | Unit: D0.b zero, slot 0x80. |
| A save never waits and loses no data. | Unit: busy fake store gives the deferred event; next save writes. |
| A save writes the slot, name, stamp and image of the project that was current at its exit, whatever loads after it. | Unit: `tests/service/save_race.rs` (a busy store holds the queue; the load of another project follows the save). |
| A save of one slot replaces a queued save of that slot only; a save whose image moved before a later save of another slot writes nothing and is logged; a save taken with a load of another slot is written from the image before the load, named by its slot's record; a full queue logs what it drops. | Unit: `tests/service/save_race.rs`. |
| A refused write leaves the files, tells the status and a toast, and repeats nothing. | Unit: `tests/service/write_failed.rs`, `rename.rs`. |
| A cut during the write keeps the old file. | Unit: abort mid-write; device: save during an upload ends with the file. |
| Load without save discards puts. | Unit. |
| Overlay: read precedence, write-through to record and project, remove, runtime keys stay device scope, no service means the record alone. | Unit in the runtime (`settings.rs`, `settings_overlay.rs`). |
| Only modules whose effective values differ are named; only loaded modules that opened their settings are reloaded. | Unit in the service (`tests/service.rs`) and the runtime (`settings_reload.rs`). |
| A module's data in the project outlives its unload and nothing else does. | The contract suite with `Fixture::survives` (`tests/contract.rs`). |

## 8. Open items

1. Does a stock rename keep the save stamp? **Answered**: yes, for the current project and for another one (finding 229). The service handles a name change with the same stamp (write the new name, remove the old file); no hook on the rename callback.
2. RAM, measured: packed `project.dks` 55264 bytes (DT2 and DN2 alike), bss 43262 bytes in the built object (`project.dko.json`: state 26544, the second image 16656, the hooks' record 48, 14 more; text 72588). Fallback 8 KiB files if that is too much.
3. Done: `dk_files_read` has `context = "ui"` (it already ignored the context; the tick reads).
4. Gone: modules get no event (decision: modules stay unaware of projects).
5. Done: no wait. The save is planned from the live mirror's record read at the pass that takes the save's exit (section 9 "Save order"), not from the slot's record, which stock refreshes seconds later (finding 236 section 7). Open: read the mirror in the hook itself (see the `SaveFact` row, section 3).
6. Firmware rows are in finding 110 section 5 (New, unload, delete, clear, format, load, paste, save-as). Still open: the DN2 paste and clear record reset (traced on DT2), stock move (no callers found), what triggers `loadProjectFromMemory` (`0x40043f74`), and whether format's later erase loops stay below the write guard `0x457FFF` (finding 59).
7. The paste exit (`cf_call` with `offset` 0x11c, section 3) is [V] with the clear exits: checked against image bytes on DT2 1.17, DN2 1.12 and DN2 1.11 (paste function `0x400f548e`, `0x400f6e6a`, `0x400f6c9e`); the displaced bytes are equal, and each image has one caller of the function. D0.b nonzero at the paste exit means the copy reached the card write; the write's own result is not returned. The hook routine is the same on all.
8. The reload of a module whose settings changed is proven on the host only (the rule, the queue). A device test drives it later (step 7).

## 9. Module fx data in the `.dkp` (knob values, send amounts and routes built in fx)

### The data model (decided by Em)

- There are two scopes: device and project. There is no kit scope and no pattern scope. The values for each kit are module data at project scope. The kit number is only a part of the data.
- The `.dkp` of a project holds three things: the modules in use; the module settings (`name = value`, saved by the module); and the fx knob values, one table for each fx module, with the values of each kit.
- The fx service saves the knob values for the module. A module author writes no code for it.
- The table is its own part of the file, not a module setting. A setting holds at most 1 KB, and a full table is about 2.3 KB. A module could also overwrite a table that has its own name.
- Machines are separate: Elektron saves the machine number and the knobs of the machine in its own project file.
- Later: the send amounts of an fx effect for each kit, in the same table ([Send amounts for each kit](#send-amounts-for-each-kit)); and the routes of fx for each project, as a setting that the fx service owns.

Example of what the `.dkp` holds for a project with one fx module (the values are made up; the bytes are in the format below):

```text
modules      core/services/fx, acme/echo
settings     acme/echo  mode = 2
fx table     acme/echo:1   defaults   p1 0x3200  mix 0x7f00
                           kit 5      p1 0x1234
                           kit 77     p1 0x0800  mix 0x4000
```

A kit that has no line holds the defaults.


Status: part 1 is built (`services/fx`, README "The knob values"); the interface and the save order belong to the project service. What changed from the design below: the interface is the four exports `dk_project_part_register` (once; it makes `installed` due), `_reserve` (the room kept free, changed without making anything due), `_bytes` and `_splice` (the window of `PartEdit` is `ProjectLink`/`ProjectWindow` in fx; one call asks for a whole entry, and a refusal can only come before anything changed); fx **hard-needs** the project service (a card with `fx.dks` and no `project.dks` refuses fx and names the project service; a reload of project reloads fx, which registers again); the key is the FNV-1a of `<module id>:<effect id>` with the effect id in decimal; the kit layout is the port anchors `cf.project.value.kit_base` and `kit_stride` with the device fact `[fx] kit_skew` (0 on DT2; 0x34 on DN2, where the reload's number is the start of the Sound objects; both checked against the live kit pointer, open point 4); the loader hook marks the kit in `DKRT_FXP_KITS` and the next pass does the rest. Measured claims below keep their marks.

### What a save writes, before and after

| | Before | After |
| --- | --- | --- |
| Kit (and project) file | 28 spare halfwords at `+0x60` of each kit's Fx record: 24 values and 3 effect IDs (hook `fx_array.save`) | The stock bytes only. The spare halfwords are not written; old ones stay (no reader, never cleared by us). |
| `.dkp` | Module list and module settings | Plus one record part of fx: for each effect identity its defaults and the kits that differ from them; plus the send amounts of each kit and the routes (part 2) |
| Device record | `fx/send/<id>`, `fx/route/<id>`, shared by all projects | Starting point only for a project that holds no value of its own |

User gains: a stock project or kit file is never touched by us; values follow the effect (swap it out and in, the values return); they survive a restart and power-on; sends and routes differ between projects. User loses: Save Kit and SysEx no longer carry module values (only the project does); a kit loaded from the library or another project gets defaults for the module effects; values in stock spare bytes of old files are not imported (clean break); the `.dkp` has a room limit.

### Two parts

**Part 1 (ours, from main, independent of plan 2b): the record part and the knob values.** Hooks `fx_array.save` and its assembler, port entry and device facts (`store_off`, `store_halfwords`, ID offsets) go. The init hook stays. The mark (`0x46a7`) goes. DT2 moves the 24th value from Fx[24] to Fx[70] (finding 236 section 1: `value_indices` 1 to 23 and 70); DN2 stays at 70 to 93. The loader hook `fx_array.load` is **kept with a new job** (a stock load in place: Reload kit, Reload pattern and the undo of a paste, below), not deleted.

**Part 2 (built): send amounts per kit, routes per project.** The send amounts go into fx's record part ([Send amounts for each kit](#send-amounts-for-each-kit)), not into settings, so there is no project key for them. A route is a setting ([Routes for each project](#routes-for-each-project)).

### Routes for each project

Status: built (agreed by Em 2026-12-27; `services/fx`: `placement.rs`, `route_change.rs`, `route_change/moves.rs`).

**Rules.**

- A pick in FX ROUTING writes the open project only: the project key `~fx/route/<module id>`. With `E_SET_NO_PROJECT` (the project was never saved, or there is no project service) it writes the device value `fx/route/<module id>`.
- A read takes the project's value, else the device's. So a project from before has no value and nothing changes for it. The device value is not written by a pick in a saved project: it stays as it was.
- After a project is installed, each loaded effect whose wanted route is not the one it runs on moves. A move is the reload of its module, the same one as after a pick. So the effect is silent for a moment.
- One move runs at a time. An effect that leaves a send cell goes before one that wants a cell, so two effects can swap the only cell. While the transport plays the move waits for the stop, as after a pick. A move that waits for the stop is the runtime's: it does not hold back the next one. The runtime waits for the stop, and for a SETTINGS page of the module to be left, however long that takes, and one waiting reload holds no other back (`settings_reload.rs`). An effect that wants the cell of such a move is looked at again when an effect is torn down.
- Another project installed meanwhile decides anew. No list of moves is kept: each step compares the settings with the rows.
- Each effect moves once for an install. A move that the runtime refuses (a menu of the module is open, for example) is told in a toast and not repeated; picking the wanted route moves it again. A move that the runtime holds is dropped only after three real failures, and fx is not told of that.
- An effect that wants a cell while all cells are held by effects that want them is moved too, and its load refuses it (`E_PLAN_FIT`, toast `NAME: NO ROUTE FREE`), as at a boot: it never runs on another route than the chosen one. It is then not loaded. The project keeps it in its module list with its knob values and send amounts, and the restore loads it again when there is room (section "Module list and restore").
- The list and the popup show the wanted route. The knob values and send amounts follow the rules below: a move is an unload and a load.

### Send amounts for each kit

Status: built (agreed by Em 2026-12-26; `services/fx`, README "The send amounts"). What the stock firmware does to the amounts: [finding 244](../findings/244-send-amounts-stock-paths.md).

**Before.** fx put one device-wide amount (setting `fx/send/<module id>`) into each kit that became live. It took each other change as a turn and wrote the setting.

**Rules.**

- A turn of a send knob changes the amount of the live kit only.
- The `.dkp` holds the amounts of all kits. They are in fx's record part.
- The Sound words in RAM are the truth. A save reads them.
- After a stock load or reload makes the amounts zero, fx puts amounts back ([Loads](#loads-and-clears)).
- fx does not write the device-wide setting. It only reads the setting as a start value.

**Format.** Each send effect has one more entry, in the entry format of the part (`services/fx/src/project_part/part_bytes.rs`). Its key is the FNV-1a of `<module id>:<effect id>:send`, so it is not the key of the knob entry. An older build keeps an entry that it does not know. The 16 amounts of a kit are the 8 words of the kit: word `w` holds track `2w` in its high byte and track `2w + 1` in its low byte. A kit that has no line holds the defaults of the entry.

The amounts in RAM belong to the send cell that holds them, not to the effect row. A cell keeps the amounts of its effect after the effect leaves (parked), as a row does with knob values. When another effect arrives in the cell, the parked amounts go into the part first. So an unload, a reload and a route change keep the amounts of all kits.

Until then fx treats the amounts of a parked effect as those of a placed one: loads, kit changes and saves change them in the same way. The kits in RAM are their truth, also in a project whose part cannot be written.

#### Loads and clears

**Clears.** A clear of a kit, a pattern or a track makes the amounts zero. Zero is then the kit's own amount. The undo is stock's and puts the amounts back in RAM. fx has no code for a clear or an undo.

**Loads.** What fx does depends on what stock did.

| Case | Stock operation | Amounts | Signal (finding 244) |
| --- | --- | --- | --- |
| a | Kit reload, temporary pattern reload | the kit's own saved amounts, from the part | the loader ran in place: the bit of the kit in `DKRT_FXP_KITS` |
| a | Project load | the same, at `installed` | the loader bits, then `installed` |
| b | Load preset, track sound reload | that track keeps the amount that it had | the sound loader's count `DKRT_FXP_NSOUND` moves |
| c | Load Kit from the +Drive, LOAD KIT TO PATTERN (the current pattern), SysEx kit load | no own amounts: the start value | the bit of the destination kit in `DKRT_FXP_FILE_KITS` |
| c | KIT MANAGER, LOAD TO EMPTY: the kits of the empty patterns | the start value | the bit of the kit in `DKRT_FXP_FILE_KITS` |

The hook `fxp_assign` is in the stock assignment of a kit object to the live kit, right after its copy (`cf.page.site.kit_assign.copied`, finding 244 "The assignment"). Its callers are the Kit Load jobs and the SysEx kit load; the loader's runs do not reach it (on DN2 the Load Kit list reads kit files with it). There the copy's destination is still its first argument on the stack, so the hook marks that kit in `DKRT_FXP_FILE_KITS`. A pattern change during the copy does not change which kit is marked. A scratch kit is not one of the project's kits and is not marked (on both devices the marked kit was the loaded one, and the scratch kit and the Load Kit list marked nothing: finding 244). The pass gives the marked kit the start value, whichever kit is live by then, and takes it as what a load still owes that kit. When only the sound loader's count moves, fx writes the live kit the amounts it had, after the count has been still for four UI passes. The job of LOAD TO EMPTY writes the kits of the other empty patterns with a plain copy; the hook `fxp_copy` on that copy (`cf.page.site.kit_load_empty.copy`) marks each kit after it, in the same set. **[O]** Import from another project and SysEx receive were not run.

What a load still owes a kit (the amounts it had, after four still passes) belongs to the kit it was noted for. fx writes it there when the live kit changes, before an effect arrives in a cell, and before a save.

#### Start value

fx does not use the current slot, so the project service gets no new export.

fx keeps one fact, what stock did last (`LastStockAct`): nothing, loaded or built. Each UI pass updates it: a kit bit in `DKRT_FXP_KITS` means loaded, a move of `DKRT_FXP_NINIT` means built, and both in one pass mean loaded. An existing project must never go silent or keep another project's amounts.

At `installed`:

- Built: fx writes nothing. The words in RAM are the truth. After CREATE NEW they are zero already. After a CLEAR of the current slot they are what they were.
- Loaded, or nothing (power-on: the stock decode is before the services attach): fx writes all kits. It takes the kit's line in the entry, else the defaults of the entry, else (no entry) the device-wide amount.

`installed` does not reset the fact, so a later `installed` with no stock act between has the same result.

The fact and not the waiting bits decides: a project load runs over many UI passes, and the passes take all kit bits before `installed` (finding 244, "A project load against the fx pass"). Those passes can put amounts of the old project's part into new kits; `installed` then writes all kits again. No save can take them in between: the project service asks for `before_freeze` only for the image of the project that is saved, so after `installed`, and fx refuses a save in a pass that saw loaded kits without `installed` (`FX_PART` reason 5).

A reload of fx needs no carried state. The old file writes the amounts and knob values of all kits into the part when it stops, and the new one finds nothing as the last act, so it writes back the same values.

Measured on both devices (finding 244): at CREATE NEW `fxp_init` runs once and the loader does not run. At a restart that boots a saved project, neither runs before `installed`, because the stock decode comes before the services attach. MANAGE PROJECTS > CLEAR of the current slot runs `fxp_init` once and no loader, and `installed` arrives, but the kits in RAM do not change.

Each save writes the entry of each send effect whose amounts a cell holds, placed or parked, also when no kit has a line. It writes the entries of the placed effects, knob values and amounts, before those of the parked ones. The defaults of the entry are, for each word, the value that most kits have; only a kit that differs gets a line. The save compares the words in RAM, so each choice of defaults gives the same amounts after a load: the choice only saves room. Without the entry, a new project would get the device-wide amounts after its first save and load.

**Edge cases.**

| Case | Result |
| --- | --- |
| A project that stock saved, or an older build saved, loaded with no entry | device-wide amounts |
| An effect added to a project that was saved without it, then loaded again | device-wide amounts |
| A new project, saved by this build | the save reads zero from RAM, and the entry keeps it |
| Power-on with a new project that was never saved | device-wide amounts: fx writes as after a load |
| A kit reload or a Load Kit, then CREATE NEW | zero: the last act is built |
| A clear of a kit, then a load of another project | the loaded project's amounts: the last act is loaded |
| CLEAR of the current slot | the amounts are unchanged in RAM; the next save writes them |
| A device with no `fx/send` setting | the device-wide amount is zero |
| A newer build saved the project, then an older build saves it | the entry stays as it was; the older build uses the device-wide amounts and can change the setting |
| Save as a second slot | the entry goes with the file |
| The part cannot take the entry | refusal; the part stays as it was; also at the last save of fx, with the same toast |
| A pattern change or a save right after a preset load | the kit of the load gets the track's amount first |
| Route to master, then a preset load or a Load Kit, then a save | the parked amounts follow the load as placed ones do |

**Owners.** `KitAmounts` (`sends/kit_amounts.rs`) is the only code that reads and writes the 16 amounts of a kit. `Sends` owns the live kit's amounts and the cells. `Kept` owns which effect's values each row or cell holds, and the arrive, install, reload and collect rules of both kinds. `PartPass` owns the pass over the project and `LastStockAct`. Stock copies carry the amounts in RAM (finding 244), so a save reads the RAM of each kit, as for the knob values.

**Room.** The worst case of one send effect is `22 + 128 x (2 + 16) = 2326` bytes (all 128 kits differ in all words), about 2.3 KB, the same as one knob entry. The reserve counts one more entry for each placed send effect. The largest placed data is `1 + 5 x 2326 = 11631` bytes on a DT2 (3 effects, 2 of them sends) and `1 + 4 x 2326 = 9305` bytes on a DN2 ([Room](#room-d)).

**Tests.**

| Level | What it proves |
| --- | --- |
| unit | the packing of the 16 amounts, the last stock act |
| integration (`services/fx/tests/send_amounts.rs`) | each case above over a fake of the project service: the amounts of each kit, the start values, unload and reload, the refusal, entries of other builds |
| device, one on each device | two kits with different amounts, save, restart, load: each kit has its own amounts |

### The record-part interface (the project service owns it; **built** as exports of the service, the Rust traits below are the planned fx side's view of them)

The project service already holds the image in RAM (the live image and the write buffer, 32 KiB each, section 8 item 2). **fx keeps no second copy of the data of absent effects: it reads and replaces its part in the live image.** Services are `no_std` without a heap, so there is no `Vec`: the interface hands out windows.

```rust
/// fx's part (tag 3) of the live image, as the project service lends it. The bytes are opaque to the service.
trait PartEdit {
    fn bytes(&self) -> &[u8];
    /// Replace `remove` bytes at `at` by a window of `insert` bytes (memmove inside the live image); fx fills the window in place.
    /// `Err(Full)` when the image cannot take it; nothing changes.
    fn splice(&mut self, at: usize, remove: usize, insert: usize) -> Result<&mut [u8], Full>;
}
trait RecordPart {
    /// At the first pass after a stock save, before anything waits, outside the project owner (fx may call back in): bring the part up to date with the kits.
    fn before_freeze(&mut self, part: &mut dyn PartEdit) -> Result<(), Full>;
    /// A project image was installed (load, restart, power-on once the service attaches, clear, new project). Idempotent.
    fn installed(&mut self, part: &dyn PartEdit);
}
```

- Memory: no bss for fx (the table of the first design is gone), no heap; stack of `before_freeze` is the entry being written (a few dozen bytes: the merge walks the part and the three placed rows, writes through the window). Cost in time: one memmove of at most the part (12 KiB) for each placed effect at a freeze.
- Unknown tag or version in the part is kept as it is and not touched.
- One room limit and one refusal (`Full`), passed through Settings unchanged. A refusal answers `E_SET_FULL`; the part's owner shows one toast; the part keeps its last bytes. Never silent, and no dropping at a save.
- Repeating `installed`, `before_freeze` or an arrival changes nothing.
- Order of one UI pass (`TICK_STEPS`): EARLY, FILES, LATE (a service's own work, fx), LAST (the project pass), then the modules' tick (MODULES, where the callbacks of a part run). A save recorded in the project pass of pass N holds the pass; the callback runs in MODULES of pass N and may only note the event; the part does its work in its LATE phase of pass N+1; the project pass of pass N+1 then freezes. So the freeze never comes before the part's own pass (test `a_save_holds_the_pass_until_the_call_is_taken`).
- `dk_project_part_register` makes `installed` due when a project is current (a reloaded service needs it); `dk_project_part_reserve` only changes the reserve and makes nothing due.

### Identity and entries

- **Key:** the full 32-bit FNV-1a of `<module id>:<effect id>` (finding 61 used 16 bits). A project holds at most 16 entries: the chance of a clash is below 4 in 10^8 for the whole project, against about 0.2% with 16 bits. The packer refuses two effects of one module with the same key; the effect loader refuses placing an effect whose key equals a placed row's (a visible load error, never shared values). One effect cannot sit in two rows: the runtime loads a module file once (`E_LOADED`), and two effects of one module have two keys.
- **Entry:** `u32 key | u8 known | u8 n | 8 x u16 defaults | n x (u8 kit | u8 mask | m x u16)`, big-endian; part = `u8 version (1) | entries` sorted by key (empty bytes: no values). Bit `i` of `mask` says that value `i` of the kit differs from the entry's default `i`; only those values follow, in bit order (`m` = the number of set bits, 1 to 8: a kit whose values all equal the defaults is not listed). Bit `i` of `known` (a byte, one for each of the 8 words) says that the entry knows word `i`: some version of the effect had it. Every `mask` is a subset of `known`; a part that breaks this is foreign.
- **A project keeps the defaults it was saved with.** Every placed effect gets an entry at a save, also with no kit listed (22 bytes), so a module update that changes the defaults changes no saved project; a parked effect that nobody turned gets none. The entry's defaults hold for the words it knows; a word the entry does not know (a knob that a module update added) gets the effect's own default, and the entry knows it from the next save on.
- **Words the effect lacks.** A module update can remove a knob. The identity says which words the effect has (its knobs and MIX, `has_word`, the one rule of `Knobs` too). A save writes the entry for the words the effect has now (`known` is exactly them): the saved value and default of a word the effect lost are forgotten at that save, and a knob that comes back starts at the effect's own default. A word that stays keeps its saved default. One splice writes the entry, so a save needs room for the difference only, and a refusal can come only before anything changed.

### What holds the values

- **RAM rows hold the values of the effect in the row, placed or parked** (Em's rule: values of an absent effect stay in the RAM row of its last place). fx keeps one identity for each row (6 bytes). The part holds every other effect and, at a freeze, the rows too.
  1. *Install*: for each row with a placed effect, its stored values (else defaults) into all 128 kits and the scratch kit 128 (never saved). A row without a placed effect forgets its values (they belonged to the earlier project). The part is read once for the install.
  2. *Arrival in a row*: same identity as the row's: keep the RAM values. Another identity: first fold the row's values into the part under the old identity, then the stored values of the arriving identity (else defaults) into all kits. A row that holds the arriving identity too (parked) is folded and cleared in the same way, so an effect holds one row. Two placed rows with one key do not occur: the loader refuses the second. Fold fails with `Full` (absent allowance below): the values are dropped from RAM, and the arrival returns the effects that were not kept. **The caller must show the toast `FX DATA NOT KEPT: <NAME>` for each of them, at that moment, never at a save.** **The last saved `.dkp` still holds that effect's entry until the next save replaces the part**, so loading the project again (or a restart before the next save) brings the saved values back; only the edits made since that save are lost.
  3. *Before freeze*: every row's values (placed or parked) are written into the part by identity, placed rows first, at the first tick pass after a successful save exit, with no wait for the listing (see B). Every effect is handled: an entry is written whole or left as it was, and the result names the effects that were not kept (`Full`); the part is saved with what fits. **The caller must show `FX DATA NOT KEPT: <NAME>` for each effect named and log it (`FX_PART`), once for each row until its state changes: a save that finds the same refusal again says nothing.** A part that is foreign (another version, or malformed) is reported once as `Foreign` and never changed.
  4. *The service goes* (a reload of fx, or of project, which takes fx down first): the values of every row go into the part first, so the next start finds them (`Provider::stop`). An event of the project service that comes while the kits cannot be reached stays noted for the next pass that can work it off.
  5. *Install* reports a foreign part too (`Foreign`), and the kits get the defaults. **The caller must tell the user at the load (`PROJECT DATA IGNORED`).**
- **Clear, copy, paste with the effect absent** follow the RAM row: a cleared kit stays cleared (init hook), a copied kit carries the parked values (a kit copy is a `memcpy` of the whole kit, finding 121 section 5). Only effects that are not in any row (second and later absent ones) are by kit index in the part: for them clear and copy while absent do not follow (accepted limit: rare, the effect is not on the card, and the part cannot see kit operations).
- **Stock loads a kit in place: Reload kit, Reload pattern and the undo of a paste** (finding 236 section 8, measured on both devices). A paste copies the whole kit (`memcpy`), our values included, as a kit copy does: the destination follows the copy, and the next save stores that. **Undo is not a copy back**: stock reads the kit's record from the temporary slot file on the card (the routine of Reload kit, `0x40044536`; the same card read and the stock loader, DT2 `0x400daf54`, DN2 `0x400dcef0`) and runs the loader in place. The loader writes stock's own fields and never ours, so ours keep the pasted values unless the hook gives them back. The record is not made at the paste and it holds none of our values (nothing writes them any more): the spare halfwords are not a source.
  - **Rule (owner: fx, one hook, no device name).** When the stock loader runs in place on project kit `k`, the module values of `k` return to the **saved image**: the live part's entry for each row's identity (kit `k`'s bits, else the entry's defaults). `k` comes from the array address (kit base and stride, open point 4); an array outside the project (a fresh kit of Load Kit, a local kit, kit 128) is left to the init hook. One rule serves Reload kit, Reload pattern and the undo of a paste, because stock uses one routine for all three.
  - **How.** The hook `fx_array.load` (`fxp_load`; before part 1 it copied the spare halfwords) shrinks to: compute `k`, set bit `k` in a 129-bit set (17 bytes of bss, owner `KitsLoaded` in fx), `jmp` to the stock exit. The next UI pass of fx gives each marked kit its values and clears the set, before `before_freeze` in the same pass. The hook does not touch the project image: it runs on stock's thread inside the loader, and the part window belongs to the project owner's pass. For a few milliseconds the kit holds the pasted values; nothing reads them in that time (the DSP gets stock's indices 25..69 only).
  - **Why not the stock-field-style copy of the kit's own values at the paste (b)** (48 bytes, set aside at the paste, put back when stock's fields are back): stock does not return to the state before the paste (it returns to the state of the last temporary save, so a stock edit made since is lost; the poked `0x1357` of the run did not come back), so the copy would give back values stock itself drops, and it needs a hook at the paste site that does not exist today. Matching "stock's fields are back to what they were" has no fixed point to compare with.
  - **Why the saved image and not the live RAM values (a)** is the same as asking for the state stock restores: stock's own fields return to a saved state (the temporary file: written at boot, at a load and at New), ours to the saved image (the load, then each save). Edits made since the last save are lost for both, by the same stock action. The two states can differ only when the user saved after the load: stock's fields then return to the load-time state and ours to the last saved one; both are valid sounds and the next save stores the pair. How often it matters: it needs an edit and a paste and an undo (or Reload kit) without a save in between; the loss is those edits, which Reload kit and the undo discard on purpose.
  - **Never in a stock file.** The saver (`0x400daf98` and its caller, the kit saver) runs unchanged: no save hook, nothing writes our halfwords to the record (spare bytes keep what the buffer held). The loader hook only writes the RAM array, and only our indices (DT2 1 to 23 and 70, DN2 70 to 93). A paste, an undo and a Reload kit therefore never put a value into a kit or project file.
  - **Cost.** Memory: 17 bytes of bss, no copy of any value. Hooks: `fx_array.load` stays (about 12 instructions instead of about 100), `fx_array.save` goes, `fx_array.init` stays. Time: one pass over at most the marked kits. At a project decode (load, power-on) all 129 bits are set; the install at `LOADED` writes all kits again, so the pass over them is harmless and the set is cleared by the install.
  - **What stays wrong.** (1) Module values edited since the last save are lost at the undo and at Reload kit, as stock's own knobs are. (2) The undo of a paste returns the kit's stock fields to the load-time state (stock's own behaviour **[O]**: not measured with a real edit). (3) A paste of a pattern with its kit copies our values with it: the right result, and undo does not bring back a value the kit never had in the saved image. (4) The import of a kit into a project kit (`0x400e1528`) restores that kit's saved values, not the imported kit's: stock's own file holds none of ours. (5) A kit with no saved values for a row's effect gets the entry's defaults.
- **Reload kit** is the second user of the same hook and rule (above). The order at a project decode: the hook marks the kits the decode loads, the install at `LOADED` writes all 128 kits and clears the set; an import of a container into a project kit marks that kit.

### Unsaved edits at power-off

Facts (finding 236 section 6): stock keeps unsaved edits across power-off: `Project::updateMirror` (`0x400435a0`, vtable slot 17) posts a BgWorker job `FUN_40041b1c` on each project data change that serialises the changed parts (mask from `ProjectDataChangeInfo`) with `0x400df66c` into the arena container `0x4099d698`; the arena is written to the boot record sectors `0x40000`/`0x48000` only by the power-fail path (`0x400efe74`); boot decodes it (`0x400c0d90`). Edits are in RAM only until power-fail: no card write per edit, no UI stall (BgWorker). The mirror slot `0x80` file on the card (sector `0x50000`) is written by `saveProjectToMmc(tempProject)` at boot and at project reload, not per edit. Today's `fx_array.save` hook rides these serialisations, so module fx values survive power-off with the stock edits. With the values only in the `.dkp`, after a power cycle with unsaved edits stock knobs come back but module fx values and module settings go back to the last real save (and a module setting written since then survives only as the device's "last used" record value for keys the project does not hold). Stamp: edits do not change the stock stamp, so the `.dkp` still loads (no mismatch).

Evaluate (A): a **separate working file** `projects/live.dkp` (never a slot's file, so a 0x80 save never touches a slot's `.dkp`; New saves only 0x80). Header: the mirror's stamp and the source slot. Written by the service itself, debounced, because stock gives no write moment: at most one write 5 s after the last change and at most one per 30 s, only while the image or the fx values changed (fx raises a change counter in its tick). Read only at the start when the power-on project is the mirror (the slot byte names a slot whose stamp equals the live file's stamp and the working file's source slot and stamp match); a real save of a slot deletes it; never copied into a slot except by a real save. Covers module settings too. Cost: at most 2 writes per minute of 1 to 32 KiB while editing, none idle (card writes: one `dk_files_create` job each, the existing writer; no UI stall, jobs run on the I/O task); the rules that change: "write only after a successful save, never slot 0x80" gains the one exception `live.dkp` (it is not a slot file), the load rule gains "the working file wins when it matches the power-on state", the invariants in section 7 gain "a working file never replaces a slot file". The values are up to 30 s older than the stock arena (stock serialises at once). **Decision: `live.dkp` is a second step, built after the record part. Until it exists, unsaved fx edits are lost at power-off (the manual says so: module fx values and module settings are saved with Save only), and the stock knobs of the same edits survive through the arena.** [O] the arena's job rate and duration are not measured.

### Save order: a file holds the project as it is at our freeze (B)

Withdrawn: "write the new file first". Under a stamp the slot already has (a repeated save keeps the stamp, finding 236 section 7), a file written before the stock save matches the record exactly, and holds edits the user has not saved at all: a refused or
failed save, a power-off or a reload of the project would bring them back. Withdrawn earlier: "use an older `.dkp` when slot and name match" (finding 229: it can hand one project another project's data). **A `.dkp` is used only when its slot and its
stamp both equal the slot's record exactly** (two slots can hold one stamp after a save-as, finding 236 section 7).

**Rules** (**built**; checked against the measured facts: the live stamp equals the stamp the slot gets, G5; the stamp changes only at New and at a load).

1. **A save is a fact of its exit; a slot's file holds the project as it is when we freeze it.** That is the stock save plus every edit made between the stock save and our freeze: one UI pass normally, and up to 30 s when a busy store holds the queue. The file never holds an edit made before the stock save and refused by it, and never one of another project. It is written after a successful stock save and never before, never at a tick, never at the entry of the save. The hook at the exit records the slot, and the live project's stamp and name (`data + 8` and `data + 0xc`, `data = *(*project_ptr + 0x10)`), in `Pending`; the first UI pass after it takes them and the clock once (`SaveFact`) and starts the write, **with no wait for the listing**. Success is the exit's result: `ports/fw/project.toml` documents the save exit (DT2 `0x40043b1e`, DN2 `0x4004027e`) as D0.b nonzero when the card write succeeded and D3 = the slot, and the hook
   already reads both (D3 = `0x80` is the mirror save and is skipped). The record's stamp is not used as the test (a repeated save keeps the stamp). A failed or refused save writes nothing, so there is nothing to undo. The fact owns the slot, name, stamp and clock until the file is written, however long the queue
   or a busy store holds it; a later load changes the live mirror but not the fact.
   **The image is the saved project's.** Loads, saves, clears and pastes run in the one order they happened (`Events`), and the work in hand (a retry of a busy store) ends first. The hooks' record of one pass has no order between its kinds, so a pass queues its events as: load, save, clears (lowest slot first), pastes. That order never loses or mixes data: a clear after a save archives the file the save wrote (it never leaves a file for a cleared slot), a paste after a save copies what the save wrote, and a paste after a clear of the same slot leaves the copy. A save goes before a load that came after it: the load's install replaces the live image only in its own piece of work, which starts after the save's run ended, and the
   save freezes the image in its first task, so the load cannot replace the image before it is frozen. **The part is asked at the save's start.** A second hook, at the entry of the stock save (`cf.project.hook.save_entry`, slots 0 to 127, never the mirror's own save), records the slot and the live stamp. In the first pass that sees it `before_freeze` is made due, as soon as the image is the project of that stamp (a load recorded before the save has run first): stock is writing its own kits from RAM then, so nothing can have replaced them. The exit stays the fact that writes. A save the part was not asked for (the entry was not seen) is written with the part's bytes of before it: `PROJECT_IGNORED` reason 14 and the toast `FX DATA NOT SAVED`. `OpenProject` holds the pair of the project whose data the image holds beside the pair last recorded; it follows only where the image changes (install, adoption, the empty image of a start in no slot). A start waits, and the live record is read again each pass, while that record lags. So the file holds the values as they were at the start of the save; an edit during the save is in the next one. A second save that starts while the first waits for a busy store asks again, and the first file gets the values of the second. A save that fails writes nothing; the image then holds values the file does not, and is marked changed. If no pass ran during the whole save and stock then loaded another project, fx takes no values: the part keeps what it had, `FX_PART` reason 5 and the toast `FX DATA NOT SAVED`. A load and a save of one slot in one record go load first (the New project, or a save-as that the live stamp tells apart, section 5). Known limit: the service keeps the stamp of the last save only, so after a save and a save-as within the seconds that the first slot's record lags, a load of that first slot finds its file refused. A save into the slot whose load failed is skipped and that load goes again (section 3, "load failed"): there is no image to write.
   **What the queue does not guess.** (a) A queued save is replaced only by a newer save of the same slot. A save and a save-as of two slots both write; they are written from the one live image: no load came between them, so both are saves of the same live project, and each file gets the image as it is when its write starts (as a late freeze does). (b) The queue holds six events (saves, loads, clears and pastes); when it is full the oldest is dropped and logged (reason 10); a dropped save also shows the toast. (c) A load and a save in one record: each carries its own pair (the hooks read the live stamp at their moment), so the order does not matter for whose data it is: the save goes first when its stamp is the one of the image before the load (it freezes the old project's image), else after it (a New project's first save). The name comes from the live project at the save's exit, never from a firmware record: after a menu rename the live mirror's record keeps the old name until the next save writes it (finding 229). A save whose live project cannot be read, or one of a project that was loaded and left between two passes, writes nothing, is logged (reason 7) and the toast is shown. Two loads or two saves in one pass: the record holds one of each kind and the last one wins; a save is never written with another project's data. A save that is dropped (reasons 6, 7 and 10) shows the one toast ("PROJECT DATA NOT SAVED") from the one place that logs it.
2. **A write replaces; it does not append.** `dk_files_create(.., DK_FILE_REPLACE)` writes the data to a new extent and names it with one commit (header B, then header A, `docs/design/digikit-store.md` "Commits and power cuts"): a cut at any point leaves the old file
   whole or the new one whole, never a mix, and a cut before the commit leaves an unnamed gap that the next boot frees. This holds when the writer does not use `DK_FILE_DEFER` (a deferred file is named up to 1 s later, from RAM only) **[O: check the project writer]**.
3. **A load writes nothing.** A load gives the project a new live stamp `L'`; the slot's record still holds the old stamp `T`, and the slot's file carries `T`, until stock saves the slot. From the exit of that stock save, when the record holds `L'`, until our write is committed, the slot has no file whose stamp equals its record. **A power cut in this gap
   makes the next start ignore the project's digikit data** (the file is left as it is; stock's own project data is whole; module values and settings go back to the device's last used values), as for New. Without a second file nothing else is written at a load. The gap is the measurement below; it starts no later than the first pass after the exit.
4. **Between two files of one slot and stamp the higher write counter wins; on a tie the one the listing gave first.** A real save writes the highest counter of the slot's files plus one. Two such files exist only after a cut between our write and its clean-up.
5. **A second save keeps the stamp.** The existing file still matches until the replace (rule 2) names the new one: no gap.
6. **First save after a load, after New and after save-as** (and a save into a slot that held another project): the slot has no file for the stamp, so the gap of rule 3, the time between the stock save and our commit, is open (the first, third and fourth rows of the table).
7. **Clean-up.** The write removes the slot's other files of the same bound project in the same job (the superseded `T` file, an older name), as section 5 says: removed, not archived. Files of other stamps that are not the bound project's keep the archive rule of section 5. A removal that fails leaves the new file and the old ones,
   the project unsaved, and the next save writes again and removes them.
8. **A load takes the file whose slot and stamp both equal the record** (rule 4 for two). **Failures:** a write that the store refuses (full card, foreign, any status but busy) ends the attempt: the files stay as they were, `PROJECT_SAVED` carries the status, the project stays dirty (`dk_project_status` bit 1), nothing is repeated until the next save; a busy store is asked after 100 ms, then every second, and gives up after 30 s with one `PROJECT_DEFERRED`.
   The user is told: a save the store refused at the listing or at the write, or whose clean-up failed, shows the toast of a store failure once, because a load after it replaces the unsaved project.
9. **The working file `live.dkp`** (section "Unsaved edits at power-off", **planned**) is the only file that holds unsaved edits. It is never a slot's file and never matches a record.

**What the user gets after the restart** (stock slot content and module values; `C0` the content of the file loaded, `C1` and `C2` the contents of the next saves, `S0`, `S1`, `S2` the stock content of the slot). A cut inside the stock write is stock's own risk (a torn slot); the row says
what we add. "Unsaved" edits of stock's knobs come back from stock's own arena (section "Unsaved edits at power-off"); module values do not.

| State | Cut before the stock save has ended | Cut after the stock save, before our write | Cut after our write (clean-up not done) | Failed or refused stock save | Reload project |
| --- | --- | --- | --- | --- | --- |
| Loaded, edits unsaved. Card: `S0`, file `T`/`C0` (a load writes nothing) | `S0` + `C0`; module edits lost | **`S1` + no digikit data: the device values** (the record holds `L'`, the file `T`: ignored, left on the card; the gap of rule 3) | `S1` + `C1` | `S0` + `C0` on the card; RAM keeps the edits | `S0` + `C0` (the file whose stamp equals the record) |
| Saved again (the stamp is unchanged). Card: `S1`, file `L'`/`C1` | `S1` + `C1` | `S2` + `C1`: stock newer than the module values by one save | `S2` + `C2` | `S1` + `C1` (nothing written) | `S1` + `C1` |
| New, first save. Card: no file for the slot | slot as stock left it, no file | **`S1` + no file: the device values** (the gap of rule 3, the measurement below) | `S1` + `C1` | no file, no slot | not a load |
| Save-as to another slot `S'` (the stamp stays). Card: `S`, file `L'`/`C1`; `S'` has no file for `L'` | `S` + `C1`; `S'` as stock left it | `S` + `C1` untouched; **`S'` + no file** (as New) | `S'` + `C2`; `S` + `C1` | nothing written; `S` untouched | `S` + `C1` |

A cut during our write is the "before" or the "after" column (rule 2). A cut between the write and the clean-up leaves two files: rule 4. A cut after the stock save and before our write loses the digikit data of the first save after a load, after New and after save-as (rule 3); the file stays on the card and the next save of the slot replaces it.

**Cost.** None extra: a load writes nothing, a save writes one file and removes the files it replaces, as before. Memory: none.

**Measurement: `save_exit_to_file_ms`** (built, measured on the emulator, `dk:dev`, DSP mode `link`). The time from the pass that took the save-exit hook's record (the fact's clock) to the end of our commit, in the last field of `PROJECT_SAVED`; on a real device the
same number is the fifth argument of `PROJECT_SAVED` in the debug module's log (`tools/device/dklog_kinds.py`, kind 60, fields slot, bytes, counter, result, ms). **What it leaves out:** the time from the stock save's exit to the first pass after it, at most one pass of the service's tick (the emulated values move in steps of about 32 ms, which
is the tick), and everything before the exit (the screen's "saved" message is drawn by stock before the exit returns to the main loop, so the exit is the earlier moment; the gap starts there). Add one tick to the numbers below for the worst case.
**How far the emulator can be trusted:** its card has no real timing (a write is as fast as the job steps run), so its numbers give the number of passes the work needs, and not the time a real card takes; the real card adds the time of its commit (header B, then header A, `docs/design/digikit-store.md`) once per file written.

| 5 runs each (ms) | first save after a load | second save |
| --- | --- | --- |
| DN2 1.12, file of 149 bytes | 164, 164, 130, 164, 130 | 134, 130, 164, 164, 164 |
| DN2 1.12, file of 15421 bytes | 234, 200, 230, 200, 234 | 200, 230, 230, 230, 200 |
| DT2 1.17, file of 149 bytes (4 runs) | 164, 164, 130, 166 | 164, 166, 164, 164 |

Worst: 166 ms (small), 234 ms (15.4 KiB, DN2), plus up to one tick before the first pass: about 270 ms. DT2 was measured for the small file only (4 runs; the run of the large file was stopped for time). Not measured: a store that is busy when the save ends. A SysEx upload held open did not block the service's write on the emulator (202 ms), so the case could not be made; by the code the first busy answer is asked again after `FIRST_RETRY_MS` = 100 ms and then every `RETRY_MS` = 1000 ms, so the gap is then about 100 ms plus one pass (host test `a_busy_store_is_asked_again_after_a_tenth_of_a_second_and_then_every_second`); a busy answer inside the write job is retried every millisecond (`BUSY_RERUNS`).

**What takes the time, and what would shorten it.** The work needs one pass for the listing, passes to poll it, one pass for the scan's reads, the plan and the post of the write, and one pass for the end of each job (the write, then the removal of the old files as a second job), and a pass is one tick of about 32 ms. The size of the file adds one tick at 15 KiB. The listing starts in the pass that takes the record, and the pass that ends the listing posts the write (both built). A shorter gap still needs fewer passes: post the write and the removals as one job.

**Fallback if the gap stays too long (described, not built): one file with two stamps.** The file written after a load would hold two stamps in its header, the saved one `T` and the new live one `L'`, written into the same file once after the load; a load accepts the file if the slot's record equals either stamp and the slot and the name match too. A power cut after the stock save then finds `L'` and the file's saved content. Cost: one extra write per load (the whole file again, 1 to 32 KiB), a header format change (version 2) that older service versions refuse, and the same rule would have to name which stamp a save replaces. What it cannot do: it does not help the first save after New and after save-as, where the slot has no file at all; it does not close the gap of a stamp that no file holds, only moves it to the time before that write; and a name match weakens the rule "slot and stamp exactly" that finding 229 showed is the only safe key.

### Snapshot moment (C)

The hook only writes `Pending` (section 3), so the snapshot is taken when the save starts: normally the first tick pass after a **successful** save exit (a UI pass, milliseconds), with no wait for the listing, and up to 30 s later when a busy store or earlier work holds the queue (**built**: the stamp is the live one, rule 1; the exit's result is read). Edits made while stock wrote the card (seconds) are not in the file when the save starts in the first pass; edits made between the stock save and our freeze are in it; the freeze is of the kits as they stand in that pass, so a module value changed in the gap is in the file and not in the stock file: those values differ by
those edits only. Running fx code inside the hook (BgWorker thread) is not proposed.

### Room (D)

**Budget of the 32 KiB image in the worst case.** "est." marks an estimate; the other values are counted from the formats.

| Part | DT2 (2 send slots) | DN2 (1 send slot) | Note |
| --- | --- | --- | --- |
| File header | 42 | 42 | counted |
| Module list | 1152 | 1152 | est.: 32 modules at 36 bytes (1 + 31 id + 4 hash); the list has no cap |
| fx knob values, 3 placed effects, all 128 kits turned | 6979 | 6979 | counted: 1 + 3 x 2326; this is the reserve |
| fx send amounts for each kit | 4652 | 2326 | counted: 2326 for each send effect, with the send slots of `devices/*.toml` (`[chain.slots] send` of the chain file) |
| fx routes (later) | 120 | 120 | est.: about 40 bytes for each of 3 effects |
| User shortcuts at project scope (later) | 1024 | 1024 | est.: up to 198 bytes for each changed module, 1 KB planned (from the shortcuts session; not built or approved) |
| **Sum of the parts above** | **13969** | **11643** | |
| **Left for the settings of modules** | **18799** | **21125** | 32768 less the sum |

A module setting is refused with `DK_E_SET_FULL` when it does not fit. The reserve for the placed effects is kept free first, so the fx values are never the part that is refused at a save.

What sets 32 KiB: `format::AREA = 32768`, the one owner of the limit; the module list, the settings, the record part, the buffer and the reload's carry all take it from there, and no other service, the Workbench or a host tool knows it. It was 16 KiB, chosen when all modules shared an arena of 512 KiB; the arena is 2 MiB ([finding 243](../findings/243-module-arena-size.md)). Each KiB more costs 2 KiB of bss (the live image and the write buffer) and one KiB more written at a save of a full project. **[C]** an earlier text counted 3 KiB: there is no third image. Neither of the two can go as the save order stands: the I/O task reads the write buffer while the UI task still takes puts into the live image.

**Older versions.** No compatibility with them is kept: a build with the 16 KiB limit takes a larger file as no file and writes over it. The reload's carried layout is version 8, so a live reload from the 16 KiB service to this one drops the carried state: the project is read from the card again and changes that no save wrote are gone.

Placed effects must always fit: reserve `1 + 3 x 2326 = 6979` bytes for the three rows inside the image (accounting: the other sections may use at most `32768 - 42 - 6979 = 25747` bytes, a limit that refuses a settings `put` or a module list with the existing codes); the part's absent entries use only what is left of the image (there is no limit of the part of its own; the 32 KiB image is the only one). With three placed effects and the send amounts of two, `32768 - 42 - 11631 = 21095` bytes are left for absent entries, module list and settings together. With few turned knobs many fit: at the typical size below (about 80 bytes) the 16-entry limit comes first. An effect that leaves when its fold does not fit loses its RAM values with a toast that names it (above), and its last saved entry stays in the `.dkp` until the next save; a save never drops, it refuses and keeps the last bytes.

Worst case numbers: one effect with all 128 kits edited and all eight values different from the defaults is `1 + 4 + 1 + 1 + 16 + 128 x (1 + 1 + 16) = 2327` bytes (22 bytes of key, known, count and defaults plus 128 x 18, and the part's version byte). Three rows: `1 + 3 x 2326 = 6979`. Typical: a few kits turned (ten kits, two values each) is `1 + 22 + 10 x (2 + 4) = 83` bytes, one turned knob in one kit 27 bytes, a placed effect nobody turned 23 (22 for each further one). Limits proposed, for Em: 16 entries, reserve for the rows as above.

The table counts the placed effects only: it leaves 18799 bytes (DT2) and 21125 bytes (DN2) for the settings. Entries of absent effects use the same free room, and a setting that does not fit is refused, as today.

**Measured at the change from 16 KiB to 32 KiB** (emulator, DSP mode `link`, DT2 1.17, DN2 1.12, Syntakt 1.42; a card with `test/project-user` and the debug module; main against the change, three runs each):

| save exit to file (ms) | small (135 bytes) | 15405 bytes | 31787 bytes |
| --- | --- | --- | --- |
| DT2, 16 KiB limit | 166, 166, 134 | 198, 198, 166 | not possible |
| DT2, 32 KiB limit | 166, 166, 134 | 200, 200, 164 | 232, 234, 266 |
| DN2, 16 KiB limit | 166, 132, 166 | 200, 232, 232 | not possible |
| DN2, 32 KiB limit | 166, 166, 166 | 232, 234, 232 | 300, 266, 266 |
| Syntakt, 16 KiB limit | 110, 112, 84 | 114, 136, 130 | not possible |
| Syntakt, 32 KiB limit | 108, 104, 80 | 134, 140, 136 | 164, 132, 134 |

Load: the time from the YES key to `PROJECT_LOADED` differs from main by at most 50 ms run by run, with no trend (the clock of the key and the clock of the log have an unknown offset, so only the difference is given). The core arena used with the service loaded grows by 33456 bytes on each device (DT2 183952 to 217408, DN2 183984 to 217440, Syntakt 181264 to 214720): 32768 bytes of bss and 696 bytes of code, less rounding. A reload of the service also takes a block of about 33 KiB for the carried image for its duration. Flashed bytes do not change. **What the emulator cannot show:** its card has no real timing, so these numbers do not give the time a real card takes to write 62 sectors instead of 31, or the time of the two reads of the file (each with the store's hash check) that a load makes in the UI pass.

### Stock paths that rebuild a kit

"Init" = the stock initialiser runs first (our init hook gives defaults); "in place" = the loader writes the existing object and does not touch our halfwords.

| Path | Stock does | Our values | What we do |
| --- | --- | --- | --- |
| Pattern or kit copy, paste (`memcpy` of the kit) | RAM copy | follow the copy (row values, placed or parked) | nothing |
| Undo of a paste (the paste key again) | RAM copy of the old kit (**[C]** finding 244) | return with the copy | nothing |
| Pattern reload from the temporary save (FUNC+NO) | the stock loader in place on a record read from the temporary slot file (finding 236 section 8, 244); **our halfwords stay** | the values before the reload unless the hook acts | hook `fx_array.load` marks the kit; the next pass gives the saved image's values |
| Clear kit (`0x4008d5c6`, init) | init | defaults | nothing |
| New project (`0x400e6052`) | init of **all 128 kits** (measured; the caller list had read kit 0 only) | defaults (DT2 stock defaults, DN2 zeros) | install writes all 128 kits at the slot change; the order of the stock init, the slot-setter hook and the install is not measured (no hook in the run): the install must come after the init, as the values prove the init has finished by the first tick after New |
| Load project, restart, power-on | decode: init and load of each kit | defaults, then our install writes the stored values | install at `LOADED`; at power-on the decode ran before the service attached, so `installed` writes on attach: check G3 |
| Reload kit, reload pattern | the same routine and loader, in place | the saved values of that kit | the same hook and rule |
| Temporary save and its reload (mirror `0x80`) | stock saver; reload decodes the project | defaults, then install | none |
| Load Kit from library or +Drive, SysEx receive | init, then load into the fresh kit | defaults | none |
| Import a pattern or kit from another project | load into a fresh or local kit; in place into a project kit (`0x400e1528`) | defaults for a fresh kit; the old kit's saved values for an in-place import | accepted limit |
| The two cached slot images (finding 230) | reused without clearing | nothing of ours is in them | nothing to clear |

### Checks (G1, G2, G5 run, G3 and G4 open)

G1, G2 and G5 ran in `link` mode on DT2 1.17 and DN2 1.12 on an image with no fx service (finding 236 section 7). Results that change this design:
- **G1 mirror, copy, undo**: pokes into all 128 kits (DT2 Fx 1 to 23 and 70, DN2 70 to 93) are not reverted, do not crash, do not reach the autosave arena (stock does not see the kit as changed) and are not in the saved slot file
  (0 of the pairs; the positive control is in 127 of 128 kits). A pattern paste copies the source kit whole, our halfwords included; **[C]** what this run called undo (FUNC+NO) is the pattern reload from the temporary save: the stock loader in place, which writes only stock's fields (findings 236 section 8 and 244). A kit clear
  and a kit-menu copy were not driven. **DN2 kit 0 is `data + 0xef371c`** (live kit pointer equal); the `0xef3750` in the reload `0x400446c2` is kit 0 + `0x34`. [C]
- **G2 New project**: after New all 128 kits (0, 1, 64 and 127 read) hold the initialiser's values, none of the pokes. The order against the slot-setter hook and the install is **not measured** (no hook in the image).
- **G5 stamps**: the live stamp equals the stamp the slot gets, before the save, in all five cases (first save, second save, save-as, New then first save, load then save); it changes only at New and at a load. Two slots can
  hold the same stamp (save-as): the match is slot and stamp, never stamp alone (B above).
- **G3 Power-on order.** Boot a card with a saved project and a `.dkp` that holds a marker value and log the first install and the first tick of `Knobs`: whether decode, attach and arrival come in the order assumed. Needs a booted saved project (the emulator rig boots the stock project, finding 235): device or a boot-from-arena run. Open.
- **G4 Autosave.** Edit a kit, read the arena container (`0x4099d698`) after one second with no save: settles that `updateMirror` keeps it current and how long the job takes (log the job's start and end). Open. The arena result of G1 (a poked kit does not reach it, a stock-edited kit does) is a first half of this.


### Open points

1. The working file `live.dkp`: decided as a second step (until then unsaved fx edits are lost at power-off). Withdrawn: the stale-but-same-name rule (B).
2. The room reservation and the 16-entry limit.
3. Checks G3 and G4; the G2 order of init, setter hook and install; a kit clear and a kit-menu copy; a real panel edit before a paste and an undo or Reload kit (finding 236 section 8: the trace shows no card write, the edit itself did not land in the test).
6. Whether the project writer uses `DK_FILE_DEFER` (B rule 2); the length of the open window (`save_exit_to_file_ms`).
4. Port anchors for kit 0 and the stride (`cf.project.value.kit0_off`, `cf.project.value.kit_stride`): DT2 `data + 0xedc61c`, stride `0x5574`; DN2 `data + 0xef371c` (the reload's immediate `0xef3750` less `0x34`), stride `0x5d71`; `data` is `*(*project_ptr + 0x10)`. Checked against the live kit pointer on both devices.
5. Saving at project scope (2b-2, built): only the reserved owners `~fx` and `~b` may; a plain service saves in device scope alone.

### Follow-ups of part 1 (not built)

- Swapping the effect of a row in a project that was never saved drops the values of the effect that leaves, without a notice (the part cannot be written while no project is current).
- `stop` folds the rows into the part without working off an `installed` event that is still noted.
- The part is registered by two paths (`init`, and `note_registered` for a registration before the owner exists).
- An entry of the part is parsed again by each caller, and `fold` is inlined twice.
