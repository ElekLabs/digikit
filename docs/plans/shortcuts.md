# Shortcuts service: declared actions, key groups and rebinding

Status: agreed with Em on 2026-12-08; milestone a built on the lane `seq-phase0` (sections 3, 4 and 4a). First user of key groups: the track-solo module ([sequencer](sequencer.md)). Builds on [track-manager](track-manager.md), which introduced the service.

Marks: **[V]** read in code here or built and tested, **[O]** open, **[P]** proposal. Section 1 describes the service before milestone a (`dk_shortcut_add`).

## 1. Today

All facts below are read in the code of this branch **[V]**.

- The service `services/shortcuts` holds one row of the input platform's table `key_subscribers` (`runtime/platform/input/README.md:14-15`). The table has 16 slots. Subscribers run in slot order, and the first one that returns nonzero consumes the key. The service takes its row in `start_in` (`services/shortcuts/README.md:9`).
- The one module export is `dk_shortcut_add(ctx, def)` (`services/shortcuts/dks/surface.toml:5-7`, `sdk/include/dk/platform/shortcuts.h:19-31`). `def` has `id`, `label`, `keys[2]`, `on`, optional `off` and `arg`. A shortcut is: hold `keys[0]`, press `keys[1]` (`shortcuts.h:3`).
- A module registers its shortcuts in `init`, not in `module.toml` (`shortcuts.h:8`, [track-manager](track-manager.md) section 2). The call emits a `shortcut` record (`surface.toml:9-12`). The module claims `bindings` = 1 (`services/shortcuts/dks/module.toml:28`).
- Limits: 4 per module (`services/shortcuts/src/rule.rs:15`) and 16 in total (`devices/digitakt-ii.toml:216`, read by `services/shortcuts/dks/module.toml:33`).
- The key hook decides pass or swallow and queues `on` and `off`. The service's tick calls them in the UI task (`services/shortcuts/README.md:106-107`).
- Clashes: the first owner of a key pair wins. A later module loads with its binding disabled and a `SHORTCUT_CLASH` log (`services/shortcuts/src/records.rs:168`, `shortcuts.h:8-9`). Nothing is shown on screen. Stock firmware combinations are not checked.
- `Q_LIST` lists every binding with its module (`services/shortcuts/src/query.rs:1`).
- A module that calls `dk_shortcut_add` needs the service. Track-manager does it with `extra_services = ["shortcuts"]` (`modules/tool/digikit/track-manager/module.toml:33`).
- The only user today is track-manager. The fixture is `tests/fixtures/modules/shortcut-demo`.

## 2. Separation of concerns

| Part | Owns |
| --- | --- |
| Input platform | Raw keys: delivery to subscribers. Mechanism only. |
| Shortcuts service | Every key binding: clashes, the list, rebinding, the settings that store overrides. |
| Modules | Actions: id, label, default keys. They are called when an action fires. They do not know whether the keys are default or overridden. |

- Any module that wants a key combination depends on the shortcuts service. The sequencer service does not. Only modules that take input do (for example track solo).
- Outside shortcuts: a module with its own full-screen page gets keys while its page is shown (focus, so no clash). Raw `key_subscribers` rows are for services, not for content modules.
- Everything is a module: shortcuts is itself a service module. The dependency is module to module, and the loader resolves it.

## 3. Declared actions [V] (built in milestone a)

A module declares its actions in `module.toml`. The module owns the action (id, label, callbacks); the shortcuts service owns the binding (which keys trigger it).

```toml
[[shortcut]]
action = "solo"
label = "Solo track"
default = { hold = "NO", press = "group:track" }
```

- Patchkit (`packages/patchkit/src/shortcut_decl.rs`, `ShortcutDecls`) checks the declaration when it loads the manifest: at most 4 actions, a unique action id (lower-case letters, digits, `-`, `_`), a label of 1 to 23 printable characters, a hold key and a press that is a key or `group:<name>`. `patchkit gen` then resolves the press on each device the module's `ports` name and refuses, per device, a group that is unknown or has non-consecutive keys, a hold key inside the press range, and two actions that share a hold key and a press key. The range may differ between devices (`group:track` is 16 keys on DT2 and DN2 and 12 on Syntakt); the constant carries one entry for each.
- Key labels are the logical key names of `[keys] order` in `sdk/sdk.toml` (`NO`, `TRK`, `TRIG1`; spaces and case do not matter, `TRIG` is the page key). Groups are the `[[group]]` tables of the device's keys file; every device has `track` (the 16 trig keys on DT2 and DN2, the 12 track trig keys on Syntakt).
- `patchkit gen` writes one constant per action into the module's generated header, the way `module_ids.h` already carries machine and record ids: `DK_SHORTCUT_SOLO`, a `dk_shortcut_def`: the hash of the action id, the label and up to four `dk_shortcut_keys` entries, one per target device: the id the runtime reports for the device (`[digikit] id`), the hold key, the first press key and the press count. At bind the service picks the entry of the device it runs on (`BindingLayers::module_default`, the one place that does). A device with no entry gets no binding: the call returns 0 and the module loads, as for a key the device lacks (`lacks_key`); nothing is recorded, so `Q_LIST` does not show it. The `.dkm` header table has no new entry: the header is for file format and module info.
- At run time the module opens the service and binds callbacks: `dk_shortcuts_open(ctx, &sc)`, then `dk_shortcuts_bind(sc, &DK_SHORTCUT_SOLO, on, off, arg)`. The callbacks are `dk_shortcuts_action_fn`, `void (void *arg, uint32_t index)`: `index` is 0 for a single key and 0 to n-1 within a group, for `on` and `off` alike. The handle is the module's (a bind from another module's code is refused, `E_CONTEXT`); a busy owner is `E_BUSY`. Every code is in `sdk/sdk.toml`. This replaced `dk_shortcut_add` (a clean break; the shortcuts surface went from 0.10.5 to 0.11.0).
- The `shortcut` record is now: action hash, label (24 bytes), hold key, first press key, press count, `on`, `off`, `arg` (60 bytes with its header).

## 4. Key groups [V] (built in milestone a)

A binding's press is a range of logical keys: the first key and a count (`KeyRange`, `runtime/core/sdk/src/key_range.rs`: `single`, `contains(key) -> Option<index>`, `overlaps`, `is_valid`; the one range rule the binding table, the record rule and the tests share). A single key is a range of 1.

- While the hold key stays down, each press of a key in the range calls `on` again with its index, after the `off` of the earlier press (every `on` has its `off`). `off` runs when the pressed key or the hold key is released. The hold key is never swallowed; presses in the range are, as the second key was.
- A group binding counts as 1 toward `bindings` and the limits of 4 per module and 16 in total.
- Clash: the same hold key and overlapping press ranges (`KeyPair::clashes`, the one clash rule). The first owner wins; the other module loads with the binding disabled and a `SHORTCUT_CLASH` log, as before.

## 4a. Layers [V] for the first layer, [P] for the rest

The service resolves a binding through an ordered list of layers (`BindingLayers::resolve(action, default) -> KeyPair`; the module default itself is chosen for the device by `module_default(device_id, entries)`, `services/shortcuts/src/binding_layers.rs`); the first layer with an answer wins. Milestone a has one layer, the module default. Device overrides (section 5) and an exported layer are further layers in the same list; resolution stays in that one owner.

**Later, design only:**

- *Layer export:* the service exposes its resolved layers, so another module can supply a layer (for example per-project bindings) without owning the key table.
- *Project shortcuts bridge:* a small module that reads the project's settings overlay and offers its overrides as a layer, so a project can carry its own bindings. The project service's overlay covers module settings only today (section 5); the bridge is not planned until a project needs it.

## 5. Overrides as settings [P]

- The user's choice is a setting owned by the shortcuts service, one key per binding: `shortcuts/<module id>/<action id>`.
- Services write settings through the core. That is device scope (`runtime/core/src/rs/src/settings.rs:391` and `:811`; see [architecture](../ARCHITECTURE.md), settings owner and scope). A binding is therefore the same in every project.
- Active bindings = the declared actions of the loaded modules, with the saved overrides applied.
- A module that is not loaded has no active binding. If no loaded module needs the service, the service is not loaded and the keys behave as stock.
- The overrides of a removed module stay dormant. They apply again when the module is reinstalled.
- They use settings space. The settings record is 8 KiB (`sdk/sdk.toml:2552-2556`, `docs/findings/63-settings-store.md:25`), keys up to 47 bytes and values up to 1024. The UI lists "saved keys for modules not installed" with a clear action.
- Per-project bindings are possible later through the project service's settings overlay. Today it covers module settings only (`runtime/core/src/rs/src/package/settings_overlay.rs:1-9`, `services/project/dks/src/glue/scope.rs`). Not planned now.

## 6. Clashes

- Until the user resolves one, the first owner wins (deterministic, selection order). The other action is inactive and marked.
- Plan time: declared actions let the transfer panel warn before install.
- Device: a SHORTCUTS row owned by the service in the stock SETTINGS list, as the fx service owns FX ROUTING (`docs/ARCHITECTURE.md:103`). It lists modules, actions, current keys and clash marks. The user picks new keys there.
- Workbench: the same list through `Q_LIST`.
- Stock firmware combinations: each device has a sibling data file `devices/<device>-keys.toml` (next to `<device>.toml` and `<device>-leds.toml`; its own file so a change to it invalidates only the Nx tasks that read it) with one `[[combo]]` per combination the firmware uses: `hold`, `press` (a key label from the LED file, a group such as `TRIG 1-16`, or an encoder turn), `action`, `context` (`global`, `page:<PAGE>` or `mode:<MODE>`), `source` (`fw` with evidence, or `manual`) and a mark. The list comes from the firmware first (the UI key handlers, through the firmware query tools) and from the public user manuals where the firmware does not settle it cheaply, in our own words.
- Using it: the planner and the transfer panel warn when a module's declared default takes a stock combination; the SHORTCUTS list marks such actions; the service does not bind a `global` stock combination unless the user picks it. A `page:` or `mode:` combination gives a softer warning, because shortcuts have no page context yet.

## 7. Milestones

| Step | Content |
| --- | --- |
| a | **Built** with sequencer milestone 1: `devices/<device>-keys.toml` for DT2, DN2 and Syntakt, key groups (`track` on every device), `[[shortcut]]` declarations (section 3), `dk_shortcuts_open` and `dk_shortcuts_bind`, `BindingLayers` with the module default. At pack time patchkit reads the keys files (`StockKeys`, `packages/patchkit/src/stock_keys.rs`) and warns for each declared default that takes a stock combination: hard for a `global` one, soft for a `page:` or `mode:` one (a warning, never an error). The track-solo module's default (hold NO, press `group:track`) takes none. |
| b | Overrides as settings, and the device SHORTCUTS list with clash and stock marks and rebinding. |
| c | The workbench list and the plan-time clash and stock warnings. |
| d | The page and mode combinations completed and checked on the firmware. |

Open items:

- [O] Which stock combinations each device uses: drafts in progress (firmware first, manuals second).
- [O] Whether `on` and `off` keep their task (the UI tick) for key groups.
