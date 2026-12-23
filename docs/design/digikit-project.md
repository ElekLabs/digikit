# digikit project: settings overlay, reload rule, service and `.dkp` format

Status: step 3, 4 and 6 built on `svc/project` (host proofs). Words and paths: [taxonomy](taxonomy.md). Store: [digikit-store](digikit-store.md). Hook sites: [finding 110](../findings/110-project-identity.md) section 4.

## 1. Modules stay unaware of projects

No module changes, no new module API, no project event. A module calls `dk_settings_open`, `dk_settings_get`, `dk_settings_put` and `dk_settings_remove` as before. While the `project` service is loaded the runtime puts a **project overlay** over the module's settings handle; without the service nothing changes.

The runtime offers a settings overlay: a layer over module-owned settings keys that one service provides (`runtime/core/src/rs/src/settings_overlay.rs`, called from `settings::module_get`, `module_put` and `module_remove`). The runtime knows nothing of projects; the project service is the overlay's only user. The reload of modules whose settings changed is as generic (`settings_reload.rs`). It touches module-owned keys only: the key of a module handle is always `<module id>/<key>`. The runtime's own keys (effect routes and sends, the selection, sticky numbers) go through `settings::get` and `settings::put` and stay device scope; a module cannot name them.

| Call | With the service loaded |
| --- | --- |
| `dk_settings_get` | The current project's value if its `.dkp` holds the key, else the settings record's value (`DK_E_SET_NOKEY` if neither). A project value that does not fit `cap` is `DK_E_SET_VALUE`. |
| `dk_settings_put` | Three steps in this order. First the record is asked whether it can take the change (key valid, value at most 1024 bytes, room after it replaces the key's entry, settings on); if not, its `DK_E_SET_KEY`, `DK_E_SET_VALUE`, `DK_E_SET_FULL` or `DK_E_SET_OFF` is the result and nothing is written. Then the current project's image takes the value (written to the `.dkp` at the next successful stock save); `DK_E_SET_OFF` from the service (no current project) means it has nothing to layer and counts as OK, every other negative answer is the result and the record stays as it was. Last the record takes the value (the last used one, so a new project starts from it); it cannot refuse for the reasons of step one. A module that gets an error reads back what it read before. |
| `dk_settings_remove` | The same order: the record is asked (key valid, settings on), then the key leaves the current project (`DK_E_SET_OFF` is OK, another negative answer is the result and the record keeps the key), then it leaves the record. |

- Key 1-47 printable bytes including `<id>/`, value at most 1024 bytes, as the record. A `put` of the value the project holds changes nothing and sets no dirty flag. No current project (slot -1 or 0x80): the service answers `get` with `DK_E_SET_NOKEY` and `put` and `remove` with `DK_E_SET_OFF`, which the overlay treats as "the record decides".
- A load without a save discards the project image's changes; the record keeps them.
- The service gives the runtime one table, `SettingsOverlay { version, get, put, remove }` (`dkrt_abi::service`), with `dkc_settings_overlay_set` in its `init`; the runtime holds one provider's table and drops it when the service's record goes away. The service knows owner-prefixed entries and nothing of modules.

### Reload rule

A project change (LOADED, an unload to no project, a clear of the current project) installs a new image. In the same step the service compares the old and the new image for every key of either (`BoundProject::install` in `current_project/project/install.rs`). What a module reads under a key is the image's value, else the record's value, else nothing. A module differs when any of its keys reads another value with the new image current, or reads a value in one image and none in the other. The service calls `dkc_settings_changed(owner)` once for each such module id. The runtime marks the module if it opened its settings (`dk_settings_open` in `init`) and is loaded, and reloads the marked modules one at a time with the E5 live job (`reload::dkrt_live(LIVE_RELOAD, path)` from `ReloadQueue::poll` in `settings_reload.rs`, once per UI pass). A change that names the module while its reload runs is kept and gets its own reload (a generation count per module). The module's `init` then reads the new values through the overlay. A reload refused because the transport plays waits until it stops (load on stop) and counts for no try. A paused or unreadable transport counts as playing. The wait holds the queue: one reload job runs at a time, and a reload waiting for the transport blocks the ones behind it. That costs nothing, because every reload is refused while the transport plays, so none of the others could run either. A reload the job refuses for another reason (an open upload, a menu of the module, safe mode) or that fails is tried again after about a second, three times; then it is dropped (the module keeps running with its old values until the next restart). A module that did not open its settings, or is not loaded, is never marked.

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

- Five hooks (`ports/fw/project.toml`, mode `replace` with `tail`, users `core/services/project`): the slot setter entry, and the exits of the save, of the project clear (single and multi-slot callbacks) and of the paste. The paste and the clears are jobs of the firmware's BgWorker thread that finish their card write and listing refresh inside the job, and the service tick (UI task) can run before the job ends; a hook at the entry could read the slot record before it is final (old name and stamp, or zeroed by the refresh), so a paste would find no source file and lose its digikit data. The three hooks therefore sit before the rts of their functions [V] (finding 110 section 5; that the jobs run on the BgWorker thread stays [D]). Both devices have the setter, the save exit and the two clears (same strict hash; setter DT2 `0x400c11ca`, DN2 `0x400bb7fa`; save exit `0x40043b1e` / `0x4004027e`; clear one exit `0x400a1368` / `0x4009b4de` (function + 0x4a); clear many exit `0x400a13e6` / `0x4009b55c` (function + 0x70)). The paste exit (function + 0x11c: DT2 `0x400f55aa`, DN2 1.12 `0x400f6f86`, DN2 1.11 `0x400f6dba`) is in a function with another strict hash on each device (the project size is an immediate), so it is found from the `jsr` at +0x16 of the paste job callback, whose strict hash is the same on both (`cf_call` rule with `offset`, below) [D]. No delete or format hook: a file that no longer belongs to its slot is archived at the next write to that slot (section 5). `cf.project.fn.mmcfs` (DT2 `0x4019dbda`, DN2 `0x4018e0a8`, the getter of the card file system singleton, found by strict hash) gives `MmcFs`; the service reads the slot record in it directly (`+0x10 + slot * 0x1c`: byte 0 nonzero when the slot exists, name at +8, stamp at +0x18) [V]. The `ProjectCache` singleton is a separate 0x20-byte object and holds no records.
  - `slot_set`: the setter, 6 bytes displaced, slot at SP+4 (finding 110 section 4, "Slot setter").
  - `save_exit`: before the rts, inputs D0 and D3, keeps D2-D4/A2-A6 (finding 110 section 4, "Save exit").
- The routines are one `hooks.s` (the displaced bytes and the stacks are the same on both devices; port step 3 moves them). They store only to the service's static `Pending` (`project_work/pending.rs`: the setter's argument and a flag, the slot of a successful save and a flag, one bit per cleared slot and per pasted slot). `save_exit` records only when D0.b is nonzero and D3 is at most 127; `paste_exit` records the destination slot D6 only when D0.b is nonzero; the clear exits always record (a failed clear then archives a `.dkp` that is still needed, which is recoverable; the opposite is not). The clear-many exit re-reads the vector from the job at 0x38(SP). They save the registers and the flags they use (strict liveness proves none of them dead, except D1 and the flags at the setter).
- `service!` takes `tick = path` (the service has `tick = glue::tick`): the runtime calls it once per UI pass with the module context; `ModuleDef` has the `tick` field (`dkrt-svc-rt`).
- Tick, in order: (1) a job that ended; (2) the next piece of work, first the files of cleared and pasted slots, then a save, then a load: `dk_files_list` of `projects/` with the slot's prefix, `dk_files_read` of the candidates (a load only while `dkc_live_op()` is 0: the read stage is shared with the loader), then the install (section 1: compare, name the modules whose settings changed, log LOADED); (3) a save freezes the image (16-byte aligned) and posts the write as `dk_io_post` jobs; (4) the retry timer, (5) the module restore (`ModuleRestore::tick`, section "Module list and restore").
- I/O step (`files` from `dk_files_open` in init, `files.h:1-3`): `dk_files_create(files, DK_FILES_STORE, path, used, NULL, DK_FILE_REPLACE)`, one `dk_files_write`, `dk_files_close`; for a rename `dk_files_delete` of the old name. The old file stays whole until close (`files.h:53-56`). The runtime gives a service file these calls as it gives them to a content module: the owner of its listing client (init scope only), I/O jobs and tick is its loader record, which follows the module records, and all of them end when the record is unloaded or its `init` fails.
- `DK_E_BUSY` or `DK_E_FILE_IN_USE`: return `DK_IO_MORE`, rerun after 1 ms (`files.h:64-66`); after 1000 reruns the step fails. The tick retries every second. After 30 s: one `PROJECT_DEFERRED`, image stays dirty, the next save writes. `E_INUSE`, `E_NOSTORE`, `E_FULL`, `E_WRITE`, `E_HASH` end the attempt with no retry loop; `PROJECT_SAVED` carries the code.
- Exports for `digikit/project-manager` (`provided = true`, `service = "project"`, `absent = "missing"`, as `sdk/decl/imports/project.toml`): `i32 dk_project_current(u32 *slot, u8 name[16])` (`DK_E_NOT_FOUND` without project); `u32 dk_project_status(void)` (bit 0 file loaded, 1 dirty, 2 store deferred, 3 file ignored). Bit 2 is set when the store stayed busy for 30 s and the work gave up (a listing, a read or a write), and stays set until the next write succeeds; bit 3 is set while the bound project's own file was refused for a file reason (`PROJECT_IGNORED` reasons 1 to 4), not for reasons 5, 6 and 7 (a refused store, a skipped save and a dropped save are no file's reason). `i32 dk_project_list(u32 first_slot, void *out, u32 max)` (since 0.13.5) writes up to `max` `dk_project_entry` (19 bytes: slot, flags, name length, 16 name bytes; `<dk/platform/project.h>`) for the firmware's projects from `first_slot` upward and returns their count (empty slots skipped; the next page starts at the last slot + 1). Slot, name and the current flag come from the firmware's records (`Env::slot_record`, read twice), no I/O; flag bit 1 (has a `.dkp`) comes from the `DataIndex` (`engine/browse/data_index.rs`, 16 bytes): one listing of `projects/` after the start (`ScanFor::Index`: the queue starts it when nothing else waits; a refusal is asked again after 5 s on its own clock, no log), then kept by the work that changes files (a load sets it from the usable file, a save from the written file, a clear clears it, a paste sets it when a source was copied). Flag bit 2 means the first listing has not ended (bit 1 is not known yet). The bit tells that a file of the slot's number is in the store; only the current project's file is checked against its stamp. `i32 dk_project_get(u32 slot, void *out)` (since 0.13.5) writes a `dk_project_summary` (name, stamp, write counter, up to 8 modules with id, store hash, number of settings entries of the owner and a state): for the current project at once from the live image (0); for another slot the first call queues a read (`ScanFor::Peek`: the listing of the slot's files, the usable file as the loader picks it, one read of it; it waits for the idle stage and for `live_op`, and reads nothing else) and returns `DK_E_AGAIN`, as does every call until it ended; then 0, or `DK_E_NOT_FOUND` (no usable file, no firmware record). `PeekCache` keeps one summary, the last slot asked for; another slot replaces it and a load, save, clear or paste of the slot drops it. The module `state` is 1 when the module is loaded (`Env::loaded_module`, no I/O) and 0 otherwise: the card is not searched for the file or its hash (that read is the restore's, section "Module list and restore"). `i32 dk_project_settings(u32 slot, const u8 *module_id, u32 id_len, u32 version, u32 cursor, void *out, u32 max, u32 *next)` (since 0.13.5) writes the entries of that module's tag 2 section from entry `cursor` into `out` (`dk_project_setting`, 116 bytes: key without the owner prefix, full value length, first 64 value bytes) and returns their count; `*next` is the cursor of the next page, 0 after the last entry. `version` is the write counter of the project (`dk_project_get`): another counter returns `DK_E_CHANGED`. The current project answers from the live image; another slot is read like `dk_project_get` (`DK_E_AGAIN` until read), and the read keeps one page of up to 4 entries in the `PeekCache` (a request for another module or cursor reads again); `DK_E_NOT_FOUND` for no file or a module the project's module list does not hold.
- Overlay forwarding: see section 1. The service gives the runtime the `SettingsOverlay` table with `dkc_settings_overlay_set` in `init` and names modules whose settings changed with `dkc_settings_changed(owner)` (both in `dkrt_abi::core_imports`; `SVC_ABI` covers them). The runtime's names are generic: it offers a settings overlay and a reload of modules whose settings changed, and the project service is the only user. The runtime clears the table when the service record unloads, so no service `fini` is needed.
- Anchor for the paste: `cf_call` of `tools/patchkit/port_resolve.py` (`hash`, `ordinal`, `call` = bytes from the caller's entry to a `jsr (xxx).l` or `jsr d16(pc)`, `offset`, `len`): the code anchor on the function that call reaches. `offset` is added to the resolved callee (the paste exit is at +0x11c). It resolves DT2 1.17, DN2 1.12 and 1.11 without a per-device rule, and a later firmware whose callback keeps its hash.

### Lifecycle

The service is the owner `ProjectService` (`project.rs`). Its tick reads in three steps: take the hook records, finish a job that ended, advance the stage. Each part owns its state and does its own work:

| State | Owner | Meaning |
| --- | --- | --- |
| no project | `BoundProject` (`current_project/`), `Binding::None` | The scope is off: `get` is `E_SET_NOKEY`, `put` and `remove` are `E_SET_OFF`. The static is all zero, so it sits in `.bss`. |
| load failed | `BoundProject`, `Binding::LoadFailed { slot, retry_at }` | The store refused the load of `slot`, at the listing or at the read of the winner's file (a refusal that is no busy answer, or 30 s of busy). The scope is off as for no project, and the image is empty. The firmware stays on that slot and calls the setter no more, so a stock save into `slot` must not be taken for a save of an empty project: the queue skips that save (no write, no archive, the slot's files stay as they are), logs IGNORED with reason 6 and loads the slot again instead, so the slot's file is never archived or replaced from here. After such a save the firmware's stamp of the slot changed, so the load that follows reports a stamp mismatch (reason 4) and leaves the file in place (the mismatch rule); the data stays on the card. A load that failed is also tried again quietly every 30 s (`LOAD_RETRY_MS`) while the stage is idle and no live operation stages; a refusal of a slot that failed before is not logged or shown again. A setter call (any slot) or a save into the slot loads again; a setter call to another slot leaves the state until its load ends (`Bound`, or `LoadFailed` of that slot). |
| bound | `BoundProject`, `Binding::Bound(slot)` | A slot is current. It holds the live image, the live mirror's stamp at the bind, the source file, the change counter, `dirty` and `ignored`. It binds, unbinds (`leave` for the setter with -1 or 0x80), freezes the image for a write (`freeze_into`) and marks itself written. A plan changes it only through an `Effect`. A save into another slot takes the image with it: the slot has no file yet and the image counts as changed (`BoundView::adopted_for_save`, the one rule the planner reads and `apply` installs). |
| first bind | `BoundProject` (`StartBind`) | Whether the project that was current at the start is named yet (see Start). |
| queued work | `WorkQueue` (`queue.rs`) | The slot to load, the slot saved, and one bit per cleared and per pasted slot. `next()` gives one `Work` in this order: Clear, Paste, Save, Load, Leave. A save waits up to 2 s for the firmware's record of its slot. |
| listing | `Stage::Listing`, `SlotScan` (`scan.rs`) | The store folder is polled for the files of one slot. It ends in a `ScanResult`: the slot's files with their checks, and for a paste the source file. |
| loading, saving, clearing, pasting | `Stage::Running`, `TaskRun` (`task.rs`) | The pure planner (`plan.rs`) turned the scan result and a copy of the bound project's facts into a list of file operations (`Task`) and an `Effect`. The run does one task at a time (each prepares its own job) and logs SAVED at its end. |
| writer idle, posted, ended | `StoreWriter` (`writer.rs`), `JobPhase` | One job is posted at a time; the I/O task runs `io_step`, then `io_done` hands the status back. The writer only writes the file buffer. |
| file buffer | `FileBuffer` (`buffer.rs`) | The one 16 KiB buffer: scratch for a probe, a load and an archive or copy read, and the bytes a job writes. The UI task lends it only while no job holds it (a debug assertion checks that). |
| busy, retry, deferred | `BusyClock` (`clock.rs`) | A busy store holds the tick for the retry time (1 s); after 30 s of busy store it logs one DEFERRED and gives up, and the image stays dirty. The deferred state ends with the next successful write. |
| module list, restore | `BoundProject` (the list in the image), `ModuleRestore` (`module_restore/`) | The list is tag 1 of the live image. `ModuleRestore` owns the pending list, the entry it is at and its `Step`: `Next` (the zero state: the file of the entry is not found yet), `Queue` (the file is found: the live load is asked next), `Running` (the live job of the entry is queued or running), `Waiting { until }` (the transport played or the card was busy: the load is asked again from that time). It starts nothing in the tick that sees a new project. See "Module list and restore". |

A scan that the store refuses at `list_start`, that fails half way (`ListPoll::Err`) or whose read of a file answers busy (a busy read is never "no file") with a busy status (`E_BUSY`, `E_FILE_IN_USE`) goes back to the queue and starts again after the retry time, for up to 30 s. One rule for every busy answer, of a listing, a read or a write: after 30 s the work gives up, and the deferral logs one DEFERRED event (slot, status, seconds), once until a write succeeds (`BusyClock`). The read of the winner's file at the bind is a second read after the listing's: its busy answer takes the same retry path, and any other refusal ends the load like a refused listing (`Applied::Refused`). Only `E_NOT_FOUND`, or a file that fails the checks or has another header than the listing saw (it changed or vanished between the two reads), binds the slot empty without an event. Any other status is an answer, not a deferral: it logs IGNORED with reason 5 (slot, 5, status), resets the busy time (`answered`) and ends the work. A load that ends either way leaves the project `LoadFailed` and warns (`Env::toast`, reason 5: `PROJECT DATA NOT READ`, once per failure, not per retry); a clear or a paste is dropped. A scan of a paste with no record of its slot is dropped.

Two rules of the tick: the DEFERRED slot argument is the slot of a save, and 0 for a run of other work (a refused scan names its own slot); and while the stage is idle the tick starts no work before the retry time of a piece of work that was put back, and it does not reset the busy time on the way, so the 30 s count runs over the retries.

Start: the stock setter is not called for a project that was already current when the service starts. Until a setter call or this read names the current project, each tick reads the firmware's slot byte (`cf.project.value.slot_byte`, the absolute operand of the setter's first instruction, anchor kind `cf_literal`; the address is checked on DT2 1.17, DN2 1.12 and 1.11 and Syntakt 1.42 [V], and the byte holds the last persisted slot [D], finding 110) and, when the firmware's list holds the record of that slot, queues a load. Without it the first save would look like a save-as and archive the project's file. The same read binds a first start in a live bring-up (the runtime's live job runs when the service starts; `ProjectService::import_state`); a live job binds the same way after a carry that was refused (a dropped carry logs and toasts as before), and a carry that is taken keeps its own binding; a start at boot stays named and waits for the setter. Where the port does not resolve `cf.project.value.slot_byte`, a live start that took no carry fails with `E_MISSING` (the loader reports a start failure and rolls back).

Archive names: `projects/archive/<name>-<stamp>.dkp`. A paste copies name and stamp, so two files can archive to the same path. An archive file is never replaced: the task chooses its path once, when it first runs, and keeps it. The probe reads each candidate whole, like every read of the device: `E_NOT_FOUND` means free; a file that passes `dkp::check` and has the source's write counter and crc32 is the archive copy already (a cut after the copy was written, so only the source is removed); a busy answer means try again later, never "taken"; any other file (also one whose header matches and whose body is damaged: it must not stand for the source) or status is taken, and `-2` to `-9` follow in turn (`<name>-<stamp>-2.dkp`; one digit keeps the longest path at 48 bytes). With none free the file stays in its slot and is archived by a later write to that slot.

A save that archives the stale file of the current slot (the file that made the project `ignored`) clears `ignored`. `install` names a module once per project change; past 16 owners it looks at the earlier entries of the same pass.

### Module list and restore

The module list is tag 1 of the image (section 4): the content modules that were loaded at a stock save. The runtime's module records hold them; a service file's record is never one (the records of `dkc_module_path` are the content modules, the provider records are another range).

- **Save.** When a save scan ends and the firmware's record of the slot is there, `BoundProject::record_modules` reads the loaded modules (`ModuleSet::of_loaded`: `Env::loaded_module` for each module record, in record order, with the store hash of the file from `Env::store_hash`) and replaces the image's list with `dkp::set_modules` when it differs (the id order and the hashes count). A changed list marks the image dirty, so the save writes. The planner then sees a list with a module as data (`dkp::has_data`): a project with loaded modules and no settings gets a file. With no loaded module and no data the save writes nothing, as before. An image too full for the list keeps its old list.
- **Load.** `BoundProject` counts the installs of an image (`epoch`). `ModuleRestore::tick` (one line of the service tick) sees another count, replaces its pending list with the list of the image that is bound now (`ModuleSet::of_image`: none for a stock project, no project or a failed load) and starts nothing in that pass, so the restore never begins in the tick of the install. In the next passes it takes the entries in order, one at a time:
  1. A module that is loaded already (`Env::loaded_module` of a record has the id; no store read): nothing, next. A loaded module that the list does not name is never touched; the service has no unload call.
  2. The file: the id with `/` as `-` and `.dkm` (`ModuleId::file`), searched once per entry under `modules/` by `Env::find_module_file` (`dkc_store_find`, which reads the whole store table; the kind folder is not the service's business). The search reads the store, so it waits while a live job stages (`Env::live_op` is not 0: the staging buffer is shared with the loader). `E_NOT_FOUND` after the whole table: `PROJECT_MODULE` what 3, `Env::warn_module(Missing)`, next. `E_BUSY` (an upload holds the store): the same entry again in the next pass. Any other status (a read error): what 4 with the status, `warn_module(Refused)`, next; the module is not said to be missing. The path found stays in `ModuleRestore::file` for the entry's retries. The hash in the list is not compared: the file on the card loads.
  3. `Env::live_load(path)` (`dkc_live(LIVE_LOAD, path)`). `OK`: `Step::Running`, what 1. `E_BUSY` (another live job: the menu's, or the reload of changed settings) or `E_STATE` (an upload or a store write): the same load again in the next pass, no count. `E_CARD_BUSY` (the card is being written): asked again after `CARD_WAIT_MS` (1 s), at most `CARD_TRIES_MAX` (3) times for the entry, as `settings_reload.rs` counts other refusals; then it is a refusal. `E_RELOAD_PLAYING`: `Step::Waiting`, asked again after `PLAY_WAIT_MS` (1 s), until the transport stops, no count (the job reports it at its check step, the queue call may too). `E_LOADED`: next. Any other status: what 4 with the status, `warn_module(NoFit)` for a fit refusal (`E_NOMEM`, `E_TOO_BIG`, `E_POOL`, `E_PLAN_FIT`, `E_DSP_NOSPACE`), else `warn_module(Refused)`, next; no restart is offered.
  4. `Running`: `Env::live_job()` (`dkc_live_state`). A job that is queued or running is waited for. When it ended and the module is loaded: `Env::selection_add(path)` (`dkc_selection_add`), what 2 with the status of that call, next. When it ended with a refusal of a load: step 3 with that status. A state that is another job's (not a load) means the load is asked again.
- **Limits.** Two ids can map to one file name: `a-b/c` and `a/b-c` are both `a-b-c.dkm` in the card layout (`<author>-<name>.dkm`, taxonomy). The restore searches by file name and loads the first file in table order for either id, so the file that loads may belong to the other id: the entry then asks again, the runtime answers `E_LOADED`, and the entry ends with no warning while the module the list names stays unloaded. A `.dkp` that a newer upload replaces between the listing and the read binds the slot empty (the header the read sees differs from the listing's; the mismatch rule of section 5 applies), so the module list of that file is not restored.
- A project change replaces the list (also one that arrives while a load runs: that job goes on in the runtime and the next load waits for it with `E_BUSY`).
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
| 34 | 4 | `used`: 42 to 16384 |
| 38 | 4 | CRC-32 (zlib) over 0..38 and 42..`used` |

- Sections from 42: `u8 tag | u16 length | body`; unknown tags are skipped.
  - Tag 1, module list: `u8 id length | id | u32 hash` (store hash of the file, `files.h:26-30`).
  - Tag 2, module data: `u8 owner length | owner | entries`; entry `u8 key length | key | u16 value length | value`, key starts with `<owner>/` (`digikit-store.md` "Record").
  - Later: filter choices.
- Codec: `dkrt_sdk::settings` encode and decode take magic, header length and size limit as parameters; its vectors (`runtime/core/vectors/settings-vectors.json`) stay, with new `.dkp` vectors.
- Two 16-byte aligned images in RAM: live and frozen. The create size is `used`; the store pads the tail sector (`files.h:61-62`).
- Bad CRC, other device, unknown version or bad bounds: file ignored, `PROJECT_IGNORED`.

## 5. File naming

`projects/<number>-<name>.dkp`, the number `001`-`128` is the firmware slot plus one, the slot number the stock menus show (the firmware slot 0 to 127 stays in the header, the engine and the log events). A store path is 1-159 bytes of 0x20-0x7E (`digikit-store.md:74`); the longest file name is 33 bytes.

- Name and stamp come from the slot listing record (`MmcFs + 0x10 + slot*0x1c`, name +8, stamp +0x18), because the live name stores bytes >= 0x80 as 0 (plan "Firmware facts"). The tick runs after the stock save returns (open item 5).
- Stock table bytes stay: `A-Z`, `0-9`, `~!@#$%^&()_+-=`, space. `c5 c4 d6 dc df c6 d8 c7 d1`, 0x00 inside the name, `/` and any byte outside 0x20-0x7E become `_`. Trailing spaces and zeros are trimmed. An empty name gives `013-.dkp`.
- Stamp equal, name different (stock rename of a project that is not current): write under the new name with counter+1, then delete the old file. A rename of the current project keeps its stamp too (finding 229 measured it, correcting finding 110 section 4); the save of the bound project into its own slot treats the file it was loaded from or last written to as a superseded copy of the same project whatever its stamp: it is deleted with the write, not archived. After a cut two files carry the prefix `<number>-`: the loader keeps the one that passes CRC and stamp with the higher counter and deletes the other. These removed files are superseded copies of the same project, not orphans.
- Stock New saves only the mirror slot 0x80 in `initializeNewProject`; the real slot is saved by the save wrapper, so the save exit hook sees the slot ([finding 110](../findings/110-project-identity.md) section 5). `0x40041c96` (DN2 `0x4003e38c`) is only a change notification, not a hook site.
- No orphan `.dkp` is deleted for good. A file that no longer belongs to its slot moves to `projects/archive/<name>-<stamp>.dkp` (stamp as 8 hex digits): (a) at a save into a slot whose existing file has another stamp (the slot was deleted, formatted or overwritten and a new project saved there): archive the old file, then write the new one; the one exception is the file the bound project came from or was last written to (`BoundView.file`) in a save into its own slot, which is a superseded copy and is deleted (the service never deletes a file it did not bind from); (b) at a stock clear (hook; clear keeps the stamp, so without the hook the cleared project would get the old modules back). The archive write uses the safe order of a rename: write the archive copy, then remove the old path.
- At a stock paste (hook) the service copies the source slot's `.dkp` to `<dest>-<name>.dkp` (paste copies stamp and name), so the copy keeps its digikit data. The paste exit hook sees only the destination, after the stock copy, card write and listing refresh are done: the source is the usable file of another slot whose name part is the destination's name and whose header stamp is the destination's stamp (the highest write counter if several; none: nothing is copied). The copy's header carries the destination's slot, name and stamp and counter 1; the destination's old files with another stamp are archived first. A stock move (cut and paste) gives the source the clear-like reset (archived) and the destination a copy.
- At a load with a stamp mismatch the file is ignored and left in place (no restore).
- Purpose of the archive: when the `.dkp` later holds the Elektron project content as well, project-manager can list `projects/archive/` and rebuild a project into a slot.
- Stamp different: ignore all files of the slot, leave them on the card. Save-as writes `<new number>-<name>.dkp`. A file is written only when the module list is not empty or a section exists; no `.dkp` means no digikit data. A save of a project whose data was all removed archives the slot's file (it would bring the data back at the next load).
- A save writes when the data changed or the header the file carries changed (stamp, name, slot): the stock load makes a new live stamp, the next stock save writes it into the slot, so a file must follow it even when no module put anything.
- Save-as and New project look alike to the hooks (the setter with a new slot, then the save of that slot). Save-as keeps the data, a New project starts empty. The tick tells them by the live mirror's stamp (slot 0x80 of the firmware list, the live project's stamp after each stock save): the image remembers it when it was bound, and when it still equals the mirror's stamp the project is the same (save-as: the image is written to the new slot), else a new project was made (load of the slot: no file, empty). When the mirror cannot be read the data follows. [O]: unproven on a device; one place (`image_matches_live` in `current_project/project/install.rs`).

## 6. Errors and log events

No new status code. Used: `DK_E_SET_*` (`sdk/decl/protocol/status.toml`), `DK_E_BUSY`, `DK_E_HOOK_STOCK` (-82, `sdk/decl/runtime.toml`: the service is refused before init).

New `[[log.kind]]` ids 48-51 (last id is 47, `sdk/decl/version.toml`):

| Name | Args | Emitted |
| --- | --- | --- |
| `PROJECT_LOADED` | slot, bytes, modules, counter | After the install, also for a slot without file (bytes 0). |
| `PROJECT_SAVED` | slot, bytes, counter, result | When the write step ends. |
| `PROJECT_IGNORED` | slot, reason (1 CRC or format, 2 device, 3 version, 4 stamp, 5 store, 6 save skipped, 7 save dropped), status (reason 5 only) | When a file is not used, also `dk_project_status` bit 3 (reasons 1 to 4). Reason 6 is no file's reason either: a stock save into the slot whose load failed was skipped, and its load goes again. Reason 7 is no file's reason either: the save was dropped because the firmware's listing had no record of the slot within 2 s. Reason 5 is no file's reason: the store refused the slot's listing or read with a status that is no busy answer, so no bit. The toast (`Env::toast`) is `PROJECT DATA IGNORED` for reasons 1 to 4, once per load, and `PROJECT DATA NOT READ` for reason 5, once per failure; reason 6 shows none. |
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
| A cut during the write keeps the old file. | Unit: abort mid-write; device: save during an upload ends with the file. |
| Load without save discards puts. | Unit. |
| Overlay: read precedence, write-through to record and project, remove, runtime keys stay device scope, no service means the record alone. | Unit in the runtime (`settings.rs`, `settings_overlay.rs`). |
| Only modules whose effective values differ are named; only loaded modules that opened their settings are reloaded. | Unit in the service (`tests/service.rs`) and the runtime (`settings_reload.rs`). |
| A module's data in the project outlives its unload and nothing else does. | The contract suite with `Fixture::survives` (`tests/contract.rs`). |

## 8. Open items

1. Does a stock rename keep the save stamp? **Answered**: yes, for the current project and for another one (finding 229). The service handles a name change with the same stamp (write the new name, remove the old file); no hook on the rename callback.
2. RAM, measured: packed `project.dks` 55264 bytes (DT2 and DN2 alike), bss 38052 bytes in the committed object `services/project/dks/build/project.dko.json` (two 16 KiB images and the state). Fallback 8 KiB files if that is too much.
3. Done: `dk_files_read` has `context = "ui"` (it already ignored the context; the tick reads).
4. Gone: modules get no event (decision: modules stay unaware of projects).
5. Confirm the listing record holds the new name and stamp at the first tick after a save. The service waits up to 2 s for the record of a saved slot and drops the save after that. Section 9 B (rule 1) replaces the wait by the exit's result once fx data lives in the file.
6. Firmware rows are in finding 110 section 5 (New, unload, delete, clear, format, load, paste, save-as). Still open: the DN2 paste and clear record reset (traced on DT2), stock move (no callers found), what triggers `loadProjectFromMemory` (`0x40043f74`), and whether format's later erase loops stay below the write guard `0x457FFF` (finding 59).
7. The paste exit (`cf_call` with `offset` 0x11c, section 3) is [V] with the clear exits: checked against image bytes on DT2 1.17, DN2 1.12 and DN2 1.11 (paste function `0x400f548e`, `0x400f6e6a`, `0x400f6c9e`); the displaced bytes are equal, and each image has one caller of the function. D0.b nonzero at the paste exit means the copy reached the card write; the write's own result is not returned. The hook routine is the same on all.
8. The reload of a module whose settings changed is proven on the host only (the rule, the queue). A device test drives it later (step 7).

## 9. Module fx data in the `.dkp` (part 1 built in fx; the save order and part 2 are not)

### The data model (decided by Em)

- There are two scopes: device and project. There is no kit scope and no pattern scope. The values for each kit are module data at project scope. The kit number is only a part of the data.
- The `.dkp` of a project holds three things: the modules in use; the module settings (`name = value`, saved by the module); and the fx knob values, one table for each fx module, with the values of each kit.
- The fx service saves the knob values for the module. A module author writes no code for it.
- The table is its own part of the file, not a module setting. A setting holds at most 1 KB, and a full table is about 2.3 KB. A module could also overwrite a table that has its own name.
- Machines are separate: Elektron saves the machine number and the knobs of the machine in its own project file.
- Later: the send amounts of an fx effect for each kit, in the same table; and the routes of fx for each project, as a setting that the fx service owns.

Example of what the `.dkp` holds for a project with one fx module (the values are made up; the bytes are in the format below):

```text
modules      core/services/fx, acme/echo
settings     acme/echo  mode = 2
fx table     acme/echo:1   defaults   p1 0x3200  mix 0x7f00
                           kit 5      p1 0x1234
                           kit 77     p1 0x0800  mix 0x4000
```

A kit that has no line holds the defaults.


Status: part 1 is built (`services/fx`, README "The knob values"); the interface and the save order belong to the project service. What changed from the design below: the interface is the three exports `dk_project_part_register`, `_bytes` and `_splice` (the window of `PartEdit` is `ProjectLink`/`ProjectWindow` in fx; one call asks for a whole entry, and a refusal can only come before anything changed); fx **hard-needs** the project service (a card with `fx.dks` and no `project.dks` refuses fx and names the project service; a reload of project reloads fx, which registers again); the key is the FNV-1a of `<module id>:<effect id>` with the effect id in decimal; the kit layout is the port anchors `cf.project.value.kit_base` and `kit_stride` with the device fact `[fx] kit_skew` (0 on DT2 **[O]**: the DT2 anchor is the start of the kit object only if the live kit pointer says so, to be checked by a run; 0x34 on DN2, where the reload's number is the start of the Sound objects); the loader hook marks the kit in `DKRT_FXP_KITS` and the next pass does the rest. Measured claims below keep their marks.

### What a save writes, before and after

| | Before | After |
| --- | --- | --- |
| Kit (and project) file | 28 spare halfwords at `+0x60` of each kit's Fx record: 24 values and 3 effect IDs (hook `fx_array.save`) | The stock bytes only. The spare halfwords are not written; old ones stay (no reader, never cleared by us). |
| `.dkp` | Module list and module settings | Plus one record part of fx: for each effect identity its defaults and the kits that differ from them; plus sends and routes (part 2) |
| Device record | `fx/send/<id>`, `fx/route/<id>`, shared by all projects | Starting point only for a project that holds no value of its own |

User gains: a stock project or kit file is never touched by us; values follow the effect (swap it out and in, the values return); they survive a restart and power-on; sends and routes differ between projects. User loses: Save Kit and SysEx no longer carry module values (only the project does); a kit loaded from the library or another project gets defaults for the module effects; values in stock spare bytes of old files are not imported (clean break); the `.dkp` has a room limit.

### Two parts

**Part 1 (ours, from main, independent of plan 2b): the record part and the knob values.** Hooks `fx_array.save` and its assembler, port entry and device facts (`store_off`, `store_halfwords`, ID offsets) go. The init hook stays. The mark (`0x46a7`) goes. DT2 moves the 24th value from Fx[24] to Fx[70] (finding 236 section 1: `value_indices` 1 to 23 and 70); DN2 stays at 70 to 93. The loader hook `fx_array.load` is **kept with a new job** (a stock load in place: Reload kit, Reload pattern and the undo of a paste, below), not deleted.

**Part 2 (later, after plan 2b-2): sends and routes in project scope.** Small keyed values through `settings.put(Scope::Project, owner, key, value)`. Owner `~fx`, keys `~fx/send/<module id>` and `~fx/route/<module id>`: **planned, not existing** (today `module_key` in `runtime/core/sdk/src/settings.rs` refuses a `/` in a key part; 2b-2 changes that for `~` owners and refuses module ids that start with `~`). A module never owns these keys. The device keys keep their names. Letting a service save at project scope waits for Em's answer **[O]**. A project that holds no value reads the device value; the first change in a project writes that project only and the device value is no longer written (it stays as it was at that moment). `installed` handles a route that differs between projects itself (fx knows which effects it touches and requests the route change); the module reload rule of section 1 stays. Part 1 does not edit `route_change.rs` or `sends/amounts.rs`.

### The record-part interface (the project service owns it)

The project service already holds the image in RAM (live and frozen, 16 KiB each, bss 38052 bytes, section 8 item 2). **fx keeps no second copy of the data of absent effects: it reads and replaces its part in the live image.** Services are `no_std` without a heap, so there is no `Vec`: the interface hands out windows.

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

- Memory: no bss for fx (the table of the first design is gone), no heap; stack of `before_freeze` is the entry being written (a few dozen bytes: the merge walks the part and the three placed rows, writes through the window). Cost in time: one memmove of at most the part (11 KiB) for each placed effect at a freeze.
- Unknown tag or version in the part is kept as it is and not touched.
- One room limit and one refusal (`Full`), passed through Settings unchanged. A refusal logs one `PROJECT_PART_FULL` (slot, tag, bytes wanted, bytes free) and shows one toast; the part keeps its last bytes. Never silent, and no dropping at a save.
- Repeating `installed`, `before_freeze` or an arrival changes nothing.

### Identity and entries

- **Key:** the full 32-bit FNV-1a of `<module id>:<effect id>` (finding 61 used 16 bits). A project holds at most 16 entries: the chance of a clash is below 4 in 10^8 for the whole project, against about 0.2% with 16 bits. The packer refuses two effects of one module with the same key; the effect loader refuses placing an effect whose key equals a placed row's (a visible load error, never shared values). One effect cannot sit in two rows: the runtime loads a module file once (`E_LOADED`), and two effects of one module have two keys.
- **Entry:** `u32 key | u8 known | u8 n | 8 x u16 defaults | n x (u8 kit | u8 mask | m x u16)`, big-endian; part = `u8 version (1) | entries` sorted by key (empty bytes: no values). Bit `i` of `mask` says that value `i` of the kit differs from the entry's default `i`; only those values follow, in bit order (`m` = the number of set bits, 1 to 8: a kit whose values all equal the defaults is not listed). Bit `i` of `known` (a byte, one for each of the 8 words) says that the entry knows word `i`: some version of the effect had it. Every `mask` is a subset of `known`; a part that breaks this is foreign.
- **A project keeps the defaults it was saved with.** Every placed effect gets an entry at a save, also with no kit listed (22 bytes), so a module update that changes the defaults changes no saved project; a parked effect that nobody turned gets none. The entry's defaults hold for the words it knows; a word the entry does not know (a knob that a module update added) gets the effect's own default, and the entry knows it from the next save on.
- **Words the effect lacks.** A module update can remove a knob. The identity says which words the effect has (its knobs and MIX, `has_word`, the one rule of `Knobs` too). A save keeps the saved value and default of every word the effect lacks (it never reads the kit for them, which reads 0), and the knob that comes back finds them. The format change for this is one byte, `known`, in each entry (about 1 byte for each effect). The save needs room for the old and the new entry together when a word is kept this way, else for the difference only.

### What holds the values

- **RAM rows hold the values of the effect in the row, placed or parked** (Em's rule: values of an absent effect stay in the RAM row of its last place). fx keeps one identity for each row (6 bytes). The part holds every other effect and, at a freeze, the rows too.
  1. *Install*: for each row with a placed effect, its stored values (else defaults) into all 128 kits and the scratch kit 128 (never saved). A row without an effect keeps what it holds.
  2. *Arrival in a row*: same identity as the row's: keep the RAM values. Another identity: first fold the row's values into the part under the old identity, then the stored values of the arriving identity (else defaults) into all kits. A row that holds the arriving identity too (parked) is folded and cleared in the same way: an effect holds one row, the lowest at an install, the one it arrives in after. Fold fails with `Full` (absent allowance below): the values are dropped from RAM, and the arrival returns the effects that were not kept. **The caller must show the toast `FX DATA NOT KEPT: <NAME>` for each of them, at that moment, never at a save.** **The last saved `.dkp` still holds that effect's entry until the next save replaces the part**, so loading the project again (or a restart before the next save) brings the saved values back; only the edits made since that save are lost.
  3. *Before freeze*: every row's values (placed or parked) are written into the part by identity, placed rows first, at the first tick pass after a successful save exit, with no wait for the listing (see B). Every effect is handled: an entry is written whole or left as it was, and the result names the effects that were not kept (`Full`); the part is saved with what fits. **The caller must show `FX DATA NOT KEPT: <NAME>` for each effect named, and log one `PROJECT_PART_FULL`.** A part that is foreign (another version, or malformed) is reported once as `Foreign` and never changed.
  4. *Install* reports a foreign part too (`Foreign`), and the kits get the defaults. **The caller must tell the user at the load (`PROJECT DATA IGNORED`).**
- **Clear, copy, paste with the effect absent** follow the RAM row: a cleared kit stays cleared (init hook), a copied kit carries the parked values (a kit copy is a `memcpy` of the whole kit, finding 121 section 5). Only effects that are not in any row (second and later absent ones) are by kit index in the part: for them clear and copy while absent do not follow (accepted limit: rare, the effect is not on the card, and the part cannot see kit operations).
- **Stock loads a kit in place: Reload kit, Reload pattern and the undo of a paste** (finding 236 section 8, measured on both devices). A paste copies the whole kit (`memcpy`), our values included, as a kit copy does: the destination follows the copy, and the next save stores that. **Undo is not a copy back**: stock reads the kit's record from the temporary slot file on the card (the routine of Reload kit, `0x40044536`; the same card read and the stock loader, DT2 `0x400daf54`, DN2 `0x400dcef0`) and runs the loader in place. The loader writes stock's own fields and never ours, so ours keep the pasted values unless the hook gives them back. The record is not made at the paste and it holds none of our values (nothing writes them any more): the spare halfwords are not a source.
  - **Rule (owner: fx, one hook, no device name).** When the stock loader runs in place on project kit `k`, the module values of `k` return to the **saved image**: the live part's entry for each row's identity (kit `k`'s bits, else the entry's defaults). `k` comes from the array address (kit base and stride, open point 4); an array outside the project (a fresh kit of Load Kit, a local kit, kit 128) is left to the init hook. One rule serves Reload kit, Reload pattern and the undo of a paste, because stock uses one routine for all three.
  - **How.** The hook `fx_array.load` (`fxp_load`; today it copies the spare halfwords) shrinks to: compute `k`, set bit `k` in a 129-bit set (17 bytes of bss, owner `KitsLoaded` in fx), `jmp` to the stock exit. The next UI pass of fx gives each marked kit its values and clears the set, before `before_freeze` in the same pass. The hook does not touch the project image: it runs on stock's thread inside the loader, and the part window belongs to the project owner's pass. For a few milliseconds the kit holds the pasted values; nothing reads them in that time (the DSP gets stock's indices 25..69 only).
  - **Why not the stock-field-style copy of the kit's own values at the paste (b)** (48 bytes, set aside at the paste, put back when stock's fields are back): stock does not return to the state before the paste (it returns to the state of the last temporary save, so a stock edit made since is lost; the poked `0x1357` of the run did not come back), so the copy would give back values stock itself drops, and it needs a hook at the paste site that does not exist today. Matching "stock's fields are back to what they were" has no fixed point to compare with.
  - **Why the saved image and not the live RAM values (a)** is the same as asking for the state stock restores: stock's own fields return to a saved state (the temporary file: written at boot, at a load and at New), ours to the saved image (the load, then each save). Edits made since the last save are lost for both, by the same stock action. The two states can differ only when the user saved after the load: stock's fields then return to the load-time state and ours to the last saved one; both are valid sounds and the next save stores the pair. How often it matters: it needs an edit and a paste and an undo (or Reload kit) without a save in between; the loss is those edits, which Reload kit and the undo discard on purpose.
  - **Never in a stock file.** The saver (`0x400daf98` and its caller, the kit saver) runs unchanged: no save hook, nothing writes our halfwords to the record (spare bytes keep what the buffer held). The loader hook only writes the RAM array, and only our indices (DT2 1 to 23 and 70, DN2 70 to 93). A paste, an undo and a Reload kit therefore never put a value into a kit or project file.
  - **Cost.** Memory: 17 bytes of bss, no copy of any value. Hooks: `fx_array.load` stays (about 12 instructions instead of about 100), `fx_array.save` goes, `fx_array.init` stays. Time: one pass over at most the marked kits. At a project decode (load, power-on) all 129 bits are set; the install at `LOADED` writes all kits again, so the pass over them is harmless and the set is cleared by the install.
  - **What stays wrong.** (1) Module values edited since the last save are lost at the undo and at Reload kit, as stock's own knobs are. (2) The undo of a paste returns the kit's stock fields to the load-time state (stock's own behaviour **[O]**: not measured with a real edit). (3) A paste of a pattern with its kit copies our values with it: the right result, and undo does not bring back a value the kit never had in the saved image. (4) The import of a kit into a project kit (`0x400e1528`) restores that kit's saved values, not the imported kit's: stock's own file holds none of ours. (5) A kit with no saved values for a row's effect gets the entry's defaults.
- **Reload kit** is the second user of the same hook and rule (above). The order at a project decode: the hook marks the kits the decode loads, the install at `LOADED` writes all 128 kits and clears the set; an import of a container into a project kit marks that kit.

### Unsaved edits at power-off

Facts (finding 236 section 6): stock keeps unsaved edits across power-off: `Project::updateMirror` (`0x400435a0`, vtable slot 17) posts a BgWorker job `FUN_40041b1c` on each project data change that serialises the changed parts (mask from `ProjectDataChangeInfo`) with `0x400df66c` into the arena container `0x4099d698`; the arena is written to the boot record sectors `0x40000`/`0x48000` only by the power-fail path (`0x400efe74`); boot decodes it (`0x400c0d90`). Edits are in RAM only until power-fail: no card write per edit, no UI stall (BgWorker). The mirror slot `0x80` file on the card (sector `0x50000`) is written by `saveProjectToMmc(tempProject)` at boot and at project reload, not per edit. Today's `fx_array.save` hook rides these serialisations, so module fx values survive power-off with the stock edits. With the values only in the `.dkp`, after a power cycle with unsaved edits stock knobs come back but module fx values and module settings go back to the last real save (and a module setting written since then survives only as the device's "last used" record value for keys the project does not hold). Stamp: edits do not change the stock stamp, so the `.dkp` still loads (no mismatch).

Evaluate (A): a **separate working file** `projects/live.dkp` (never a slot's file, so a 0x80 save never touches a slot's `.dkp`; New saves only 0x80). Header: the mirror's stamp and the source slot. Written by the service itself, debounced, because stock gives no write moment: at most one write 5 s after the last change and at most one per 30 s, only while the image or the fx values changed (fx raises a change counter in its tick). Read only at the start when the power-on project is the mirror (the slot byte names a slot whose stamp equals the live file's stamp and the working file's source slot and stamp match); a real save of a slot deletes it; never copied into a slot except by a real save. Covers module settings too. Cost: at most 2 writes per minute of 1 to 16 KiB while editing, none idle (card writes: one `dk_files_create` job each, the existing writer; no UI stall, jobs run on the I/O task); the rules that change: "write only after a successful save, never slot 0x80" gains the one exception `live.dkp` (it is not a slot file), the load rule gains "the working file wins when it matches the power-on state", the invariants in section 7 gain "a working file never replaces a slot file". The values are up to 30 s older than the stock arena (stock serialises at once). **Decision: `live.dkp` is a second step, built after the record part. Until it exists, unsaved fx edits are lost at power-off (the manual says so: module fx values and module settings are saved with Save only), and the stock knobs of the same edits survive through the arena.** [O] the arena's job rate and duration are not measured.

### Save order: a file never holds unsaved edits (B)

Withdrawn: "write the new file first". Under a stamp the slot already has (a repeated save keeps the stamp, finding 236 section 7), a file written before the stock save matches the record exactly, and holds edits the user has not saved: a refused or
failed save, a power-off or a reload of the project would bring them back. Withdrawn earlier: "use an older `.dkp` when slot and name match" (finding 229: it can hand one project another project's data). **A `.dkp` is used only when its slot and its
stamp both equal the slot's record exactly** (two slots can hold one stamp after a save-as, finding 236 section 7).

**Rules** (checked against the measured facts: the live stamp equals the stamp the slot gets, G5; the stamp changes only at New and at a load).

1. **A slot's file holds saved content only.** It is written after a successful stock save and never before, never at a tick, never at the entry of the save. The hook at the exit records `Pending`; the first UI pass after it freezes the part (section C) and starts
   the write, **with no wait for the listing**: the slot (the entry hook) and the live stamp are known. Success is the exit's result: `ports/fw/project.toml` documents the save exit (DT2 `0x40043b1e`, DN2 `0x4004027e`) as D0.b nonzero when the card write succeeded and D3 = the slot, and the hook already reads both (D3 = `0x80` is the mirror save and is skipped). The record's stamp is not used as the test (a repeated save keeps the stamp). A failed or refused save writes nothing, so there is nothing to undo.
2. **A write replaces; it does not append.** `dk_files_create(.., DK_FILE_REPLACE)` writes the data to a new extent and names it with one commit (header B, then header A, `docs/design/digikit-store.md` "Commits and power cuts"): a cut at any point leaves the old file
   whole or the new one whole, never a mix, and a cut before the commit leaves an unnamed gap that the next boot frees. This holds when the writer does not use `DK_FILE_DEFER` (a deferred file is named up to 1 s later, from RAM only) **[O: check the project writer]**.
3. **The bridge.** A load gives the project a new live stamp `L'`; the record of the slot still holds the old stamp `T` until stock saves the slot. In the first pass after the install in which the store is idle (never in the load pass; a load reads one file and writes none)
   the service writes the **saved content it just loaded** once more, under `L'` and the same slot, to the other of the slot's two names (`<number>-<name>.dkp` and `<number>-<name>.b.dkp`; `.` is not in the stock name table, so no project name makes the second one).
   It matches nothing until stock saves the slot: then the record holds `L'`, and a power-off before our write finds the previous saved values, not none. No bridge when the load used no file.
4. **A second save keeps the stamp.** The existing file still matches until the replace (rule 2) names the new one. No bridge is needed.
5. **First save after New and save-as** (and a save into a slot that held another project): the slot has no file for the stamp, so only the time between the stock save and our commit is open (the last row of the table).
6. **Clean-up.** After a successful write the service removes the slot's other file of the same bound project (the superseded `T` file, or the older name), as section 5 says: removed, not archived. Files of other stamps that are not the bound project's keep the archive rule of section 5.
7. **A load takes the file whose slot and stamp both equal the record.** When a cut left two matching files (same stamp, the clean-up not done), the higher write counter wins and the other is removed.
8. **The working file `live.dkp`** (section "Unsaved edits at power-off") is the only file that holds unsaved edits. It is never a slot's file and never matches a record.

**What the user gets after the restart** (stock slot content and module values; `C0` the content of the file loaded, `C1` and `C2` the contents of the next saves, `S0`, `S1`, `S2` the stock content of the slot). A cut inside the stock write is stock's own risk (a torn slot); the row says
what we add. "Unsaved" edits of stock's knobs come back from stock's own arena (section "Unsaved edits at power-off"); module values do not.

| State | Cut before the stock save has ended | Cut after the stock save, before our write | Cut after our write (clean-up not done) | Failed or refused stock save | Reload project |
| --- | --- | --- | --- | --- | --- |
| Loaded, edits unsaved. Card: `S0`, file `T`/`C0`, bridge `L'`/`C0` | `S0` + `C0`; module edits lost | after the first save: `S1` + `C0` (the bridge matches the new record: previous saved values) | after the first save: `S1` + `C1`; `T` file removed at the next start | `S0` + `C0` on the card; RAM keeps the edits | `S0` + `C0` (the file whose stamp equals the record), then a new bridge |
| Saved once after the load. Card: `S1`, bridge `L'`/`C1` (the `T` file removed) | as the next row | as the next row | as the next row | as the next row | `S1` + `C1` |
| Saved again (the stamp is unchanged). Card: `S1`, file `L'`/`C1` | `S1` + `C1` | `S2` + `C1`: stock newer than the module values by one save | `S2` + `C2` | `S1` + `C1` (nothing written) | `S1` + `C1` |
| New, first save. Card: no file for the slot | slot as stock left it, no file | **`S1` + no file: the device values** (the only state that loses saved values; the window is the measurement below) | `S1` + `C1` | no file, no slot | not a load |
| Save-as to another slot `S'` (the stamp stays). Card: `S`, file `L'`/`C1`; `S'` has no file for `L'` | `S` + `C1`; `S'` as stock left it | `S` + `C1` untouched; **`S'` + no file** (as New) | `S'` + `C2`; `S` + `C1` | nothing written; `S` untouched | `S` + `C1` |

A cut during our write is the "before" or the "after" column (rule 2). A cut between the write and the clean-up leaves two files: rule 7.

**Cost.** Extra card writes: one per load of a project with a file (the bridge, 1 to 16 KiB, in an idle pass; typical size about 100 bytes of part plus the module list). A save writes what it wrote before (one file) and one delete, as before; there is no second write per save.
Memory: none (the bridge is the file the loader just read, re-sent from the live image).

**Measurement once it is built: `save_exit_to_file_ms`.** The time from the save-exit hook's `Pending` to the end of our commit, shown as the elapsed milliseconds in the last field of `PROJECT_SAVED` (now unused). It is the length of the open window (last New and save-as rows). Read on
a Digitone II and a Digitakt II with a part of 0, about 100 bytes and 11 KiB, ten saves each: median and largest. The emulator's card has no real timing; its number says only that no wait is left in the path. Also read: the time from `PROJECT_LOADED` to the bridge's `PROJECT_SAVED`, which must not be inside the load.

### Snapshot moment (C)

The hook only writes `Pending` (section 3), so the snapshot is taken at the first tick pass after a **successful** save exit (a UI pass, milliseconds), without the 2 s wait for the listing that section 3 queues today (the stamp is the live one, rule 1; the wait stays only
if the exit's result cannot be read). Edits made while stock wrote the card (seconds) are not in the file (they were not saved); the freeze is of the kits as they stand in that pass, so a module value changed in the gap is in the file and not in the stock file: those values differ by
those edits only. Running fx code inside the hook (BgWorker thread) is not proposed.

### Room (D)

**Budget of the 16 KiB image in the worst case.** "est." marks an estimate; the other values are counted from the formats.

| Part | DT2 (2 send slots) | DN2 (1 send slot) | Note |
| --- | --- | --- | --- |
| File header | 42 | 42 | counted |
| Module list | 1152 | 1152 | est.: 32 modules at 36 bytes (1 + 31 id + 4 hash); the list has no cap |
| fx knob values, 3 placed effects, all 128 kits turned | 6979 | 6979 | counted: 1 + 3 x 2326; this is the reserve |
| fx send amounts for each kit (later) | 4600 | 2300 | est.: about 2.3 KB for each send effect, with the send slots of `devices/*.toml` (`[limits] send_slots`) |
| fx routes (later) | 120 | 120 | est.: about 40 bytes for each of 3 effects |
| User shortcuts at project scope (later) | 1024 | 1024 | est.: up to 198 bytes for each changed module, 1 KB planned (from the shortcuts session; not built or approved) |
| **Sum of the parts above** | **13917** | **11617** | |
| **Left for the settings of modules** | **2467** | **4767** | 16384 less the sum |

The worst case fits, but not by much: on a DT2 about 2.4 KB is left for all module settings. A module setting is refused with `DK_E_SET_FULL` when it does not fit, so a project with many modules that keep large settings can reach the limit before the fx table does. The reserve for the placed effects is kept free first, so the fx values are never the part that is refused at a save. If the send amounts or the shortcuts grow, the 16 KiB image must grow (each KiB costs 3 KiB of bss in the project service).


What sets 16 KiB: `format::AREA = 16384`, the `used` field and the one `FileBuffer`; each KiB more costs 3 KiB of bss (live image, frozen image, buffer) and one more KiB written at every save; the sector size of the store limits the write time (not measured **[O]**). Placed effects must always fit: reserve `1 + 3 x 2326 = 6979` bytes for the three rows inside the image (accounting: the other sections may use at most `16384 - 42 - 6979 = 9363` bytes, a limit that refuses a settings `put` or a module list with the existing codes); the part's absent entries use only what is left of the 11 KiB budget for the part (`11264 - 6979 = 4285` bytes). **Next to three placed effects, one fully edited absent effect fits (2326 bytes); a second one does not (4652 > 4285).** With few turned knobs many fit: at the typical size below (about 80 bytes) the 16-entry limit comes first. An effect that leaves when its fold does not fit loses its RAM values with a toast that names it (above), and its last saved entry stays in the `.dkp` until the next save; a save never drops, it refuses and keeps the last bytes.

Worst case numbers: one effect with all 128 kits edited and all eight values different from the defaults is `1 + 4 + 1 + 1 + 16 + 128 x (1 + 1 + 16) = 2327` bytes (22 bytes of key, known, count and defaults plus 128 x 18, and the part's version byte). Three rows: `1 + 3 x 2326 = 6979`. Typical: a few kits turned (ten kits, two values each) is `1 + 22 + 10 x (2 + 4) = 83` bytes, one turned knob in one kit 27 bytes, a placed effect nobody turned 23 (22 for each further one). Limits proposed, for Em: 16 entries, 11 KiB for the part, reserve for the rows as above.

### Stock paths that rebuild a kit

"Init" = the stock initialiser runs first (our init hook gives defaults); "in place" = the loader writes the existing object and does not touch our halfwords.

| Path | Stock does | Our values | What we do |
| --- | --- | --- | --- |
| Pattern or kit copy, paste (`memcpy` of the kit) | RAM copy | follow the copy (row values, placed or parked) | nothing |
| Undo of a paste | the stock loader in place on a record read from the temporary slot file (measured, finding 236 section 8); **our halfwords stay** | the pasted values unless the hook acts | hook `fx_array.load` marks the kit; the next pass gives the saved image's values |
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
  (0 of the pairs; the positive control is in 127 of 128 kits). A pattern paste copies the source kit whole, our halfwords included; undo is the stock loader in place, which writes only stock's fields (finding 236 section 8; the loader hook gives ours back, bullet "Stock loads a kit in place"). A kit clear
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
5. Whether a service may save at project scope (2b-2) for part 2.
