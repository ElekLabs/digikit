# shortcuts service

A service of the digikit runtime that owns the key bindings of modules' actions. The plan is [shortcuts](../../docs/plans/shortcuts.md).

## Owns

The held keys, the active binding and a waiting capture (`ChordMatcher`), the key mode of one module (`KeyMode`), the one table of key bindings derived from the core's lists (`KeyBindings`), and the calls the key events decided on
and the UI pass has not made (`PendingCalls`). It has no record kind, no setting and keeps nothing for a module.

## Offers

A module declares what it offers in two const tables, `dk_module_actions` (an action: id, label, kind,
callbacks; `sdk/include/dk/platform/actions.h`) and `dk_module_bindings` (what controls an action by default, such as a key chord; `sdk/include/dk/platform/bindings.h`), and calls nothing:

```c
static void open_page(void *arg, uint32_t index);

const dk_action_def dk_module_actions[] = {
    {.size = sizeof(dk_action_def), .id = "mantra", .label = "Mantra page", .kind = DK_ACTION_TRIGGER, .on = open_page},
};
const uint32_t dk_module_actions_count = 1;

const dk_binding_def dk_module_bindings[] = {
    {.size = sizeof(dk_binding_def), .target = "mantra", .source = DK_SOURCE_KEY,
     .code.key = {.hold = DK_KEY_TRK, .press = DK_KEY_PAGE}},
};
const uint32_t dk_module_bindings_count = sizeof dk_module_bindings / sizeof dk_module_bindings[0];
```

A module uses the service through the `dk_shortcuts_*` calls (`sdk/decl/imports/shortcuts.toml`) and changes keys with the runtime's `dk_bindings_*` calls
(`<dk/platform/bindings.h>`): the service stores nothing. A `dk_shortcuts_*` call from an action that the service itself fired finds the owner busy and returns `DK_E_BUSY`
(`dk_shortcuts_revision` returns 0); call it again from the view.

`patchkit pack` reads both tables from the built module and lists their symbols and counts as exports in the file's header table (`dk_module_actions`, `dk_module_actions_count`,
`dk_module_bindings`, `dk_module_bindings_count`; a table without entries has none); a non-empty key binding table gives the module a hard need on this service. The runtime core reads and
checks the tables (the one reader, `runtime/core/src/rs/src/package/bindings/`; a damaged table refuses the module); the service reads none of them. It asks the core (`CoreApi::bindings_revision`,
`bindings`, `actions`, `action`, `fire`), keeps one table of key bindings derived from those reads, and rebuilds it when the revision has moved, at its tick only (the key walker reads nothing; a call queued from the old table is dropped at the tick when its target is gone or loaded anew). A binding is a hold key
and a press range: one logical key or a group of consecutive keys (the 16 track keys), and the callbacks get the index of the pressed key. Key names are the SDK's (`DK_KEY_*`, `DK_KEY_TRIG(n)`), not
panel codes; a key group is resolved by the device profile (`DeviceProfile::key_group`, from `devices/*-keys.toml`).

## The key mode

Keys that count only for a time, such as YES and NO while a module edits over the firmware's page: `dk_shortcuts_mode_begin` with a constant table of keys and calls,
`dk_shortcuts_mode_end` (`<dk/platform/shortcuts.h>`, since 0.13.5). They are not actions: no list shows them and no other source operates them.

- One mode at a time; a second module is refused (`DK_E_BUSY`). The service ends it when its module unloads or is loaded anew.
- While it is on, the service takes each key of the table from press to release, before every binding, and only while the firmware's main page is on top (the parameter
  page under the help bubble, `dkrt_view_stack::view_under`, the rule of LEARN of the midi service) and no key outside the table is held: a menu, a popup, a
  question, a module page, FUNC + YES and TRIG + YES keep the key. A module's overlay (not opaque) does not count. All other keys go their way.
- A taken key is still held for the bindings, so it can be the hold key of a combination: with YES in the mode, YES + TRIG fires its action.
- The calls wait for the UI pass in the same queue as the actions, so the module hears keys and actions in order.
- The mode is a cell of its own (`Shared<KeyMode>`), not a field of the owner: a module begins and ends it also from a call that the service fired.

## A question of the firmware

While the firmware's confirm or choice window is on top, no binding that holds or presses YES or NO fires (`Precedence::keeps`): the question gets its answer. What
is on top is read at the press of the hold key and kept for the chord, as the module page is. The window is known by the vtable of its `make_shared` block, which
stands before the view under the help bubble (`dks/src/firmware.rs`).

## Limits

All loaded modules together declare at most `[limits.max] shortcut_bindings` (16) default key bindings and `shortcut_actions` (32) actions; the runtime core refuses a module past either at its
load, and the service's table and list hold that many. 16 calls wait for the UI pass at once (`PENDING_MAX`); a further one is dropped. It takes one row of `key_subscribers`
(`[[service.uses]]`). It declares no `[[service.resource]]` yet (`tools/lint/service-pools-baseline.json`).

## Firmware

No hook and no patch. The routine the platform's key walk calls (`dks/src/hooks.rs`) reads the words of the firmware's `KeyEvent` (`cf.input.site.key_event_walk`,
`ports/fw/input.toml`), and `dks/src/firmware.rs` asks core/ui for the module page on top (`ui_scope_info`), and for the key
mode it reads the view stack of the Brain with the classes of the help bubble and the parameter page, the block vtables of the two question windows and the key state
(`[object.externs]` of `dks/module.toml`).

## Needs

The shared platform table `key_subscribers` of `core/input` (without a free row the service does not start), and the runtime core's lists of actions and bindings.

## Layout

One owner object, its parts beside it, no statics. A new service starts from the template ([the standard service](../../docs/design/service-standard.md)).

```text
src/shortcuts.rs  the owner `Shortcuts` (the shell): private state, `Provider` (start_in; no attach or detach), `refresh`, `Ticker`;
                  `subscription.rs` takes the service's row of the shared table `key_subscribers`
src/bindings/     `KeyBindings` (the derived table: `refresh` reads it again from the core, `bind`; the first owner of clashing keys keeps the binding; the UI pass fires a binding's action with `CoreApi::fire`)
src/module_calls/ the calls a module makes (`dk_shortcuts_*`, `<dk/platform/shortcuts.h>`): typed structs, the UI task check and the size check; `listing.rs` is the list of actions as it is now (`entry.rs`: each under its module's name, with whether it takes a key group); `check_result.rs` answers `dk_shortcuts_check`, which gives what a capture would find about keys without one (`key_verdict.rs` is that rule for both); `capture.rs` lets only the
                  module whose page is on top capture, and only that module reads or ends the capture
src/chords/key_mode.rs `KeyMode` (the pure decision: what a press and a release are to the mode)
src/pending_calls.rs  `PendingCalls`: the calls that wait for the UI pass (`defer` in the key hook, `run` in the pass)
src/core_lists.rs, src/paged.rs  the core's lists of actions and key bindings, a few rows at a time
src/chords/       `ChordMatcher` (the held keys and the active binding: `press`, `release`, `follow`), `Capture` (the next chord, taken instead of fired while it waits: `start`, `cancel`; one chord or `NO` ends it; the matcher owns it), `KeyState` (which keys are held), `KeyFlags` (the flags of a firmware key event, `classify`), `Precedence` (what may fire at a press: a modal page, the focused control's chords, the page's bindings, then the global ones; docs/plans/shortcuts.md 8.8c)
src/page/         `TopPage`: the module page on top, as core/ui answers it (`ui_scope_info`); the file's `KeyRoutine::top_page` asks for it, once per press that could complete a binding
(dkrt-sdk) key_range.rs  `KeyRange`: the press keys of a binding (first key and count); the one range rule (`contains`, `overlaps`, `is_valid`)
(dkrt-sdk) key_pair.rs   `KeyPair`: the hold key with its press range; the one clash rule (same hold key, shared press key)
src/lib.rs        docs, `mod` and `pub use` only
dks/              the service file: `lib.rs` (the `service!` call: part `Tick`, no record kind; the exports are `gen_exports.rs`), `exports.rs` and `exports/` (the `dk_shortcuts_*` exports: the owner and the pointers, nothing else), `hooks.rs` (the key routine), `firmware.rs` (its address, and core/ui's page on top)
tests/            host tests over `FakeCore`, which lists the modules of `tests/support`: `state.rs` (key presses and what is fired), `derived_table.rs` (rebuilds, clashes, reload), `key_bindings.rs`, `chord_matcher.rs`, `page_scopes.rs` (page-scoped shortcuts: on top, covered, modal, the focused control's chords, clashes per scope),
                  `capture.rs`, `module_calls.rs`, `subscription.rs`, `file.rs` (the file's key hook over the owner cell: swallow, UI task, refused inside a call, no owner; the part it adopts); `contract.rs` (the shared suite, one test for each case on each device of `[targets]`) with `fixture/mod.rs`; device test in `tests/device`.
                  `fixture/mod.rs` and `file.rs` compile `dks/src/lib.rs` into the test by path (the file has its own cargo workspace, so it cannot be a dependency)
```

Calling the module: the key hook only queues (`defer`), the UI pass (`Ticker::tick`, early phase) fires each queued call with `CoreApi::fire`, in task context. The core enters the
module (`current_source()` is the binding's module inside the callback, so a callback may use builder calls such as the sequencer's) and runs nothing for a target that is gone; the service drops a call
made for an earlier load of the module's file (`CoreApi::load_generation`). The service holds no function pointer of a module.

What goes where (copy this split):

- The owner holds all state as private fields: no `static mut`, no lock. The file's cell (`DK_SVC_OWNER`, made by `service!`) holds the one instance: `Provider::start_in` makes it in
  the file's `init`, `Provider::stop` ends it in `fini`. The cell is `.bss` (zeroed bytes plus a live flag), and the state is made and dropped where it lives: a service with
  a large state overrides `Provider::start_in` to write it into the slot (here one zero fill; a copy of the value `start` returns would pass through the stack), and `stop`
  takes `&mut self` and the cell drops the value in place. A hook or a builder call in `dks/` reaches it with `DK_SVC_OWNER.with(|s| ...)`; a call before `start` or after
  `stop` gets `None` and answers as "no service" (the hook passes the key, the builder call returns `E_CONTEXT`).
- `service!(Owner, "shortcuts", &[], parts = [Tick], ...)` lists the parts the owner adopts, in one place: the shared suite reads them from the row
  (`file::dk_svc_row()`), it does not list them again. `Provider` is always there. A part is a trait the owner
  implements (`Records`, `Ticker`); `attach` and `detach` keep what a module gives a service (this one keeps none).
- `Provider::can_stop(&self, core)` names no consumer: a service refuses a take-down for every module or for none (no shipped service refused per owner before the provider contract).
- No device facts in the crate: the key codes and flag bits come from the device profile (`DeviceProfile`) that `core.device_id()` names.
- A builder call that is a thin wrapper over a free function is generated; one that must reach the owner is hand-written in `dks/src/builder.rs` and named with
  `wrapper = "builder"` in `sdk/decl`.
- A service marks its own SDK calls: a `wrapper = "builder"` entry in `sdk/decl` is allowed in the service's own section (the service writes its export in `dks/src/builder.rs`); no
  other service or the runtime names it.
- An owner that needs device-only SDK functions (calls that exist only on the ColdFire) is `Owner<H: Host>` in the service crate: `Host` is a trait of the crate that names those
  calls, the file in `dks/` implements it with the real calls and the crate's tests implement it with a fake. The trait impl for a foreign type has to sit where the type or the trait
  is local (Rust orphan rule), so the real host lives in `dks/` and the fake in `tests/`; `services/project` is the example (`Project<H>`, `DkHost` in `dks/src/glue/host.rs`).
- A provider with no record kinds has no `src/records.rs` and no `pub mod records`/`slots` (`patchkit-tools service-check` accepts it when the manifest gives it no kind and `service!` uses
  `parts = [...]`): its parts (`Dsp`, `Tick`, ...) sit beside the owner, and `service!` takes `&[]` for the kinds. A provider with kinds keeps `records.rs`, `pub mod records` and
  `&KINDS_<NAME>`. A provider with no `provided` imports leaves out `exports`: `service!(Owner, "name", &[], parts = [...], hooks = [...], fills = [...])`.
- Tests: logic in `state.rs` over `Shortcuts::new()` or `Provider::start_in`; what comes and goes in `derived_table.rs` over one owner per test and a `FakeCore`; the shared
  suite is `contract.rs` (`service_contract!`; the fixture reaches the started owner with `subject`).

- A failed start leaves nothing to drop: write the state fully before returning `Ok`, or return `Err` without partial state (the cell stays empty and `stop` never runs on it).

Re-entry (every service):

- Every call into the owner runs under its busy state: the part functions of the tables (through the `Enter` guard that `service!` gives them, `Owner::enter` and `Owner::leave`),
  `DK_SVC_OWNER.with` and `DK_SVC_OWNER.post`. While one runs, a second `&mut` to the object is never formed: a nested `with` or part call is refused
  (`None`, or the part's refusal such as `E_BUSY`; counted in `DK_SVC_OWNER.refused()`). The test of the flag and every change of the queue happen with interrupts masked
  (`dkc_irq_mask`, the import `lfo` uses for its shape table), so a task switch or an interrupt cannot fall between the test and the set.
- A callback that must still reach the object (a pool event fired by a foreign call) is an event. The service adopts the part
  `Reentry` (`parts = [.., Reentry]`): `type Event: Copy`, `const QUEUE: usize` (how many wait) and `fn apply(&mut self, core, event)`. The callback calls
  `DK_SVC_OWNER.post(event)`: idle, it runs at once; busy, it is queued and `Owner` runs it after the outer call returns, in order, in the same task, before the owner is idle.
  A full queue is `Post::Full`, counted in `refused()`, never silent. No heap: the queue is `N` slots in the cell. A service with no such callback adopts nothing and pays one flag.
  The shortcuts key hook is not one: it calls `DK_SVC_OWNER.with`, so a key that reaches it while a call of the service runs (only by re-entry in the UI task: a module's callback
  that reaches the key walker; interrupts and the job task never call it) is refused and counted in `refused()`. The stock walker gets the key and the service never sees it, as
  when the nested access answered `None` before the guard existed; shortcuts adopts no `Reentry`.
- A foreign call that fires callbacks into the owner is made before the owner is entered: `Ticker::pre_tick(core, phase)` (no `&mut self`) runs first in the table's tick function, so
  the events it posts run at once, in order, ahead of the tick that depends on them. The step runs also when the owner is not live (before `start`, after `stop`): its events then
  meet `Post::NoOwner` and are dropped, and the tick is refused (`svc-rt` test `the_pre_tick_step_runs_before_...`).
- The busy flag is for calls into the object. Another task's work (the I/O or job task) never goes through the owner: a job works on state of its own in a static of the file
  (a cell outside the owner) with a one-word phase handoff (`Idle`, `Posted`, `Running`, `Done`: the UI task touches it in `Idle` and `Done`, the job task in `Posted` and `Running`),
  and its end reaches the owner as an event or not at all (`services/project`: `StoreJob`; `services/samples`: `PeakJob`).
- A service file's wiring is checked by `dkrt_test_support::contract::row_is_guarded`: a part call through the file's row while a hook holds `DK_SVC_OWNER.with` is refused and counted.

Shared tables across tasks (a call that must answer at once from any task):

- The owner's guard refuses a call that arrives while another call of the service runs (`E_CONTEXT`, or the part's refusal). That is right for a call that needs `&mut` to the object. It is
  wrong for an export that a module calls from the MIDI task or from a callback in the UI task and that has an answer ready: add an entry to a table and read it back. The guard
  would refuse it exactly when the UI task is inside a tick or a window, which is when the MIDI task runs.
- Such a table is not a field of the owner. It is a `Shared<T>` (`dkrt-svc-rt`, defined in `dkrt-abi`): a static of the service file next to `DK_SVC_OWNER`, and `with(core, |t| ..)` runs a
  closure with interrupts masked (`CoreApi::irq_mask`), so no task or interrupt runs meanwhile and the one `&mut T` cannot overlap another. A nested `with` on the same cell panics.
- A section is short and bounded: a fixed number of steps over fixed-size data (a scan of a small table, a copy of a path). No I/O, no call out, no allocation, no waiting. State the
  longest section in the service's README. Heavy work stays in the owner and the job path, which read the table in one short section and write the result in another.
- A call writes its result into the table at once (the status it leaves is what its result says, and what the next call reads: read your own write) and leaves a request for the owner.
  The owner takes the requests at the start of its tick and applies them to its state machine, so the machine changes in the UI task at the place it always did. The owner publishes its
  view (status, data of a finished entry) back into the table after its tick, except for an entry with a request waiting: the newer request wins.
- A service file answers "no service" from such an export with `DK_SVC_OWNER.is_live()` (the cell has no object before `init` and after `fini`), as `with` answers `None`.
- A single word is a smaller case: the owner publishes a copy (`services/project`: `DK_STATUS`, set at the end of each entry that can change it) and the export reads it in a section.
- Examples: `services/samples/src/pool/table.rs` (the pool table: `dk_sample_pool_add`, `_set`, `_clear`, `_status`, `_info`, `_path`) and `services/project` (`dk_project_status`).

Steps for a new service:

1. The owner file `src/<name>.rs`: private state, `Provider` (`start_in`, `detach`) and the other parts in one `impl` block each.
2. The parts the owner adopts (`Records`, `Ticker`, ...), listed once in the `service!` call.
3. `src/records.rs` (and `src/rule.rs`) when the service owns record kinds: begin, commit, check, apply, and the free `validate` for `patchkit-tools records --problems`. A service that needs what modules declare in tables
   (as this one does) needs none: the core reads the tables and the service asks it (`CoreApi::actions`, `bindings`).
4. `src/builder.rs` when modules call a builder function that must reach the owner: `wrapper = "builder"` in `sdk/decl` and a hand-written export in `dks/src/builder.rs`.
5. The service file in `dks/`: `service!`, hooks and exports reach the owner through `DK_SVC_OWNER.with(...)`; answer "no service" on `None`.
6. The shared suite (`service_contract!` and `tests/fixture/mod.rs`); state and attach tests beside it.
7. `patchkit-tools service-check` on the file, then `patchkit objdiff` against the old object (explain every differing function; compare section sizes).

How it works:

- The core lists the bindings in module load order, so the first owner of keys that clash (the same hold key, a shared press key) wins: a second module that asks for them gets a clash log
  (`SHORTCUT_CLASH`, when the clash appears or its keeper changes) and its binding is not active. Bindings of other sources (CC, NRPN, note) are not asked for. All modules together declare at most `[limits.max] shortcut_bindings` default
  key bindings (a group counts as one, a clashed or inactive one too) and `shortcut_actions` actions: the core refuses a module past either at its load (`BINDINGS_REFUSED`, `E_TABLE_FULL`). The user's
  keys come first in the core's list and are not admitted that way, so the list can pass the table, with the user's rows alone too: every row past it does not fire, is logged (`SHORTCUT_NO_ROOM`)
  and `dk_shortcuts_list` marks its action.
- A binding whose key the device has no panel code for, or a key group the device lacks, is kept but inactive (`SHORTCUT_INACTIVE` is logged); it works on a device that has the key.
- The hook sees every key event before the stock firmware. The hold key is never swallowed (the firmware needs it). When a press key completes a binding, that press,
  its repeats and its release are swallowed, so the stock screen never sees them; every other event passes, so [TRK]+[TRIG] still selects a track. While the hold key stays down, each further
  press of a key in the range fires `on` again with its index, after the `off` of the earlier press.
- The hook does not call modules. It queues `on(arg, index)` (when the binding completes) and `off(arg, index)` (when the pressed key or the hold key is released); the service's tick runs the queue in the UI task,
  in the early phase only.
- When a module unloads or is loaded anew the revision moves. The rebuild leaves nothing of the old file: an active binding of it ends without `off` (its code is gone), a capture for it ends, and
  its queued calls are not fired.

The neutral crate exports only `dk_module` and names no firmware; the hook and the site come from `ports/fw/input.toml` and the port files.
