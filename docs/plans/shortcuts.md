# Shortcuts service: declared actions, key groups and rebinding

Status: agreed with Em on 2026-12-08. First user of key groups: the track-solo module ([sequencer](sequencer.md)). Builds on [track-manager](track-manager.md), which introduced the service.

Marks: **[V]** read in code here, **[O]** open, **[P]** proposal.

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

## 3. Declared actions [P]

A module declares its actions in `module.toml`. Patchkit packs them into the header like other declarations. The planner, the transfer panel and the workbench then see clashes before install. At run time the module binds callbacks by action id.

```toml
[[shortcut]]
id = "solo"                  # unique in the module
label = "TRACK SOLO"
keys = ["TRK", "TRIG*"]      # hold TRK, press any key of the group TRIG*
```

The key names and the group syntax are open. `dk_shortcut_add` stays for the callbacks (bind by id) until the declaration form replaces the record path.

## 4. Key groups

A binding whose second key is a group. The first group is the 16 track/trig keys. The callback gets the index of the key pressed.

The track-solo module needs this: hold a key, press any track key. One pair per binding with 4 bindings per module (section 1) cannot express it. Key groups are built in the first sequencer milestone ([sequencer](sequencer.md)).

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
| a | With sequencer milestone 1: `devices/<device>-keys.toml` for DT2, DN2 and Syntakt (at least the global combinations), key groups, and `[[shortcut]]` declarations checked against the stock list. The track-solo module's default keys are chosen against it. |
| b | Overrides as settings, and the device SHORTCUTS list with clash and stock marks and rebinding. |
| c | The workbench list and the plan-time clash and stock warnings. |
| d | The page and mode combinations completed and checked on the firmware. |

Open items:

- [O] Which stock combinations each device uses: drafts in progress (firmware first, manuals second).
- [O] Whether `on` and `off` keep their task (the UI tick) for key groups.
