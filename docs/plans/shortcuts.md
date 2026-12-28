# Shortcuts service: declared actions, key groups and rebinding

Status: agreed with Em on 2026-12-08; milestone a built on the lane `seq-phase0` (sections 3, 4 and 4a); steps 1, 2a and 2b of section 8 built (the service binds from the const tables of a module; `[[shortcut]]`, `dk_shortcuts_open` and `dk_shortcuts_bind` are gone). First user of key groups: the track-solo module ([sequencer](sequencer.md)). Builds on [track-manager](track-manager.md), which introduced the service.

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

**[C]** Decided 2026-12-14: the declaration moves from `module.toml` to a const table in C (8.8); the `[[shortcut]]` text below describes milestone a as built and goes with step 2b of 8.13.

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

The service resolves a binding through an ordered list of layers (`BindingLayers::resolve(action, default) -> KeyPair`; the module default itself is chosen for the device by `module_default(device_id, entries)`, `services/shortcuts/src/bindings/binding_layers.rs`); the first layer with an answer wins. Milestone a has one layer, the module default. Device overrides (section 5) and an exported layer are further layers in the same list; resolution stays in that one owner.

**Later, design only:**

- *Layer export:* the service exposes its resolved layers, so another module can supply a layer (for example per-project bindings) without owning the key table.
- *Project shortcuts bridge:* a small module that reads the project's settings overlay and offers its overrides as a layer, so a project can carry its own bindings. The project service's overlay covers module settings only today (section 5); the bridge is not planned until a project needs it.

## 5. Overrides as settings [P]

- **[C] (Em, 2026-12-21):** the bullets below are replaced by section 9: the shared binding list in the system package owns every user change and saves it through `Settings` with an explicit Project or Device scope. Kept as history: ~~The user's choice is a setting owned by the shortcuts service, one key per binding: `shortcuts/<module id>/<action id>`.~~
- Services write settings through the core. That is device scope (`runtime/core/src/rs/src/settings.rs:391` and `:811`; see [architecture](../ARCHITECTURE.md), settings owner and scope). A binding is therefore the same in every project. **[C]** Per project through `Settings`, section 9.
- Active bindings = the declared actions of the loaded modules, with the saved overrides applied.
- A module that is not loaded has no active binding. If no loaded module needs the service, the service is not loaded and the keys behave as stock.
- The overrides of a removed module stay dormant. They apply again when the module is reinstalled.
- They use settings space. The settings record is 8 KiB (`sdk/sdk.toml:2552-2556`, `docs/findings/63-settings-store.md:25`), keys up to 47 bytes and values up to 1024. The UI lists "saved keys for modules not installed" with a clear action.
- Per-project bindings are possible later through the project service's settings overlay. Today it covers module settings only (`runtime/core/src/rs/src/package/settings_overlay.rs:1-9`, `services/project/dks/src/glue/scope.rs`). Not planned now.

## 6. Clashes

- Until the user resolves one, the first owner wins (deterministic, selection order). The other action is inactive and marked.
- Plan time: declared actions let the transfer panel warn before install.
- Device: **[C] (Em, 2026-12-21)** the page is DIGIKIT > SHORTCUTS in the system package (section 9.2), not a stock SETTINGS row. ~~A SHORTCUTS row owned by the service in the stock SETTINGS list, as the fx service owns FX ROUTING.~~ The shape of the page is 9.2, b.3 (2026-12-22).
- Workbench: the same list through `Q_LIST`.
- Stock firmware combinations: each device has a sibling data file `devices/<device>-keys.toml` (next to `<device>.toml` and `<device>-leds.toml`; its own file so a change to it invalidates only the Nx tasks that read it) with one `[[combo]]` per combination the firmware uses: `hold`, `press` (a key label from the LED file, a group such as `TRIG 1-16`, or an encoder turn), `action`, `context` (`global`, `page:<PAGE>` or `mode:<MODE>`), `source` (`fw` with evidence, or `manual`) and a mark. The list comes from the firmware first (the UI key handlers, through the firmware query tools) and from the public user manuals where the firmware does not settle it cheaply, in our own words.
- Using it: the planner and the transfer panel warn when a module's declared default takes a stock combination; the SHORTCUTS list marks such actions; the service does not bind a `global` stock combination unless the user picks it. A `page:` or `mode:` combination gives a softer warning, because shortcuts have no page context yet.

## 7. Milestones

| Step | Content |
| --- | --- |
| a | **Built** with sequencer milestone 1: `devices/<device>-keys.toml` for DT2, DN2 and Syntakt, key groups (`track` on every device), `[[shortcut]]` declarations (section 3), `dk_shortcuts_open` and `dk_shortcuts_bind`, `BindingLayers` with the module default. At pack time patchkit reads the keys files (`StockKeys`, `packages/patchkit-contract/src/stock_keys.rs`) and warns for each declared default that takes a stock combination: hard for a `global` one, soft for a `page:` or `mode:` one (a warning, never an error). The track-solo module's default (hold NO, press `group:track`) takes none. |
| b | The shortcuts manager on the device: the shared binding list, the service reading it, and the DIGIKIT > SHORTCUTS page with clash and stock marks and rebinding. Section 9.1 to 9.3. |
| c | The workbench panel (read-only first) and the plan-time clash and stock warnings. Section 9.4. |
| d | The page and mode combinations completed and checked on the firmware. |

Open items:

- [O] Which stock combinations each device uses: drafts in progress (firmware first, manuals second).
- [O] Whether `on` and `off` keep their task (the UI tick) for key groups.

## 8. Key capture, release and the binding registry [P]

Status: design agreed with Em 2026-12-14, from the stuck-TRK bug. Nothing is built. Marks as above; **[V]** here means read in code on this branch (origin/main 9eb042f16) or reproduced on the DN2 emulator.

### 8.1 The bug

Em held TRK, pressed PAGE (mantra's `[[shortcut]]`, hold TRK + press PAGE), saw "NO LANE DRIVES A TRACK", released TRK, pressed NO to close the page. Afterwards the firmware acted as if TRK were still held: all trig LEDs white, and PLAY gave the stock "clear TRK 1 preset" (hold TRK + PLAY). One TRK press and release repaired it. On DN2 `DK_KEY_TRK` is panel code 16, the TRK key (finding 155 section 2; FUNC is code 17 and is not involved).

Reproduced on the DN2 emulator (`mise run dk:dev -- digikit/mantra --device dn2`, kept daemon, key script `down:TRK, tap:PAGE, up:TRK, tap:NO, tap:PLAY` with the view stack read after each step) **[V]**:

| Step | View stack (top first, hex vptr) | Reading |
| --- | --- | --- |
| `down:TRK` | `401e2b68 (TrackSelectionView, finding 122), 402008e8, ...` (8 views) | stock pushes TrackSelectionView on the TRK press |
| `tap:PAGE` | `467be4c4* (mantra page, opaque)`, then the same 8 | shortcut fired, page open above it |
| `up:TRK` | unchanged, 9 views | the TRK release changed nothing: TrackSelectionView did not leave |
| `tap:NO` | the 8 views again, `401e2b68` on top | page closed, **TrackSelectionView is still pushed with TRK physically up** |
| `tap:PLAY` | `40207294` dialog on top of `401e2b68` | the stock hold-TRK + PLAY action ran: the preset-clear confirm |

The clean stack has 7 views: a control run in the same daemon, which was still stuck, pressed TRK once (`down:TRK, up:TRK`): the stack went from 8 views with `401e2b68` on top to 7 without it, the frame returned to the stock one, and PLAY then opened no dialog. That is Em's "press TRK once and it is normal" **[V]**. The session script is `down:TRK, tap:PAGE, up:TRK, tap:NO, tap:PLAY`; the `down:` and `up:` steps were a temporary patch to `dev/steps.ts` and `rig/ui.ts` (reverted; the diff is not kept in the tree).

### 8.2 The key path, step by step

All in the UI task. A panel key record becomes a `KeyEvent` (code +0xc, flags +0x10, bit 0 set on a press) and passes:

1. The runner (finding 155 section 1) runs the idle reset and the `Brain+0x94` listeners, then jumps to the walker.
2. The hook at the walker entry (`runtime/platform/input/src/cf/key-walk.s:14-32`) calls `key_walk` (`runtime/platform/input/src/rs/src/seams.rs`, over `KeyWalk::run` in `keys/src/key_walk.rs`), which offers the event to the table `key_slots` in slot order; the first nonzero result consumes it (`moveq #1,%d0; rts`: no release callback and no view sees it). Only one subscriber exists: the shortcuts service (`services/shortcuts/dks/src/key_routine.rs:29-41`). **[C]** The first-nonzero stop is replaced in 8.5 rule 1: every subscriber sees every event.
3. If none consumed it, the stock walker runs the release callbacks of the key code (a multimap at VC+0x24; finding 155) and offers the event to the views from the top of the stack down. The first view that returns nonzero stops the walk. The stock `TrackSelectionView` is one of these views; the module views of `core/ui` are others.
4. A module view is a stock `View` whose key slot is `mv_key` (`runtime/platform/ui/src/module_views.c:37-41`), which calls `ui_views_key` (`view_pool.c:188-215`) and from there the module's `key` callback (`mantra_page.c:84-90`).

The firmware's own held-key query `key_down()` is a bitmap set and cleared by the panel poll, independent of this path (finding 155), so a swallowed event does not change it. What goes stale is the stock views' own state: they leave on the release event, not on the bitmap.

Who sees and consumes each event of the reproduction:

| Event | Subscriber (shortcuts) | Stock release callbacks and views | Mantra page |
| --- | --- | --- | --- |
| hold TRK down | records `held`, passes (`shortcuts.rs:219-238`; the hold key is never swallowed) | gets it: pushes `TrackSelectionView` | not open |
| PAGE down | the binding completes: swallowed, `on` queued (`shortcuts.rs:230-234`) | none | not open yet; the UI pass runs `on` and the page opens (opaque, top) |
| TRK up | `held` cleared, passes: it was never swallowed (`shortcuts.rs:192-206`) | the release callbacks run first, then the offer loop: **the page is the top view and `ui_views_key` returns 1 for every key** (`view_pool.c:201-205`, `mantra_page.c:89`), so the walk stops and `TrackSelectionView` never sees its release | takes it, consumes it |
| PAGE up | swallowed once (`held.take_swallowed`, `shortcuts.rs:194`) | none | none |
| NO down | passes (not bound here) | none | the page closes itself (`mantra_page.c:87-88`) |
| NO up | passes | waited for by `core/ui`: the close done in the key callback is deferred to the release (`ui_defer_*`, `view_pool.c:199,208-212`) | consumed as the release of an action key |

The key-up of TRK is lost in the third row: the module view, which was opened after TRK went down and so was never sent its down, consumed its up.

### 8.3 The conventions, and where today's code breaks them

Em's convention, which is also the one of X11 and Win32 grabs, browser pointer capture and OS focus handling:

1. **Implicit grab: a key-up goes to the receiver of that key's key-down, whatever has focus at release.** Not followed. The walker offers every event top-down by current focus. Two local, partial captures exist instead: the shortcuts service remembers its own swallowed keys (`shortcuts.rs:194,209,216`), and `core/ui` remembers keys whose press queued an action (`view_pool.c:199`). Neither covers "the firmware got the down, a view now sits above". That is the bug.
2. **Modifiers are state; a chord consumes only the trigger's down and up.** Followed by the service: the hold key is never swallowed, only the press key and its release and repeats (`shortcuts.rs:3-5,232-234`). It breaks only through rule 1: the modifier's up has the firmware as its receiver but the view above eats it.
3. **Focus loss releases held keys.** Not followed. A view closing (`ui_views_gone`, `view_pool.c:217`), a module unloading (`owner_unload.c:23`, `ui_views_close_owner`, `view_pool.c:154`) or a binding's owner unloading (`shortcuts.rs:140-164`, which states the keys "stay as they are") synthesizes nothing, and the receiver's own state is not reset.
4. **No key event is dropped silently; state changes are idempotent.** Broken in two places. `ui_views_key` returns 1 for a key it cannot name and for any key when the module has no `key` (`view_pool.c:201-205`), and `mantra_page.c:89` returns 1 whatever the key and direction. The service is idempotent (`held` is a bitmap; a release without a press is a no-op).

### 8.4 Three layers, one owner each

| Layer | Owns | Does not own |
| --- | --- | --- |
| `core/input` (`runtime/platform/input`) | Delivery and capture: who receives each key's up, unwinding on focus loss. The guarantee. | Which key means what. |
| Shortcuts service | The binding registry and policy: chord detection, scopes, layers, clashes. | Delivery of ups; widget input. |
| `core/ui` framework | Widget navigation inside a page: menu rows, YES to edit, encoder turns on values. Pass-through of keys a page does not use. | Chords; capture. |

A key is therefore decided in three places that never overlap: the input owner routes it, the shortcuts service matches chords on the downs it is offered, and a page reads keys that are widget input, not declared bindings.

### 8.5 Layer 1: delivery and capture in `core/input`

The input platform already owns the walk (`key_walk`, `runtime/platform/input/src/rs/src/seams.rs`). It sees every key event first (the hook at `key-walk.s:14-32`) and gains one table, `key_capture`, one 32-bit entry per **firmware key index**. The index is the KeyEvent code (+0xc), which is also the argument of the firmware's `key_down` (`ports/fw/input.toml:28`) and the id that `devices/*.toml [input.keys]` names. It is **not** the panel code: they are equal on the DT2 and DN2 (identity decoder tables) and differ on the Syntakt, where trig keys 1 to 16 are indices 24 to 39 (finding 138:125-127, `devices/syntakt.toml` `TRIG1 = 24`). The table has 64 entries (the largest index read is 54 on the DT2 and 48 on the Syntakt); an index of 64 or more passes untracked and is counted (`KEY_RANGE`).

| Value (kind, then payload)       | Meaning                                                                                                                       |
| -------------------------------- | ----------------------------------------------------------------------------------------------------------------------------- |
| 0                                | the key is up                                                                                                                 |
| `FIRMWARE`                       | the down went on to the stock walker (release callbacks and every view that is not a module view)                             |
| `SUBSCRIBER n`                   | key subscriber slot `n` (the shortcuts service) claimed the down                                                              |
| `ROUTED cookie`                  | a module view took the down; the 24-bit cookie is `slot \| count << 8`, which `core/ui` defines (see the seams below)          |
| `ORPHAN`                         | the receiver went away with the key still down                                                                                |

Rules, all in the owner, so no module writes any of it and **the guarantee does not depend on any module's return value**:

1. **Every subscriber sees every event.** `key_walk` offers each key event, downs and ups, to every subscriber in slot order; it no longer stops at the first nonzero result. A nonzero result on a **new down** is a **claim** (the first claimant wins, later subscribers are still called and their claim is ignored). On any other event the result is ignored. The table adds routing, nothing else: it never hides an event from a subscriber. This keeps the service's `held` state true (`services/shortcuts/src/shortcuts.rs:192-206`): TRK's up always reaches the service, so the next PAGE cannot fire from a stale TRK.
2. **Record at the down.** A **new down** is a press without the repeat flag (`KEY_FLAG_REPEAT`, bit 3 of the flags word on every device, `[input.key_flags] repeat = 3`; the observed repeat value is 0x09, finding 155:113 **[O]**). The flag decides, never the state of the entry: a press with the flag is a **repeat** and changes no entry. A new down writes `FIRMWARE` at once, and `SUBSCRIBER n` replaces it when subscriber `n` claims the down; a module view that takes it from the stock walker rewrites the entry to `ROUTED cookie` (`key_claim`, seams below). A new down that finds a nonzero entry found the leftover of an up that never reached the walk (8.5a): it replaces the entry and is counted `KC_STALE`.
3. **Route every later event of the key to that receiver.** After every subscriber has seen the event (rule 1), the owner looks the entry up; this holds for an up and for a repeat. `SUBSCRIBER n`: the event is consumed (no release callback and no view sees it), whatever subscriber `n` returned. `ROUTED cookie`: the owner calls the route function that `core/ui` gave it (`route(cookie, code, flags)`, below), whatever view is on top, and consumes the event whatever the function returns; a stale cookie is dealt with inside `core/ui`, which consumes it without calling the module. `FIRMWARE` and an entry of 0: the event goes to the stock walker, and **a module view never takes it** (`ui_views_key` returns 0 for every event that is not a new down), so the stock views below receive it. `ORPHAN`: consumed, `KEY_ORPHAN` counted. The entry is cleared at the up, after the lookup.
4. **Focus loss unwinds.** When a module view closes (`ui_views_gone`), `core/ui` asks the owner to unwind its cookie (`key_unwind(cookie, call = 1)`): the owner calls `route` once per key that names it, with an up marked `DK_UI_KEY_SYNTHETIC` (a reserved bit of `flags`), then sets the entry to `ORPHAN`, so the module resets its own held state like a window on blur. The real up that comes later is consumed once by the owner (the stock views never saw the down). Order in 8.5a.
5. **Unload, fault and reload.** A module that unloads or faults (`owner_unload.c:23`, `ui_views_close_owner`, `view_pool.c:154`) has its entries turned into `ORPHAN` without calling its code (`key_unwind(cookie, call = 0)`; the code is going away, and `shortcuts.rs:140-164` already stops there). A subscriber that is removed (`key_unsubscribe`, `src/rs/src/seams.rs`) or reloaded (`shortcuts.rs:256-260`) has its entries turned into `ORPHAN` by the owner. A held key finds `ORPHAN` and is consumed once at the up. After a service reload with the hold key down, the new service starts with `held` empty, and a trigger down is not a chord until the hold is pressed again.
6. **A rogue or crashed module cannot hold a key or swallow another receiver's up.** A view that returns 1 for everything takes the new downs it is offered (its policy, and the full-screen guard of 8.7 stays); it cannot take an up, a repeat or a down that belongs to the firmware or to a subscriber, and a view that faults is unwound by rule 4 or 5. The outcome of every event is one of: delivered to its receiver, consumed once as an orphan, passed to the stock walker, or a new down taken by a subscriber or a view. Each outcome has a counter; an orphan consumed at an up with no live receiver logs `KEY_ORPHAN` once; nothing disappears with no trace.
7. **Idempotence.** An up whose entry is 0 goes to the stock walker unchanged (the firmware already tolerates it: release callbacks are erased after running, finding 155). A down always starts from the flags, not from the entry: a stale entry (8.5a) costs nothing, because the next new down of that key replaces it and the up that follows reaches the new receiver. A device with no `key_subscribers` row is the stock walk.
8. **Several keys at once are independent.** Every entry is its own key's. A two-modifier hold (TRK, then FUNC, then PAGE as the trigger) records `FIRMWARE`, `FIRMWARE`, `SUBSCRIBER 0`; the three ups arrive in any order and each follows its own entry, so none depends on the order of release. A chord's hold key released before its trigger changes nothing for the trigger's up.

#### The seams between `core/input` and `core/ui`

The direction is one way: **`core/ui` depends on `core/input`; `core/input` names nothing of `core/ui`.** `docs/ARCHITECTURE.md` lets an adapter depend on "other adapters' headers" (the layer table, L1 platform row), and `core/ui` is already a reader of the input platform's `key_subscribers` table (`runtime/platform/input/module.toml:90`), so the arrow `core/ui -> core/input` exists; an arrow back would be a cycle, and `layercheck` (rules `roles`, `platform`, `de-naming`; run by `mise run check:layers`) is the place it would show. Nothing here is run: this is reasoning from those rules, and step 1 runs `mise run check:layers` as its first check. `core/ui` adds `requires = ["core/input"]` (all three ports have both modules) and reaches the seams through the published info table `input_keys_info` (version 2), the way a service reaches `key_subscribe`; it holds no link to an input symbol. The new words, in order after `key_unsubscribe`:

| Seam                          | Who calls it                                  | What it does                                                                                                                                                         |
| ----------------------------- | --------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `key_new_down(code)`          | `ui_views_key`, before it calls the module    | 1 when the event being walked is a press whose entry is 0. A repeat, an up and an event with no entry give 0, and `ui_views_key` then returns 0 without a module call |
| `key_claim(code, cookie)`     | `ui_views_key`, after the module used the key | rewrites the entry to `ROUTED cookie`; valid only during the walk of that event                                                                                      |
| `key_route_set(route)`        | `core/ui`, once at start                      | gives the owner the one function `int32_t route(uint32_t cookie, uint32_t code, uint32_t flags)` to call for every routed event; the owner never names a view         |
| `key_unwind(cookie, call)`    | `ui_views_gone`, `ui_views_close_owner`       | rule 4 with `call = 1`, rule 5 with `call = 0`                                                                                                                         |
| `key_capture`, its length     | the device test (8.10)                        | the table and its counters, read through guest memory                                                                                                                |

`route` is a function of `core/ui` (`ui_views_route`, `view_pool.c`): it decodes the cookie, drops it when `count` no longer matches the slot (the stale case of 8.5a), marks the release for the deferred actions (`ui_defer_released`, below), maps the code with `ui_key_of_code` and calls the module's `key`. The owner holds a function pointer and a number; `core/ui` holds the meaning of the number. Both directions use only data and a callback that the callee supplied, so the dependency graph stays acyclic.

Hand-off of the reproduction: TRK down is `FIRMWARE` (the service sees it, `held` set, passes); PAGE down is `SUBSCRIBER 0`; the page opens above `TrackSelectionView`. TRK up: the service sees it (`held` cleared), the entry is `FIRMWARE`, the event goes to the stock walker, the module view returns 0 (not a new down) and `TrackSelectionView` receives it and leaves. PAGE up is consumed by rule 3. NO down is a new down: the page takes it and `key_claim` records `ROUTED`; the page closes in its key callback (the close is deferred to the release by `core/ui`, `view_pool.c:199,208-212`, until NO's up). NO up goes to `route` by rule 3. **This step alone fixes the bug and changes no view's return value for a new down.**

After this, the service drops its private `swallowed` set (`shortcuts.rs:194,209,216`: the table derives it). `core/ui` keeps its deferred-action queue (`key_defer.c`: an action waits for the release of the key whose press queued it) and the mark `ui_defer_released(code)`, which `route` calls when the release arrives; what goes is the second job of that call, the return value of 1 in `ui_views_key` (`view_pool.c:199`) that made the view "take" the release, which the owner's routing does for every view. The service keeps `held`, because a chord is state.

#### 8.5a The gaps of the table

- **[C] 2026-12-21 (finding 220, [D]):** the assumption of 8.5 rules 3 and 7 and of this section, that every up of a key whose down reached the walker also reaches the walker, is wrong. The button decoder drops the release of a key that a stock view swallowed (FUNC + a page key on DT2 and DN2, FUNC + DOWN on ST): no record is queued, so neither the hook nor any firmware listener sees it. The entry of such a key stays `FIRMWARE` (counted `KC_STALE` at the next down) and a subscriber's `held` state stays set. Measured on all three devices; 8.5b is the proposed fix, for Em to decide.
- **Events the hook skips, and the recovery.** The hook sends an event straight to the stock walker when the status register's interrupt mask is nonzero (`key-walk.s:17-19`, `bne.b 9f`); then neither the subscribers nor the table see it. A skipped down leaves no entry (its up then passes, rule 7, as in the stock walk). A skipped up leaves a stale entry, and **a new down replaces it**: whether a press is new is decided by its repeat flag (rule 2), so a leftover `FIRMWARE` entry cannot hide a press from a full-screen view, a leftover `ROUTED` entry cannot send it to an old view or eat it, and a leftover `SUBSCRIBER` entry is claimed again; each case counts `KC_STALE`. The shortcuts service applies the same rule to its `held` state: a press without the repeat flag of a key that is `held` is a new down (the earlier press of the binding gets its `off`, then `on` runs again), where it used to be taken for a repeat. Whether the walker is entered with a nonzero mask: **[D]** it is not. The key walker of each image (DT2 0x4011c79c, DN2 0x4011e110, Syntakt 0x40101498) has one caller, in the UI task's key dispatch (DT2 0x40030bd0 from the task body 0x400337ba; DN2 0x4002c5c8 from `caseD_c` of 0x4002f450; Syntakt 0x4000839e), and none of those functions writes the status register. The task runs at interrupt level 0, so `KC_MASKED` stays 0 and the guard is a dead path kept for safety; the device test asserts the counter is 0. **No reconcile with the firmware's key bitmap.** An earlier draft cleared every entry whose key the bitmap (`key_down`; DT2 `0x44dc8644`, finding 155:37 **[V]**; DN2 `0x445a2e30`, finding 117:35 **[D]**) says is up. That is wrong: the bitmap is written by the panel poll, **ahead of** the UI-task event queue. With the queue `A down, B down, A up` and A already physically released, processing B's down would clear A's entry; A's up then finds no entry and goes top-down to the module view, which is the bug of 8.1 (rule 7 passes an up with no entry). The alternative, clearing only an entry with no up queued, needs a look into the firmware's queue that the table does not have and would add a second source of truth. If the flag is missing on some device's repeat (open **[O]** on the Syntakt, whose `repeat` bit is not read by the firmware's own handler), its repeats look like new downs: the entry is replaced with the same receiver and `KC_STALE` counts them, which the first Syntakt run shows.
- **A subscriber put into the slot of the one that left.** A `SUBSCRIBER n` entry names a slot. The table is written by the platform table `key_subscribers` as well as by `key_subscribe`, so the slot has no generation that the owner could bump. A subscriber that takes the slot between a down and its up receives that up (it sees every event, rule 1, and the stock walker never saw the down), consumed, and not counted as an orphan. The harm is none: the up is consumed once either way. Test: `a_subscriber_put_in_the_slot_of_the_one_that_left_receives_its_up_uncounted`.
- **Slot reuse.** `ui_views_gone` frees the slot first, `closed` may open a view that takes it at once (`view_pool.c:230-236`), and the pool has `DK_UI_VIEWS` = 4 slots. The **generation is the existing `v->count`** of the slot (`view_pool.h:40`, `uint16_t`, incremented at each open and never 0: `view_pool.c:74-76`; handles and `close_deferred` already use it, `view_pool.c:8,115-121,149`). The cookie is `slot | count << 8`, the argument `close_deferred` already builds. A cookie whose `count` differs from the slot's, or whose slot is not open, is stale: `route` consumes the event without a module call. No new field.
- **The synthetic up is delivered before the slot is freed. This is a change of the close order and the risk of step 1.** `ui_views_gone` today sets `UI_VIEW_FREE`, clears the desc and then calls `closed` (`view_pool.c:217-236`). The new order is: (1) set the slot `UI_VIEW_CLOSING` (a `dk_ui_view_close` from inside `key` is then a no-op and the slot cannot be taken), (2) `key_unwind(cookie, 1)`: `route` calls `key` with the synthetic up for each key that names this cookie, desc still intact, (3) the entries are `ORPHAN`, (4) free the slot and clear the desc as today, (5) call `closed`. The module's `key` may therefore not open a view during the synthetic up (a `dk_ui_view_open` there returns NULL: `ui_views_open` refuses while the pool is inside a synthetic delivery); `closed` may, as today. What can go wrong: a `key` that closes or opens a view during the unwind, a slot reused between steps 4 and 5, a `closed` that runs before the unwind, and the deferred close (`close_deferred`, `request_close`) racing the unwind. Test 2 of 8.10 covers each, and step 1 is not done until it passes.

#### 8.5b Releases the firmware drops (approved by Em 2026-12-21, no flag on the recovered up; built on branch `docs/key-release-swallow`)

**Status (2026-12-21).** Built: the port anchors `cf.input.site.key_release_dropped` and `cf.input.hook.key_release_dropped` (DT2, DN2, Syntakt; liveness on all three: only D7, A0 and the flags are dead after the displaced instructions, D0 is written by them, so the stub saves D1 and A1 around the Rust call and needs no save of D0); the stub `runtime/platform/input/src/cf/key-release.s`; `DroppedReleases` and `KeyWalk::deliver_dropped` in `runtime/platform/input/keys/` (the offer and the entry transition sit on `KeyWalk`, which holds both the subscribers and the capture, not on `KeyCapture`, which holds no subscribers); the consumer seam as the registry `ui_record_consumers` of core/platform, filled by core/input with one `[[entry]]` (the platform registry is the existing link-time fill, a platform table is filled at run time by a service); `input_keys_info` version 3 (the dropped-release counters). Tests: unit (store, `deliver_dropped` per entry kind), assembly (`key_release_dropped.rs`, `ui_loop_consumer.rs`), one device test (`runtime/platform/input/tests/key-release-dropped/`). The design text below is as approved; the log line of "logs once" is the log kind `DroppedReleaseLost` (id 77), written by the UI task the first time `DroppedReleases::first_loss` sees a loss (the interrupt never logs; the counter keeps counting). **core/input lives for the whole run** (finding 220, "core/input lives for the whole run"): a framework module is linked into the image and has no unload, so the stub's pointers into `key_dropped` and the consumer row need no teardown. The chord whose release a stock view swallows is the device fact `[input.swallowed_release]`, read by the device test.


**Problem (finding 220, [D]).** The button decoder (`cf.input.fn.key_decoder`, DT2 0x4011e318, DN2 0x4011fc8c, ST 0x40103094) clears a bit of its swallow map and queues no record when a key is released that a stock view swallowed. The walker is not entered, so `core/input` neither sees the up nor clears the entry. The decoder runs in the panel UART receive interrupt (IPL 3), not in the UI task.

The queue facts below are verified in finding 220, section "The UI event queue and its dispatch" **[V]** (2026-12-21).

**Design.** The decoder hook at the swallow branch takes a record from `core/input`'s own static record store and pushes it with the firmware's own push (DT2/DN2 0x40001896, ST 0x40001c0e) onto the same UI queue the main task pops, as a record of **type 0x80**, a type every dispatch skips on all three devices, carrying the key code and flags of the dropped release. `core/input` takes type-0x80 records at the pop and the stock code never acts on them.

- **Site** `cf.input.site.key_release_dropped`: as before, a `cf_func` rule on the decoder's hash at offset 0x24e, length 6, the same on DT2 (0x4011e566), DN2 (0x4011feda) and ST (0x401032e2). The displaced bytes `2003 4680 c081` are three whole instructions with no PC-relative form (`move.l D3,D0; not.l D0; and.l D1,D0`). **[C]** At the site, on entry, D0 holds the flags word of the record that was not queued; the displaced instructions overwrite it with the new map byte. The hook therefore saves D0 first, or replaces the three instructions and does their work itself. D4 holds the bit index and A2 the key table of the channel, so the key code is `*(A2 + D4*4)`. The clobbers are a reading of the code, to be checked with `tools.coldfire.liveness` on all three images before any stub **[D]**.
- **Push from the interrupt.** The stub takes the next slot of the store, fills type 0x80, code, flags, and calls the firmware push with the queue the decoder already holds (the RAM pointer of finding 220). The push raises SR to 0x2700 and posts the waiter, so pushes from the interrupt and from the UI task are serialised and the order of the one FIFO is exact: the dropped release comes after every record queued before it and before every record queued after it. It never uses the firmware's 128-slot key ring, so it cannot overwrite a slot that ring still has queued.
- **Take at the pop.** The existing `ui_loop` hook of core/platform (it retargets the pop `jsr`) gains a consumer seam: a platform table that core/input fills at attach, with no upward call from core/platform. After each pop the hook looks at the record; for type 0x80 it hands code and flags to core/input and pops again, looping past every 0x80 record, so the runner, the listeners and the walker never see it. Without a consumer, the firmware skips type 0x80 by construction: it fails safe and only the recovery is lost.
- **Owners (nouns and verbs).** `core/input` owns `DroppedReleases`, the record store: fixed slots, private state, `post(code, flags)` called by the interrupt stub and `take(record)` called at the pop. `KeyCapture::deliver_dropped(code, flags)` offers the up to every subscriber (rule 1), applies the entry transition of an up (`FIRMWARE` to 0, `SUBSCRIBER` and `ROUTED` as rule 3) and consumes it whatever the entry was, because the stock walker never gets it. core/platform owns the `ui_loop` consumer seam (`set_consumer`, `clear_consumer`). The asm stub holds no logic beyond the slot, the fill and the push.
- **Store size and overflow.** The store has 16 slots. A slot is reused only after its pop: `post` marks the slot in use, `take` frees it. When all 16 are in use `post` counts `KC_DROPPED_LOST`, drops the release (the entry stays stale as in 8.5a, counted `KC_STALE` at the next down) and logs once. Sixteen unpopped dropped releases mean the UI task has not run for as long as sixteen swallowed releases take, which a person cannot produce. The record is freed at the pop and not at the push, so the UI queue can never hold a pointer to a reused slot.
- **Exactly once.** The decoder updates its previous mask at the end of the scan, so the swallow branch runs once per release; each record is pushed once and popped once, and the walker gets nothing for it. `take` of a free slot is a no-op.

**Rejected.** Own ring with a stamp (order needs the firmware queue's internals); a marked key record (stock code before our hook would see it, and it does not fail safe); patching the setter so the map bit is never set (the release would reach the swallowing view); polling the mask (late, and sees releases the walker already got).

**Trade-offs and their tests.**

1. **A wrong site breaks keys on that device.** The hook is in the interrupt that decodes every panel key. Guard: the rule is hash-resolved per device (patchkit refuses to patch when the hash or the bytes differ), the decoder hash is unique on all three images, and the bytes were read on all three. Tests: `patchkit port verify` hashes the anchor bytes; an assembly test of the stub on the ColdFire rig (registers in; slot, pushed item and displaced behaviour out; return `site+6`); one device test per device whose control key (PLAY) must give the same counters as without the hook.
2. **Order.** Exact by construction (one FIFO, pushes serialised by SR 0x2700). Test: a device test holds two keys, releases the swallowed one first, and checks the order of subscriber calls; a unit test of the consumer seam over a fake queue (the dropped release between two other records).
3. **Subscribers now see releases they never saw.** The ones that act on an up are: `core/input`'s capture (the entry goes to 0; `KC_STALE` no longer counts for these keys), the shortcuts service (its `held` state clears and the `off` of an active chord runs on the swallowed key's up), and the view pool's route (only for a `ROUTED` entry, which a swallowed key never has, so no module view changes). The stock walker, release callbacks and stock views see nothing new. There is no flag on the recovered up (recommended): a subscriber that must tell it apart has no good reason to. Tests: unit, `deliver_dropped` over a fake subscriber set (every subscriber once, none for an entry of 0, "consumed" for every entry kind); service unit test that `off` runs once and `held` clears.
4. **Cost and maintenance.** One new site (the decoder) and the `ui_loop` site shared with core/platform's tick. A scan with no swallowed release costs nothing; a swallowed release costs one slot fill and one push (about 30 instructions in the interrupt) and one check per pop in the UI task. Measured as before: the device test reads `status().cf.icount` around 50 FUNC + page-key releases with and without the hook and reports the difference per release. Maintenance: one anchor row in `ports/fw/input.toml`, re-read on each new image by `port verify`; the ui_loop consumer seam is a platform table entry.

**Tests by level.** Unit (host, over fakes): the store (post, take, full, reuse after take), the consumer loop past 0x80 records, `deliver_dropped` per entry kind and stale entries, the service's `held` and `off`. Assembly: the decoder stub on the ColdFire rig (the `packages/patchkit/tests/key_subscribers.rs` pattern) and the ui_loop consumer loop. Device, one per device, waiting on firmware readbacks and counters only: DT2 and DN2 hold FUNC, press and release FLTR (a swallowed key, finding 220), ST holds FUNC and releases DOWN; each asserts the swallow map bit clear, the capture entry 0 after the release, `KC_STALE` unchanged at the next down, the stock view stack unchanged, and, for PLAY as control, the same counters as before. They need `input_keys_info` to publish the new counters (its version rises).

**Payoff, confidence, size.** Payoff: closes the stuck-held and stale-entry exposure of 8.5a for every key a stock view swallows, which the table of 8.5 could not close alone; limited today (one subscriber) and larger as modules bind more chords with FUNC. Confidence: high on the facts (queue, push, dispatch and the 0x80 skip are verified on all three images), medium-high on the build until the liveness check and the assembly test run. Size: about 8 to 10 h of agent time (liveness and bytes 1 h, stub and store 3 h, the ui_loop seam and `deliver_dropped` 2 h, tests and three device runs 3 h).

**Open.** **[O]** What each entry of the main task's dispatch table does (only the skip of types above the bound and of 0x80 is verified). **[O]** The runner's listeners at Brain+0x94 run before the walker (finding 155) and see only records the loop hands on, so a skipped 0x80 never reaches them; to be confirmed by the device test. **Questions for Em.** (1) Go ahead with this design, while one subscriber exists, or document the exposure and leave the 8.11 flaw as it is. (2) No flag on the recovered up (recommended), or a reserved bit.

### 8.6 Layer 2: the binding registry in the shortcuts service

Chord detection stays in the service: it is the one key subscriber that matches chords (section 4), and nothing else matches a hold and a press. What changes is that it becomes a registry of every module's bindings, with a scope each:

| Scope    | Active                                                                                   | Where it comes from                                                                | Removed when                                                                                 |
| -------- | ---------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------- |
| `GLOBAL` | for the module's lifetime                                                                | the module's exported tables (8.8: no header data), read from the loaded module at attach | the module unloads or faults, or the service reloads                                  |
| `PAGE` (built, step 3) | only while its page was the top module page when the chord started (8.6a)          | **[C] 2026-12-16:** actions whose `scope` names the page (8.8a), from the same tables | the module unloads or faults (the scope is decided when the chord starts)                       |

- A page binding is skipped by the matcher when its page is not on top (`Precedence`, `services/shortcuts/src/chords/precedence.rs`: the one rule of 8.8c), so mantra's TRK + PAGE is global (opens the page) and the page's own chords exist only while it is open.
- Keys resolve through `BindingLayers` (section 4a): the default from the table, then the overrides (section 5, later). **[C] (Em, 2026-12-21):** ~~An override is a setting owned by the module~~ the shared binding list in the system package owns every user change, and modules own only their defaults; the service reads its key bindings from it (section 9.2), without the project bridge of section 4a. Section 9 replaces both texts.
- **Clashes** are detected within one scope only (**[C] 2026-12-20**, built): the global bindings of all modules together, and the bindings of one page of one module together (`KeyBindings::keeper`). A page binding that takes the key pair of a global one wins for as long as its page is on top, and `Q_LIST` marks it (the last body byte: bit 0 the binding is for a page, bit 1 it takes the keys of an enabled global binding). The first owner of a pair within a scope still wins, as in section 4.
- The registry feeds milestone c: the workbench shortcuts manager lists every module's global and view actions, the clashes and the stock marks (`StockKeys`). Before load, the manager reads the same declarations from the packed file's image through the module's exports (8.8). Precedence is 8.8c. `Q_LIST` marks a page binding (the flag byte above); it does not name the page yet.

#### 8.6a How the service learns which module page is on top [D] (built 2026-12-20, step 3; device try on the DN2)

The service is L3; `core/ui` is L1 and owns the view pool. L3 does not call L1 by name (`docs/ARCHITECTURE.md`, `mise run check:layers`); the service reads platform data through the module's info table, the way `input_keys_info` publishes `key_subscribe`. `core/ui` owns it, and the service is a client:

- **[C] 2026-12-16:** the platform table `ui_scopes` (`scope_opened`, `scope_closed`) is dropped: a view passes no tables (8.8a), so core/ui has nothing to hand over when a view opens or closes. A scope is checked at the press only.
- **The info table `ui_scope_info`** (`[[info]]` of `runtime/platform/ui/module.toml`; `runtime/platform/ui/src/rs/src/scope_info.rs`: magic `SCOP`, version 1, `top_page(out)`). `top_page` fills a `ui_top_page` (`view_pool.h`: the owner, the hash of the page's `id`, the address and count of its `dk_chord` list, the modal flag) and returns 1, or returns 0 when no module page is on top.
- **The pool answers** (Rust, `runtime/platform/ui/views/src/view_pool/top_page.rs`): the owner and `id` of the open, callable (it has an `input`), full-screen slot whose `fw_view` is the top of the firmware's view stack, with the chords its focused control gave. None while the slot is Opening or Closing, after its owner unloaded (`drop_callbacks`), when a stock view or an overlay covers it, and when the stack cannot be read. The stack read is one function of the firmware side of the pool (`ui_view_fw.top_view`, `module_views.c`).
- **The walk of the firmware's view stack exists once** (`runtime/core/view-stack`, crate `dkrt-view-stack`): Brain, controller, sentinel, `prev`, view, over the `dkfw::view` structs. The runtime's debug read (`debug_top_view`, `runtime/core/src/rs/src/platform.rs`) and core/ui (`runtime/platform/ui/src/rs/src/fw_stack.rs`) each give it their word reader: the runtime keeps its DDR check, core/ui reads the stack in the UI task. `core/ui` is in the `users` of the three struct anchors of `ports/fw/view.toml`. No new hash.
- **Syntakt:** the three structs carry no per-device rule, so the offsets rest on two facts: the key walker site has the same strict hash on all three devices (`cf.input.site.key_event_walk`) and `devices/syntakt.toml` `[ui]` holds the same five offsets. Both are **[D]**; no silent fallback: the device test of 8.10 must pass on the Syntakt, and if the read is wrong there, stop and report.
- **The scope of a chord is decided when the chord starts** (Em, 2026-12-20). A page shortcut with a hold key (TRK, FUNC) would never fire if the page were checked at the completing press: the held key passes to the firmware, which pushes a stock view over the page. So the shortcuts service asks core/ui once, at the press that starts a chord (a hold key of a binding, with no answer kept), and the chord keeps that answer (the top page, the chords of its focused control, its modal flag) until all its keys are up (`ChordScope`, owned by `ChordMatcher`; verbs `decide` and `end`). The completing press runs the whole precedence rule (8.8c) over the kept answer; a page that opens while the hold key is held does not take the chord, and a page that a stock view covers after the first key still does. No key that no binding waits for reaches core/ui. The service file reads the table and calls `top_page` (`services/shortcuts/dks/src/key_routine.rs`, the one place that calls it; the neutral crate takes it as `KeyRoutine::top_page`, which the tests fake). No layer is crossed upward: `core/ui` never calls the service by name, and the service never touches the pool.
- **The chords of the focused control** come from the page: `dk_ui_view_set_chords(view, chords, count, modal)` (an optional import of core/ui, since runtime 0.20.1; `dk_chord` is declared in `<dk/platform/ui.h>`). The pool keeps the pointer (a static list) per slot, a closed slot forgets it, and a bad view or list is refused loudly (`DK_E_NOT_FOUND` or `DK_E_CONTRACT`, logged as `UI_OPEN_REFUSED`).

### 8.7 Layer 3: widget input in the ui framework

Menu rows, YES to edit and encoder turns on values are widget input, not declared bindings: they belong to the page, and the page's author does not declare them.

- **The full-screen guard stays.** `ui_views_key` returns 1 for a key it cannot name and for a module with no `key` (`view_pool.c:201-205`; the comment at 204 gives the reason: a full-screen view covers the screen, and a key must not act on the hidden stock screen below). Today's behaviour is unchanged by step 1; the guard is not weakened for every view.
- **[C] 2026-12-16: the flag `DK_UI_VIEW_PASS_TRACK_KEYS` and `TrackPassPolicy` are dropped.** The key and encoder rules Em approved on 2026-12-16 replace them; their table belongs in docs/design/design-system.md section 15 (written by the design system work). In short: a full page stops every encoder turn and every plain trig it does not use, and passes transport, TRK, FUNC and TEMPO on. Planned, after the view pool is in Rust. The earlier text follows, for the reasons it gives.
- **Earlier: pass-through is opt-in per view and limited to track selection.** A view that sets `DK_UI_VIEW_PASS_TRACK_KEYS` in `flags` lets `ui_views_key` return 0 for **the TRK key and the keys of the `track` group** (the keys that select a track, device-neutral through the key groups of section 4) when its `key` returned 0 for them. Every other key it does not use still returns 1: an opaque page never lets FUNC, PAGE, the transport keys or an unnamed code act on the stock screens it hides. The flag is the author's statement that the page re-reads the selected track on each draw. A downside kept on purpose: the stock `TrackSelectionView` below then draws nothing visible (the page is opaque), so the pass-through is for the track change and its LEDs, not for the stock screen.
- **Encoder turns are not on the key-walker hook.** A turn is a type-1 record (finding 155:75-77; finding 71:70,122): the key walker `0x4011c79c` (DT2) and `0x4011e110` (DN2) is not entered for it. Two sites exist, both **[D]**: the **dispatcher** `0x4011c674` on DT2 and `0x4011dfe8` on DN2 (finding 71:70,122; it walks the view list in the UI task), and the **poster**, the `EncoderEvent` constructor at DT2 `0x40030b64` / DN2 `0x4002c55c` (finding 155:75; it runs on the runner side and queues the event). **The hook goes on the dispatcher**: it runs in the UI task like the key hook, so a `turn` callback runs in the UI context with no new task rule, and it sees the event the views would see; the poster runs before the queue and in another context. `ports/fw/input.toml` has only `cf.input.site.key_event_walk` and `cf.input.hook.key_event` today. The new entries are `cf.input.site.encoder_walk` (a `cf_func` hash read from cfdb on the DT2 and DN2 images, offset 0, len 8, the form of the key site) and `cf.input.hook.encoder_event` (mode `before`, context `ui`), the liveness check `tools.coldfire.liveness` on both images to name the live registers (the key hook's result, only flags dead, is a starting guess and is **not** assumed), and a stub `encoder-walk.s` beside `key-walk.s`. The Syntakt address is **[O]**: resolve the hash on 1.42; a device without the entry has no turn callback. Size: 3 to 4 h of the 7 to 8 h of step 4. `core/input` owns it, with a small table `encoder_subscribers` (the `key_subscribers` pattern) of which `core/ui` takes one row; it offers the turn to the top module view only when that view has a `turn` and is the firmware's top view (8.6a), else the stock dispatcher runs. A page gets `turn(arg, encoder, detents)`, in `dk_ui_view_desc` (today `draw`, `key`, `closed` only: `sdk/include/dk/platform/ui.h:139-145`). A turn has no up, so the capture table has nothing to record for it. An encoder push (firmware indices 41 to 48 on the DT2 and DN2, 40 to 47 on the Syntakt) is a key and follows 8.5. The `EncoderEvent` layout (encoder number, detents, push flag) is **[O]** (finding 155:286); step 4 reads it from the image first.
- **Possible existing bug, to check first.** `mv_key` is slot 2 of the module views' copied vtable and reads the event as a `KeyEvent` (`code` at +0xc, `flags` at +0x10; `runtime/platform/ui/src/module_views.c:37-41`). Finding 155 line 75 calls `0x4011c674` a "sibling user of the offer loop", which suggests the encoder dispatcher walks the same view list and may call the same vtable slot with an `EncoderEvent`. If it does, `mv_key` reads the wrong fields of an encoder record: the "code" is whatever the `EncoderEvent` holds at +0xc, which can be mapped to a key, or to none (then the guard at `view_pool.c:204` returns 1 and **every encoder turn is swallowed while a module page is open**), and a stray `key` callback with a bogus key. Not proven: a one-run check (open a module page, turn an encoder, read the stock parameter and the view's `key` calls) settles it in step 1; if it holds it is recorded as an existing bug, **[C]** against 8.2's statement that the module views see keys only, and fixed by an event-type check in the vtable slot or by the encoder hook above.
- The synthetic up of 8.5 rule 4 is delivered through `key`; a page has no other release hook.

### 8.8 The declaration: a const table in C, a standard exported name

**[C] 2026-12-21:** the binding table is `dk_module_bindings` of `dk_binding_def` entries (`target`, `source`, `code`); it replaced `dk_module_key_bindings`, which the packer and the device refuse (`sdk/include/dk/platform/bindings.h`). The names below are the current ones.

Shortcuts are declared in C only. `module.toml` has no shortcut section. The module exports two const tables under standard names, each with a `_count` word (`dk_module_actions` and `dk_module_bindings`; the example is in 8.8b):

```c
static void open_page(void *arg, uint32_t index);

const dk_action_def dk_module_actions[] = {
    { .size = sizeof(dk_action_def), .id = "mantra", .label = "Mantra page",
      .kind = DK_ACTION_TRIGGER, .on = open_page },
};
const uint32_t dk_module_actions_count = 1;

const dk_binding_def dk_module_bindings[] = {
    { .size = sizeof(dk_binding_def), .target = "mantra", .source = DK_SOURCE_KEY,
      .code.key = { .hold = DK_KEY_TRK, .press = DK_KEY_PAGE } },
};
const uint32_t dk_module_bindings_count = 1;
```

- Plain designated initialisers, no macros. `hold` and `press` are logical keys (`DK_KEY_*`, `dk/shared/keys.h`) or a key group (`DK_KEYGROUP_TRACK`, generated from the `[[group]]` names, the same value space in a 16-bit field); both keep the table device-neutral, and the service or patchkit resolves them per device. `off` and `arg` are optional (`NULL`); the callbacks are `void (*)(void *arg, uint32_t index)`, `index` 0 for a single key and 0 to n-1 within a group, as section 3 (the example in the brief of this change had no `index`; groups such as track-solo's need it, so the type keeps it, **[O]** for Em).
- **The structs are new and clean** (`sdk/include/dk/platform/actions.h` and `bindings.h`): `size` first (the byte size of the entry, which is also the stride of the array); the fields are in 8.8b. A later field is appended and `size` tells a reader how many it can use; no field is reused. Everything in this API is 0.x: no compatibility reading of the old `dk_shortcut_def` (`id`, `keys[2]`), no old export.
- **Removed from the design** (none of it is built beyond milestone a, and milestone a's pieces go): `[[shortcut]]` in `module.toml`; `ShortcutDecls` (`packages/patchkit/src/shortcut_decl.rs`); the generated `DK_SHORTCUT_*` constants and the per-device key list in the module header; `scope` in the manifest; `dk_shortcuts_open`, `dk_shortcuts_bind` and `dk_shortcut_add`; the drift checks, the `SHORTCUT_UNBOUND` log and the "declared but unbound" conformance case; the "undeclared name" patchkit error. There is nothing to drift: the table is the declaration and the code. **[C]** against sections 3 and 4a, whose declaration and bind text this section replaces; the key groups, the clash rule and `BindingLayers` stand.
- **[C] by 8.8b:** a module with only actions needs no service, and default key bindings give a HARD need on `shortcuts` (Em, 2026-12-15; the first 2a write was soft, and a soft need loads no provider). Patchkit writes that need when the extracted key-binding table is not empty (the step that writes the record-kind needs, `record_kind_needs`, `packages/patchkit/src/dkm.rs:245-262`), so `extra_services = ["shortcuts"]` is no longer written by hand. (`packages/dkheader/src/inferred_needs.rs` is about memory, not services; see the last bullet of step 4.)

**Pack-time extraction.** Patchkit reads the table from the built module, in `pack`, with no firmware and no running code, the way it reads the `dk_module` record today. `packages/patchkit/src/dkm.rs` has `module_record(image, relocs, at)`, which reads the four function words of `dk_module` at its image offset and requires each to carry a base-relative relocation (an import or a bare nonzero word is an error). The extractor is `module_shortcuts` in `packages/patchkit-module/src/module_shortcuts.rs`:

1. Find the symbols of each table, `dk_module_actions` with `dk_module_actions_count` and `dk_module_bindings` with `dk_module_bindings_count`, in the `.dko` symbol table (the way `at` of `dk_module` is found); a table and its count are optional together.
2. Read the count word (plain data) and the first entry's `size` word, which gives the stride; refuse a stride below the fields this version knows, a count over the declared limits (`[limits.module_shortcuts] module_actions` 16, `module_key_bindings` 8), and a table that runs past the image.
3. For each entry: `action` and `label` are base-relative relocations, so the word is an image offset, and the NUL-terminated string is read from the image (a `.rodata` string: its word carries an ordinary base-relative relocation, kind 0 of `cf.32`, whose target is a data section and not a function, `dkm.rs:892-907`; the word is the string's image offset; bounds checked; the label 1 to 23 printable characters, the action lower-case letters, digits, `-` and `_`, unique in the table, the rules of the old `shortcut_decl.rs` moved here); `hold` and `press` are plain 16-bit values, checked against the key list and the group list of `sdk/sdk.toml` and, per device in the module's `ports`, against that device's keys file (a group with no key on a ported device is an error, as `patchkit gen` does for the press now); `on` and `off` follow the `module_record` rule (a base-relative relocation to a function of the image, or zero for `off`); `arg` is a relocation or zero.
4. **[C] 2026-12-16: no shortcut data goes into the header.** The header holds only what the core or tools need to identify, check, load and connect a file; a service finds its data in a module through a named export. Patchkit writes the four symbols (`dk_module_actions`, `dk_module_actions_count`, `dk_module_bindings`, `dk_module_bindings_count`) as `EXPORTS` items of the content module: name hash and image offset, no flag bits, inside image plus bss, at most 64, never published or linked. The shortcuts service reads them from the loaded module at attach, through `CoreApi::header_items`. Host tools (the Transfer page, the manager, the planner) read the packed file's image through the same exports. A module with exports declares runtime 0.19.0 as its least. Tags 19 and 20 are retired and must not be reused. Protobuf is not used in the header either; it stays the plan for saved user bindings and workbench queries (8.17).
5. **Stock check.** With the declarations at hand, patchkit runs the existing `StockKeys` check (`packages/patchkit-contract/src/stock_keys.rs`) over the module's ports: a default that takes a stock combination is a **warning** at pack time, hard wording for a global one. It is not an error, as in section 7a.

What the exports give, before load: the Transfer page and the shortcuts manager list a module's actions and default keys without loading it (reading the packed file's image through the exports), and the planner shows clashes between modules to be installed together.

**At load. [C] 2026-12-16:** the loader hands over nothing and the service reads the exports of the loaded module at attach (`Provider::attach`, step 2b). The earlier text follows. The loader resolves the header entry's offsets against the placed image and hands the table to the shortcuts service (a new part of the provider contract for services that own a header tag: `declared(module, table, count)`, run at the commit, after `init`, in the pass that already collects the service's records), which reads `action`, `label`, `on`, `off` and `arg` from module memory with no module call, resolves the keys through `BindingLayers` (the default, then overrides), checks clashes, and binds the callbacks itself. A module makes no bind call for a global shortcut. The exact seam (a new service part or an existing records pass fed from the header) is **[O]** for the step-2 reading of `loader/commit.rs`.

**The service does not check stock combinations at load.** The stock key data (`devices/*-keys.toml`) is host data: it is not on the card, and carrying it would cost image bytes and an extra table per device for a warning. The pack-time check covers the default, which is what the module's author controls. A binding the user overrides onto a stock combination is the user's choice (section 6: the service binds it when the user picks it), and the shortcuts list marks it from the host-side data of milestones b and c. If Em wants a load-time refusal later, patchkit could set a `STOCK` bit per entry for the devices in `ports`; the service would then refuse a global default with the bit. Not planned. **[C] 2026-12-16:** there is no header tag to carry such a bit now.

#### 8.8a Scoped shortcuts

**[C] 2026-12-16:** the design below replaces the earlier one, in which a view passed its own const table in `dk_ui_view_desc` (`shortcuts`, `shortcuts_count`) when it opened. A view passes no tables when it opens, and there is no limit per view (`view_shortcuts` is gone). There is one pair of tables per module, read at attach (8.8).

Built in step 3 (runtime 0.20.1): an action names where it applies in an appended field `scope` of `dk_action_def`, declared once in `[limits.module_shortcuts]` of sdk/decl (`action_def_scope`, and `action_def_bytes_v1` for the version 1 entry). It is the `id` of a view the module opens; null is global. Version 1 entries of 40 bytes (no `scope`) read it as null, through the entry's `size` (8.8).

```c
{ .size = sizeof(dk_action_def), .id = "page-clear", .label = "Clear page",
  .kind = DK_ACTION_TRIGGER, .on = clear_page, .scope = "mantra-page" },
```

- The service asks core/ui which page is on top (`ui_scope_info`, 8.6a). A scope is decided when the chord starts (8.6a): nothing is activated or dropped when a view opens or closes. The scope is the owner and the page `id`: two modules may name a page alike. `patchkit pack` checks that a non-null scope is a string inside the image; it cannot know whether the module opens such a page.
- A scoped action counts toward the 16 in total (`[limits.max] shortcut_bindings`) like any other.
- Precedence between scopes is 8.8c.

#### 8.8c Precedence (Em, 2026-12-16, built 2026-12-20)

When more than one binding takes the same chord, the order is: the focused component, then the page, then global. Confirmed by Em on 2026-12-16.

- The order is one rule in one place in the shortcuts service, so that it stays easy to change. Modules only declare scopes. Components only declare the chords they use, as data (in dkcontrols, owned by the design system work). Neither encodes the order.
- Conflicts are shown in the shortcuts manager. They are not refused at pack.
- Component scopes come after dkcontrols is wired into C. A page has one focused component at a time.
- **The rule as built** (`Precedence`, one file): if the top page is modal, no page or global shortcut fires; else if the press matches a chord of the focused control (a key, or a key group of the device, with the event's flag bits set and clear as the chord says), no shortcut fires; else the page's bindings, then the global ones. A binding for a page that was not on top when the chord started never fires. The chord match is the event's own flags word, the same bits a module's `input` gets.

#### 8.8b Actions separate from key bindings (Em, 2026-12-14)

The table above mixes what a module offers (an action and its callback) with how it is triggered (keys). Em decided to separate them, so other inputs (a MIDI-mapping service later, see 8.16) can bind the same actions without changing modules. The module exports two const tables under standard names. The callback signatures follow 8.8.

```c
static void open_page(void *arg, uint32_t index);
static void set_density(void *arg, uint32_t index, int32_t value);

const dk_action_def dk_module_actions[] = {
    { .size = sizeof(dk_action_def), .id = "mantra", .label = "Mantra page",
      .kind = DK_ACTION_TRIGGER, .on = open_page },
    { .size = sizeof(dk_action_def), .id = "density", .label = "Density",
      .kind = DK_ACTION_VALUE, .min = 0, .max = 32, .set = set_density },
};
const uint32_t dk_module_actions_count = 2;

const dk_binding_def dk_module_bindings[] = {
    { .size = sizeof(dk_binding_def), .target = "mantra", .source = DK_SOURCE_KEY,
      .code.key = { .hold = DK_KEY_TRK, .press = DK_KEY_PAGE } },
};
const uint32_t dk_module_bindings_count = 1;
```

- **Actions** (`dk_action_def`): `size` first, `id`, `label`, `kind` (`DK_ACTION_TRIGGER` with `on` and an optional `off`; `DK_ACTION_VALUE` with `min`, `max` and `set`), `arg`. A trigger action may also be bound to a key group (the `index` argument, as track-solo needs).
- **Key bindings** (`dk_binding_def`): `size` first, `target` (an action `id` from the same module), `source` and, for a key source, `hold` and `press`, with logical keys or a key group as in 8.8. They are only default bindings: the user's overrides (`BindingLayers`) replace keys, never actions. ~~A value action has no key binding today; it is there for the editors and for 8.16.~~ **[C] (2026-12-21):** value actions go away: a parameter is set through the ParameterStore path (extensible architecture 4.4, `set(id, track, value)`), not through an action.
- **One registry of actions, one per input of bindings:** the shortcuts service keeps the actions of every loaded module (`ActionRegistry`) and its key bindings (`KeyBindings`). A later MIDI service would keep its own bindings over the same `ActionRegistry`, read through an export of the shortcuts service, so no module is read twice. The manager (milestone c) lists actions with every binding of every input.
- **Patchkit reads both tables** at pack. **[C] 2026-12-16:** it writes no header tag for them; the four symbols are exports of the module (8.8). A binding that names an unknown action is a pack error.
- **Scoped (8.8a):** **[C] 2026-12-16:** a view passes no tables. An action names its scope in the appended field `scope`.
- **[C] (Em, 2026-12-21):** value actions go; a parameter is set through the ParameterStore path (extensible architecture 4.4). The text below is kept as history.
- **Parameters are actions automatically (Em, 2026-12-14; deferred to milestone c: step 2b registers no setting).** Every declared parameter is also a value action, with no second declaration: a typed setting in `workbench.toml`, or a generator parameter of sequencer-change.md 12.9. Its id is the parameter's name, its range is the declaration's, and setting it goes through the parameter's own path (the setting write, or the generator parameter's store). A parameter may carry an optional `action` field: a different id, or `false` to opt out. Trigger actions (open a page, next generator) are code, so they stay explicit in `dk_module_actions`.
- **Actions create no service need; key bindings give a HARD need (Em, 2026-12-15).** A module whose header carries only actions needs no input service: the tables are const data of the module, at no runtime cost. A non-empty `dk_module_bindings` gives a HARD need on `shortcuts`, written by patchkit, so the provider loads for the module and the defaults apply (this replaces the hand-written `extra_services = ["shortcuts"]`, and the soft need of step 2a, which never loads a provider). Soft needs keep today's meaning (never refuse the consumer, used when loaded); load-if-available is deferred until a genuinely optional case such as a MIDI service.
- **Input services discover actions.** When the shortcuts service, or a later MIDI service, loads, it reads the actions of every module already loaded. It also reads each module loaded afterwards, through the loader seam of step 2b. A user can then bind keys (or MIDI) to any action through the manager after the fact, stored as override settings, per project through the overlay. A module's own default bindings apply first; the user's overrides win.
- **Effect on the order:** step 2a grows by about an hour (two structs, two extractor passes, the action-id check). The service's binding path in step 2b reads actions, then bindings. Mantra's tables (step 4) declare its page trigger and, once 12.9 lands, its generator parameters as value actions.

**Follow-up step after 2b (docs only, not built in 2b): typed action descriptors (Em, approved 2026-12-15).**

- An action gains a per-kind typed descriptor in a union: `.value` is a `dk_action_value` {`size`, signed `min`/`max`}; `.choice` is a `dk_action_choice` {`size`, `labels`, `count`}; a trigger carries none.
- `min` and `max` move from `dk_action_def` into `dk_action_value`, and they are signed.
- Extensible: a new kind adds a descriptor struct and a union member; a descriptor grows by appending fields, read through its `size`.
- Patchkit checks that kind and descriptor agree at pack: the descriptor's `size` matches its kind, and the descriptor is null for a trigger.
- Rejected: a serialized data field and a generic `void *data` in the authoring C struct (no compile-time checks, a parser in the module, casts). **[C] 2026-12-16:** the header holds no shortcut data, so nothing there is encoded as protobuf; see 8.17 for saved user bindings.
- Step and curve descriptors come later.

### 8.9 Other users of the same path

- **track-solo** (hold NO, press a track key): no view, only `on` and `off` in the UI pass (`modules/tool/digikit/track-solo/src/c/track_solo.c`). It has no stuck-key exposure today, since it never takes a key from the firmware. It has the weaker flaw of rule 3 of 8.3: if `shortcuts` reloads while the track key is down, the swallowed set is zeroed (`start_in`, `shortcuts.rs:256-260`) and the track key's up reaches the stock firmware without its down. 8.5 rule 5 closes it. Its declaration becomes a const table (step 2).
- **Every module view** (`dk_ui_view_open`: settings pages, `ui-demo`, text input): same loss whenever a view opens while a firmware key is held (YES is not exposed because of the defer, `view_pool.c:199`; TRK and FUNC are the stock modifiers that push their own views).
- Overlay views (`DK_UI_VIEW_OVERLAY`) take no keys (`view_pool.c:195-197`) and carry no shortcut table.
- **Shortcuts reload** (`start_in`) is exposed as above; its scenario test is in 8.10.

### 8.10 Tests, lowest level first

1. **Unit, host Rust of `core/input`** (`runtime/platform/input/keys/src/key_walk/tests.rs`): `KeyCapture` over scripted events (8.12a). Every subscriber sees every event (a second subscriber sees the up the first one claimed); a down passed then an up arrives with a view above (receiver `FIRMWARE`, the walker is told to pass, `key_new_down` is 0); a subscriber claims a down and its up is consumed whatever it returns; unsubscribe between down and up gives `ORPHAN` and the up is consumed once; **repeats:** a repeat of a `FIRMWARE` down never reaches a module view (also when the firmware encodes it as a plain press), a repeat of a `ROUTED` down goes to `route` and keeps the cookie, a repeat of a `SUBSCRIBER` down is consumed; an up with no entry passes; a view returning 1 for everything cannot take a `FIRMWARE` up; a view close gives synthetic ups then `ORPHAN`; a fault gives `ORPHAN` without a call; **the race of 8.5a** (`A down, B down, A up` with no bitmap read anywhere: A's up still follows A's entry); **two modifiers** (TRK down, FUNC down, PAGE down claimed, the ups in each of the six orders: every up follows its own entry); an index of 64 or more is counted and passes; **Syntakt indices** (a trig key as index 24 to 39 records and releases like a DT2 key). A stale cookie is a `core/ui` test (2). Decision logic only.
2. **Unit, `core/ui` host** (`runtime/platform/ui/host/tests/c/`): the synthetic up arrives before the slot is freed and `closed` runs after; a `key` that closes or opens a view during it does not corrupt the slot (the close-order risk of 8.5a, each case: close inside, open inside, `closed` opening a view into the freed slot, the deferred close racing the unwind, a `YES` close deferred to the release as today); the generation (`v->count`) increments on reuse and a cookie of the old count is consumed with no module call; `ui_fw_top_view` over a fake stack (top, covered by a dialog, empty); with `DK_UI_VIEW_PASS_TRACK_KEYS` only TRK and the track group pass and every other unused key still returns 1 (the guard of 8.7); the scope rows are called on open, close, unload and fault.
3. **Unit, shortcuts** (`services/shortcuts/tests/state.rs`): the chord hand-off over fake events (hold down, trigger down, hold up, trigger up): the hold key passes, only the trigger's events are consumed, `held` is cleared by the hold's up even when the view above would have eaten it; a VIEW binding matches only while `ui_top_view` names its view and leaves with it; clash over a view against a global binding; the table is read from module memory and its keys resolve through `BindingLayers`; a two-modifier hold (hold TRK while FUNC is also down) matches only the declared pair; a key repeat of the trigger is swallowed with no second `on`.
4. **Unit, patchkit** (`packages/patchkit`, beside `dkm.rs`): `module_shortcuts` over small built objects: a valid table; a missing count; a stride below the known fields; more than 4; a bad label or action; a duplicate action; `on` as an import or with no relocation; **the `.rodata` string relocations as well as the function pointers** (`dkm.rs:164-193` checks the function words; the same is checked for `action` and `label`): a string word with a kind-0 relocation into a data section (valid), a string word with no relocation and a nonzero value, a string with an import-kind relocation (`1 << 24 | i`), a string whose offset is outside the image, a string with no NUL before the end of the image; a group with no key on a ported device. The exports of both tables (name hash and image offset) as items of the header. The stock warning is `StockKeys`' own test.
5. **Host test of the shortcut-to-page hand-off** (`core/runtime:test-assembly`, `runtime/core/scenarios/src/shortcuts_scenarios.rs`, no firmware): the real shortcuts service, `core/input` and `core/ui` with a fixture module that opens a page from a global table entry (`tests/fixtures/modules/shortcut-demo`, now a const table): the same four-event hand-off, the unload of the module with a key down, a shortcuts reload with the track key down, and a view-scoped table that is active only while its page is on top.
6. **One device key-script test per device** (DT2, DN2 and Syntakt; device level only because the firmware's own `TrackSelectionView` is what it reads): hold TRK, tap PAGE, release TRK inside the page, tap NO, tap PLAY (`down:TRK`, `tap:PAGE`, `up:TRK`, `tap:NO`, `tap:PLAY`). It asserts, with no hard-coded vptr: (a) the view stack after `tap:NO` **equals the stack read before the script**, compared as the sequence of view objects' first words, read with `viewStackFacts(device)` and `readViewStack` of `packages/test-support` from the `[ui]` table of that device's file (all three devices have one: `devices/digitakt-ii.toml:305`, `digitone-ii.toml:284`, `syntakt.toml:93`); the DN2 control value `401e2b68` of 8.1 is a reading, not a pin; (b) PLAY opens no dialog (the stack after `tap:PLAY` equals the stack before); (c) the capture table is empty. **Read path for (c):** `input_keys_info` (`src/rs/src/keys_info.rs`, magic, version, slots, `key_subscribe`, `key_unsubscribe`) gains the address of `key_capture` and its length (its version rises); the test reads those two words and the table through the session's guest-memory read (the call `readViewStack` uses for the Brain pointer), and asserts every entry 0; the `KEY_ORPHAN` and `KEY_MASKED` counters are the same kind of read. On the Syntakt the keys are the firmware indices of 8.5 (the trig keys 24 to 39; the ones that select a track are trigs 1 to 12, finding 138:134), and the key names in the script go through `devices/syntakt.toml [input.keys]`, so the script is the same. Whether Syntakt has a track-select view that TRK pushes is **[O]**; the assertion holds either way, since it compares the stack with itself. A second script per device holds TRK, taps a track key, releases TRK and compares the stack (the `DK_UI_VIEW_PASS_TRACK_KEYS` case of step 4, DT2 and DN2 first). It waits on view-stack changes and runtime events, never wall time. The script steps `down:KEY` and `up:KEY` (`Ui.hold` in `rig/ui.ts`, a step in `dev/steps.ts`) exist for it; the temporary versions used for the reproduction are the starting point.

The existing `tap` with `held` is not the scenario: it releases the hold key right after the trigger, before the UI pass opens the page.

### 8.11 Track-solo and shortcuts-reload exposure

Both stay in the scope of 8.5: track-solo needs no module change beyond its table; its protection is the table. The reload case (8.9) is covered by test 5.

### 8.12 Mantra page

- **Closing on NO** needs no state beyond 8.5: `key` closes the view on the NO down (`mantra_page.c:87-88`) and NO's up has its receiver. Its declaration `hold = TRK, press = PAGE` becomes a const table (step 2).
- **It becomes the editor of the selected track** ([sequencer-change](sequencer-change.md) 12.8 and 12.9, on `origin/plan/rhythm-generators`): on or off, the generator, and that generator's declared parameters on the encoders. "NO LANE DRIVES A TRACK" disappears: an undriven track shows "T3 OFF" and the labels.
- **Pass-through.** TRK + trig changes the selected track while the page is open. **[C] 2026-12-16:** the flag `DK_UI_VIEW_PASS_TRACK_KEYS` is dropped; the key rules of 8.7 apply (a full page passes TRK). The page re-reads the selected track on each draw (`mantra_page.c:53-82` does this for lanes).
- **Encoders:** `turn` of 8.7 consumes the encoder turns the page edits, so the stock knobs do not change the track's sound below it.
- **Open:** where the page reads the selected track (the stock Brain field, or a service) is not settled here.

### 8.12a Code structure

The rules: composable and unit-testable parts; one owner per concept, named by a noun, with verbs as methods; state private and changed only through the owner's methods; one concept per file, named after the noun (C: one `.c` and `.h` pair per concept; `lib.rs`, `mod.rs` and `module.toml` hold no logic); DRY. Each owner below is unit-tested over fakes without firmware. Files are new unless marked *existing*.

**`core/input`** (Rust since step 2c: the crate `dkrt-input-keys` in `runtime/platform/input/keys/src/`, one file per concept, tests beside the code as `<file>/tests.rs`; the object crate `dkrt-input` in `runtime/platform/input/src/rs/`; the hook shim `runtime/platform/input/src/cf/key-walk.s`)

| Owner (file)                              | Private state                                                                 | Public verbs                                                                                                                       | Tested over                                                                    |
| ----------------------------------------- | ----------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------ |
| `KeyCapture` (`key_capture.rs`)           | the 64 entries (receiver words), the `Counters`, the route, the event being walked (`Cell`s: the route re-enters through `key_claim` and `key_unwind`) | `begin(code, flags)`, `receiver(code)`, `claim_subscriber(slot)`, `is_new_down(code)`, `claim_view(code, cookie)`, `dispatch(flags, live)`, `unwind(cookie, call)`, `set_route`, `count_masked` | scripted events through `KeyWalk`, fake subscribers and a fake route; no firmware |
| `Receiver` (`receiver.rs`)                | none: `enum Receiver { Firmware, Subscriber(SubscriberSlot), View { slot: ViewSlot, generation: Generation }, Orphan }`; an entry is `Option<Receiver>` (none: the key is up) | `to_word`, `from_word` (the published word: kind in the top byte, payload below), `view(cookie)`                                  | a table-driven test of the encode and decode                                   |
| `FirmwareKey`, `PanelCode`, `ViewSlot`, `Generation`, `SubscriberSlot`, `ViewCookie`, `KeyFlags`, `SlotSet` | none: newtypes with the checks of their range (a key index below 64, a slot below 16) | constructors and readers                                                                                                           | the tests of the owners that use them                                           |
| `ViewCookie` (`view_cookie.rs`; `view_cookie.h` in `core/ui` defines the same word) | none: the slot in the low byte, the generation above it, 24 bits                  | `new`, `from_raw`, `raw`, `slot`, `generation`                                                                                     | `receiver/tests.rs`; `core/ui` host tests for the cookie it makes               |
| `KeySubscribers` (`subscribers.rs`)       | the 16 slots (`key_slots` of the image is one: the column of the platform table `key_subscribers`) | `subscribe`, `unsubscribe`, `at(slot)`, `live()`                                                                                   | `subscribers/tests.rs`                                                          |
| `KeyWalk` (`key_walk.rs`)                 | none: borrows a capture and a subscriber table                                | `run(vc, event)`: reads the event, offers it to every slot in order, asks `KeyCapture` what to do, returns `Disposition`          | `key_walk/tests.rs`: the decision table of rules 1 to 8                         |
| image (`src/rs/src/image.rs`, `seams.rs`, `keys_info.rs`) | the statics `key_capture_state` and `key_slots` (`UiTask`: UI task only)   | the C seams `key_walk`, `key_subscribe`, `key_unsubscribe`, `key_new_down`, `key_claim`, `key_route_set`, `key_unwind`; the info table `input_keys_info` | the rig test `packages/patchkit/tests/key_subscribers.rs` on the ColdFire core; the device test of 8.10 |

Step 1's C files (`key_capture.c`, `key_walk.c`, `key_subscribers.c`, `key_seams.c`, `keys_info.c` and their headers) are gone; core/ui's host tests run the same Rust owner through `runtime/platform/ui/host/src/key_capture.rs`. The seams keep the C ABI of step 1 (`input_keys_info` words, version 2), so `core/ui` and `key-walk.s` are unchanged. `key-walk.s` stays assembly (rule 1: the hook at a firmware site with its stock registers); it calls `key_walk` and, under a nonzero interrupt mask, adds to the first word of `key_capture_state` (the `masked` counter, first in the `#[repr(C)]` capture).

**Language (Em, 2026-12-15, platform logic in Rust).** Step 2c made the port above: C and assembly stay only for firmware-site hook shims, Syntakt peer-CPU code and measured-tight interrupt paths.

**`core/ui`** (`runtime/platform/ui/src/`, host tests in `runtime/platform/ui/host/tests/c/`)

| Owner (file pair)                        | Private state                                                                   | Public verbs                                                                                                                 | Tested over                                               |
| ---------------------------------------- | ------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------- |
| `ViewPool` (`view_pool.c/.h`, *existing*) | the four `ui_view` slots (state, `count` as the generation, owner, firmware view, desc copy) | `open`, `close`, `close_owner`, `draw`, `key` (new downs only), `gone`, `poll`                                                | the fake `ui_view_fw` (*existing*)                         |
| `ViewRoute` (`view_route.c/.h`)           | none: it reads the pool through the pool's verbs                                | `route(cookie, code, flags)` (stale cookie: consume; otherwise mark the release, map the key, call the module's `key`), `claim(slot)` (after a used new down) | the pool over a fake firmware and a fake `key_claim`       |
| `ViewUnwind` (`view_unwind.c/.h`)         | the closing flag of the slot and the "inside a synthetic delivery" counter (kept in the pool through two small verbs) | `begin(slot)` (CLOSING, `key_unwind(cookie, 1)`), `finish(slot)` (free, `closed`), `drop_owner(owner)` (`key_unwind(cookie, 0)`) | host tests of the close order of 8.5a                      |
| ~~`TrackPassPolicy`~~ | **[C] 2026-12-16:** dropped with `DK_UI_VIEW_PASS_TRACK_KEYS`; the key and encoder rules of 8.7 replace it | | |
| **[C] 2026-12-20** `view_pool/top_page.rs`, `view_pool/chords.rs` (Rust, in the pool; built) | the chord list and modal flag of each slot (`ChordList`), forgotten when the slot frees | `top_page()` (the open, callable, full-screen slot whose firmware view is the top of the stack), `set_chords(handle, chords, count, modal)` | the pool over a fake firmware with a settable stack top (`host/tests/views.rs`) |
| **[C] 2026-12-20** `FwTopView` and `ViewScopes` of earlier drafts | dropped: the stack walk is the crate `dkrt-view-stack` (shared with the runtime), the scope is the owner and the `id` of the slot | | |
| `KeyDefer` (`key_defer.c/.h`, *existing*) | the queue of actions waiting for a release                                     | unchanged; `released(code)` is called by `ViewRoute`                                                                         | `defer.c` (*existing*)                                      |

**Language (Em, 2026-12-15; order changed 2026-12-16).** The view pool (`view_pool.c`, `view_route.c`, `view_unwind.c` and the slot generations) moves to Rust before step 3's behaviour, with no behaviour change (agreed with Em). The C files of step 1 are the form that move replaces. The owners and verbs of this table carry over.

`view_pool.c` (*existing*, 252 lines) mixes pool life, the key path and the close path, and `view_pool.h` shows the whole `ui_view` struct to every includer. Step 1 reshapes only what it touches: the close path (`gone`, `close_owner`) moves to `view_unwind.c` and the key path gets `view_route.c`; the struct stays visible to those three files only (the header splits into `view_pool.h`, public verbs, and a private `view_slot.h`). No other function is touched.

**The shortcuts service** (`services/shortcuts/src/`, tests in `services/shortcuts/tests/` over `FakeCore` and scripted key events) **[V] as built in step 2b.** One concept per file or folder; state is private; `shortcuts.rs` is the shell and holds no logic of the parts.

| Owner (file)                                              | Private state                                                              | Public verbs                                                                                                            | Tested over                                                    |
| --------------------------------------------------------- | -------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------- |
| `ModuleTables` (`tables/module_tables.rs`)                | none: a view over the core, the selection index, the image base and a `ModuleMemory` | `of(core, consumer)`, `actions(each)`, `key_bindings(each)`: the module's exports through `CoreApi::header_items` (read from the loaded module at attach) and, for each trigger, `on`, `off` and `arg` read with the generated layout; callbacks and strings are absolute pointers after loading, not `base + offset`, and must lie inside the image | `module_tables.rs`: both tables, an entry `size` above and below what the reader knows, empty; `attach.rs`: damaged modules |
| `ModuleMemory` (`tables/module_memory.rs`)                | the core and the module's range (`Consumer::image`: image and bss)         | `word`, `half`, `text`, `inside`: each refuses (`E_FORMAT`) a read with any byte outside the range, and an odd address for a word or halfword; the only unsafe reads of `tables` | `attach.rs`                                                    |
| `ActionRegistry` (`actions/action_registry.rs`)           | the actions of every loaded module (`Action`: id, label, kind, range, callbacks) | `register`, `remove(owner)`, `find(owner, id)`                                                                     | `action_registry.rs`                                           |
| `KeyBindings` (`bindings/key_bindings.rs`)                | the bindings of all modules, and the `BindingLayers`                       | `bind` (the first owner of clashing keys keeps its binding), `unbind(owner)`, `resolve`, `declared` (a key or a key group on a device), `completed`  | `key_bindings.rs`, `state.rs`                                  |
| `BindingLayers` (`bindings/binding_layers.rs`)            | none yet (the layers are fixed: the module default)                         | `resolve(action, declared)`                                                                                          | `binding_layers/tests.rs`                                      |
| `ChordMatcher` (`chords/chord_matcher.rs`)                | the held keys (`KeyState`), the active binding and its press key           | `press(key, bindings)`, `release(key, bindings)`, `end_owner`, `reset`, `active`                                        | `chord_matcher.rs`, `state.rs` (a group index, a second press) |
| `KeyFlags` (`chords/key_flags.rs`)                        | none                                                                       | `classify(profile, fw_flags)`                                                                                          | `state.rs` (every device profile)                              |
| `Shortcuts` (`shortcuts.rs`)                              | the pending-call ring and the parts above                                  | `Provider` (`attach` registers and binds, `detach` removes and unbinds), `Ticker`, `Query`, `on_key`, `dispatch`        | `attach.rs`, `contract.rs`, `state.rs`                         |

`attach` runs for a module that has the service as a need (hard, for default key bindings), also for a module loaded live and for a reload (a detach and an attach: nothing of the old file stays). A key group of a binding is resolved by the device profile (`DeviceProfile::key_group`, generated from the device's keys file), so the tables stay device-neutral. A value action is registered and has no key binding (parameters as value actions are milestone c).

**Patchkit and the header** (`packages/patchkit/src/`, `packages/dkheader/src/`)

| Owner (file)                                      | Private state                                       | Public verbs                                                                                                       | Tested over                                                       |
| ------------------------------------------------- | --------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------ | ----------------------------------------------------------------- |
| `ModuleShortcuts` (`module_shortcuts.rs`, folder `module_shortcuts/` with `tests.rs`) | none: a pure function over the image bytes, the relocations and the symbols | `extract(image, relocs, symbols) -> Result<Vec<ShortcutDecl>>` (the rules of step 2: stride, count, strings, keys, `on`, `off`, `arg`) | small built objects; the `.rodata` and function relocation cases |
| `ShortcutDecl` (`shortcut_decl.rs`, *existing*)   | the entry's fields (`action`, `label`, `hold`, `press`, offsets)               | the entry type, its validation; the `[[shortcut]]` parser of this file goes in step 2b                              | the existing tests, cut to the entry rules                         |
| ~~`ShortcutsTable` header table~~ | **[C] 2026-12-16:** gone. The header holds no shortcut data; the packer writes the tables as `EXPORTS` items (8.8). Tags 19 and 20 are retired. | | |
| `StockKeys` (`stock_keys.rs`, *existing*)          | the device key data                                 | the stock check, now over the extracted entries                                                                    | its own tests (*existing*)                                         |

`dkm.rs` (*existing*, 2695 lines) holds far more than one concept; the extractor is **not** added to it. Step 2a adds `module_shortcuts.rs` and calls it from the one place that today reads `module_record`; `module_record` and `MODULE_FIELDS` are not moved (that would be a refactor beyond the step). `inferred_needs.rs` is touched only for the range of `valid_tag` and its one test.

### 8.13 Implementation order and sizes (agent time)

The order is set so that no step ships a behaviour the next one has to take back: step 1 changes no view's return value, so it carries none of the full-screen guard's regression; the opt-in pass-through arrives with its first user.

| Step | Content | Size |
| ---- | ------- | ---- |
| 1 | `KeyCapture` in `core/input` (8.12a): every subscriber sees every event, the claim, the table of 64 firmware-index entries, the seams `key_new_down`, `key_claim`, `key_route_set`, `key_unwind` (`input_keys_info` version 2); in `core/ui` the route function, the close order with the synthetic up (the risk of 8.5a, with its tests), `ui_views_key` returning 0 for events that are not new downs; the service drops its `swallowed` set; the one-run encoder check of 8.7; `mise run check:layers` first; docs/ARCHITECTURE.md:191 ("the first subscriber that returns nonzero consumes") rewritten to the claim rule; host unit and hand-off tests, and the device key-script test on DT2, DN2 and Syntakt. No bitmap reconcile. Mantra and the guard are unchanged. This fixes the bug on its own. | 8 to 10 h |
| 2a **[V] merged** | The struct `dk_shortcut_def`, `module_shortcuts` (with its string-relocation checks) in its own extractor file (8.12a), the hard `NEEDS` entry, the pack-time stock warning, patchkit unit tests. **[C] 2026-12-16:** its `SHORTCUTS` tag 19 in `dkheader` is gone; the tables are exports (8.8). | 4 to 5 h |
| 2b **[V] merged** | The loader's hand-off, the service reads the table and binds at load, removal of `[[shortcut]]`, `ShortcutDecls`, `DK_SHORTCUT_*`, `dk_shortcuts_open`, `dk_shortcuts_bind`, `dk_shortcut_add` and the drift checks; the surface bump 0.11.0 to 0.12.0; conversion of track-manager, track-solo, the `shortcut-demo` fixture and mantra; the `module:new` template and the `digikit-module` skill examples. | 5 to 6 h |
| 2c **[V] merged** | Port `core/input`'s key capture from C to Rust (the platform-logic-in-Rust rule: C and assembly only for firmware-site hook shims, Syntakt peer-CPU code and measured-tight interrupt paths). `key-walk.s` stays assembly and calls into Rust; the capture table, claim, routing and unwind become a Rust owner with the same seams (`key_new_down`, `key_claim`, `key_route_set`, `key_unwind`), and the 26 named tests are ported. Not built in 2b. | half a day to a day |
| 3 **[V] built 2026-12-20** | **[C] 2026-12-16:** page scopes: the appended field `scope` of `dk_action_def` (8.8a), `ui_scopes` and `ui_scope_info` (the service asks core/ui which scope is on top), `ui_fw_top_view` (struct anchors' `users`, Syntakt check), the clash over scoped bindings, the precedence rule (8.8c), tests 2, 3 and 5. The view pool is in Rust before this step (view pool in Rust, below). | 5 to 6 h |
| 4 | **[C] 2026-12-16:** the key and encoder rules of 8.7 (they replace `DK_UI_VIEW_PASS_TRACK_KEYS`); the encoder hook on the dispatcher (`cf.input.site.encoder_walk`, `cf.input.hook.encoder_event`, liveness on DT2 and DN2, `encoder-walk.s`, the Syntakt address, `encoder_subscribers`, `turn` in the desc, the event layout read first); mantra's selected-track editor (sized in sequencer-change 12.8 and 12.9). Planned, after the view pool is in Rust. | 7 to 8 h for the framework |
| 5 | Milestone b and c: overrides as module settings through `BindingLayers`; the workbench shortcuts manager from the header and the registry. | 6 h and 6 h |

**Status and order (2026-12-16).** Steps 1, 2a, 2b and 2c are merged. The header cleanup is done in the PR that brings runtime 0.19.0: the tables leave the header and become exports of the module (8.8). The order from here:

1. Header cleanup (done in the PR that brings runtime 0.19.0).
2. The view pool (`view_pool.c`, `view_route.c`, `view_unwind.c`) moves to Rust, with no behaviour change (agreed with Em). It comes before any behaviour of step 3.
3. The key and encoder rules (step 4 of the table; 8.7).
4. Page scopes (step 3 of the table; 8.8a, 8.8c): **built 2026-12-20** with runtime 0.20.1 (the view pool is in Rust since step 2; the shared reader of the view stack, the info table `ui_scope_info`, `dk_ui_view_set_chords`, the `scope` field, the precedence rule and the page-scoped action of the `shortcut-demo` fixture with its device test). **[C] 2026-12-20:** on the DN2, holding TRK or FUNC pushes a stock view over the page, so a page checked at the completing press was covered; Em decided that the scope is decided when the chord starts (8.6a), and the device test (fixture shortcut [FUNC]+[DOWN]) is the proof. Open: the Syntakt device run, mantra's own page scopes (it is left alone), the chord lists from `dk_focus` (the focus glue of the design system calls `dk_ui_view_set_chords`).

Then the milestones of section 7. Step 2a's original text above (a `SHORTCUTS` tag) is replaced by 8.8.

### 8.14 Alternatives rejected

- A per-module fix (mantra's `key` returning 0 for TRK): fixes one module, leaves every other view and the next shortcut with the bug.
- Synthesizing a TRK up to the firmware when the page opens: the firmware's key bitmap says TRK is down, a synthetic up lies to the poll, and the real up then arrives as a second up. Grab routing needs no fiction.
- Swallowing the modifier: breaks stock combinations (TRK + PLAY) that the shortcut must leave alone.
- Trusting each view to return 0 for ups it did not take: one faulty module brings the bug back. The owner routes, not the view.
- Passing every unused key through an opaque view: lets keys act on the stock screens it hides (8.7).
- Declaring widget input in `module.toml`, or any shortcut there: menu rows and encoder turns are not remappable actions, and a declaration in two places (manifest and C) is what the drift checks existed for; the table in C is the one.

### 8.15 Open questions

- **[O]** Where the mantra page reads the selected track (the stock Brain field or a service).
- **[C] 2026-12-16:** closed. There is no `SHORTCUTS` tag: the tables are exports, tags 19 and 20 are retired, and `TABLE_VERSION` stays 4. A module with exports declares runtime 0.19.0 as its least (8.8).
- **[O]** The callback type: the brief's example had `void (void *arg)`; this design keeps `void (void *arg, uint32_t index)` for key groups.
- **[V]** The loader seam of step 2b (decided with Em, option 1): one generic core call, `CoreApi::header_items(at, tag, out)`, replaces `keys_of`; the core copies a tag's items and parses nothing, the format stays in `packages/dkheader`, and the shortcuts service reads the module's `EXPORTS` items in `Provider::attach` (**[C] 2026-12-16:** earlier it read the tags `ACTIONS` and `KEY_BINDINGS`, now retired). The loader already keeps the whole header table of every selected module, at boot and at a live load and a reload. **[O]** Whether the three view-stack struct offsets read correctly on the Syntakt (8.6a; the struct anchors exist, the device check decides).
- **[O]** Whether the walker is ever entered with a nonzero interrupt mask (`KEY_MASKED`, 8.5a); the Syntakt address of the encoder dispatcher and the layout of `EncoderEvent` (8.7); whether the firmware encodes key repeats as plain presses on every device (8.5 rule 2 does not depend on it); whether the encoder events reach `mv_key` today (8.7).
- **[C] (Em, 2026-12-21):** closed. The service owns the overrides, per project (section 9.1 and 9.2).
### 8.16 Future: other inputs (MIDI) (Em, 2026-12-14, not now)

Actions are the common currency; an input is a way to trigger one. A MIDI-mapping service could bind module actions to incoming MIDI:
- a CC to a value action, scaled from 0-127 to the action's range;
- a note, or a CC crossing a threshold, to a trigger action;
- perhaps program change to a choice.

It would reuse the action registry (8.8b) and the binding layers: module defaults if a module wants any, user overrides as settings, per project through the settings overlay. The manager would show key and MIDI bindings side by side, with clashes per input.

Unknowns before it can be planned:
- **[O]** where incoming MIDI channel messages (CC, notes) can be hooked in the firmware's MIDI task (the runtime handles only SysEx today), found statically first;
- **[O]** how mapped CCs coexist with the firmware's own CC handling of its parameters (which channel and which CC numbers are free, or the service consuming a mapped CC so the firmware does not also act on it).

Its own plan when Em wants it.

### 8.17 Actions and binders: the direction (Em, 2026-12-15)

Plan text only; nothing here is built. It sets the vocabulary and the order the later steps follow.

**Vocabulary.** It goes into the glossary of `docs/ARCHITECTURE.md` only when it is built.

- An **action** is what a module offers.
- An **action kind** is command (fires once), value (a number in a range) or choice (one of a list).
- An **input** is an event of some **input kind**: key chord, MIDI CC, NRPN, note, encoder turn, workbench control, LFO.
- A **binding** links an input to an action, with a layer: module default, user override, project.
- A **binder** is the service that owns the bindings of one input kind.

A binder maps an input to an action; when the input fires, the binder invokes the action. "Trigger" is avoided: Elektron's trigs and the action kind both use it.

**The descriptor follow-up** (after 2b and 2c; it extends the typed descriptors of 8.8b).

- `DK_ACTION_TRIGGER` is renamed `DK_ACTION_COMMAND`.
- Per-kind descriptors in a union: value has signed `min` and `max`; choice has `labels` and `count`.
- A `get` (the current value) is added for the value and choice kinds.
- Patchkit checks the kind against the descriptor at pack.
- Modules stay call-free: a surface reads `get` on a UI pass, and a module does not notify. A change notice can be added later if polling proves too slow.

**One typed model in Rust (Em, 2026-12-15),** shared by patchkit, the services, `dkheader` and the workbench (wasm).

- `Action { id: ActionId, label, kind: ActionKind }`, with `enum ActionKind { Command, Value { min: i32, max: i32 }, Choice { labels } }`. The kind is the enum tag, and each variant carries only its own fields.
- `Binding { action: ActionId, input: Input, layer: Layer }`, with `enum Input { KeyChord { hold: LogicalKey, press: KeyOrGroup }, MidiCc { channel, cc }, Nrpn { channel, number }, Note { channel, note } }`. Each binder matches only its own variants.
- Newtypes (`ActionId`, `LogicalKey`, `Layer`), not bare strings or integers.
- Defined once, in a crate that the tools and the device share: `dkheader`, or a small actions crate beside it.

Forms of the model:

- **Authoring** stays the C struct with the per-kind union: the module ABI, checked by the C compiler.
- **Pack:** **[C] 2026-12-16:** nothing is serialized into the header. The header holds no shortcut data (8.8): the tables are exports of the module.
- **Workbench and manager** read the tables from the packed file's image through the same exports and convert them into the typed model.
- **Live:** the shortcuts service converts the live C struct into the same model at attach, with no serialization on the live path.
- **User bindings** in settings: **[C] (Em, 2026-12-21)** saved by the binding list through `Settings`, one entry per rebind (section 9.2); the model serves the workbench link and export.
- **On the device:** bounded, no-alloc collections with the declared limits.

**Encoding: protobuf through the existing wire pipeline (Em, 2026-12-15).** It replaces the postcard proposal; postcard is recorded as considered and rejected, since it is a second wire format with weaker evolution rules.

- **Today's pipeline:** a module's `.proto` files are compiled by protox at build time, checked against the allowed bounded proto3 subset (`packages/patchkit-build/src/build/wire/schema.rs`: `(dk.max_len)`, `(dk.max_count)`), and a bounded C codec without allocation is generated (`wire/c_codec/`), with a size budget (`wire/budget.rs`). The workbench decodes the messages host-side.
- **For actions and bindings:** ONE SDK schema, `sdk/proto/dk/actions.proto`, next to `sdk/proto/dk/options.proto`.
  - `Action` has `oneof kind { Command, Value { sint32 min, max }, Choice { repeated string labels (bounded) } }`.
  - `Binding` has `oneof input { KeyChord, MidiCc, Nrpn, Note }`.
  - Field numbers give the evolution: an old reader skips unknown fields, and a `oneof` can gain members, so no length prefix or append-only rule is needed.
  - The model is typed everywhere from the one schema: Rust enums, TypeScript for the workbench, and the C codec.
- **The gap:** a RUST codec backend for the wire generator (bounded, `no_std`, no allocation, from the same checked schema) for the Rust device services. prost stays host-side, since it needs allocation.
- **Used for:**
  - **[C] 2026-12-16:** not the header items. The header holds no shortcut data (8.8); protobuf stays the plan for the two uses below;
  - **[C] (Em, 2026-12-21):** ~~user bindings in settings, decoded on the device by the binder services;~~ user changes are saved by the binding list through `Settings` (section 9.2); protobuf is used only for the workbench link and for export;
  - later, a generic workbench actions query (list, get, set).
- **Module authoring is unchanged:** modules write the C structs and never protobuf.
- **Deciding check, [O]:** the code size of the Rust backend's codec in the shortcuts service.

Three tiers of checking:

1. **Typed inside Rust:** exhaustive matches; a new kind or input is a new variant, and the compiler flags every match that misses it.
2. **At pack time, at the C boundary:** patchkit refuses a kind that does not agree with its descriptor, an unknown action id, a limit overrun and an id collision.
3. **At run time, for persisted user data:** a stored binding that names a missing action is kept, marked missing, logged and shown in the manager. A stored binding of an unknown (newer) input kind is skipped and kept intact.

Costs, **[O]:**

- **[C] 2026-12-16:** no header costs: the header holds no shortcut data (8.8), so there is no serialized item to size against `BOOT_TABLE_MAX`, and the encoding is not part of the header format. The encoding costs that remain are those of saved user bindings.

**Binder rules, for when a second binder arrives.**

- ONE action registry owner. It moves out of the shortcuts service; until then it stays behind a narrow read API, so the move is pure.
- A generic `BindingLayers` per binding kind.
- ONE dispatch path, on the UI task.
- Stable action ids. User bindings refer to them, and renaming an id breaks mappings; the SDK docs say so.

**Step 4, decision (a).** Mantra's page wires its knobs directly: the ui framework calls mantra's row handlers.

**Later, (b): the generic action-driven parameter page.**

- Knobs are bound to value and choice actions through an encoder binder, built with the design-system knob components (their steps 3 and 5) and parameters-as-actions (8.8b), brought forward from milestone c.
- The action registry becomes its own owner then, unless MIDI comes first.
- What (b) enables, each a later binder or owner with its own plan: MIDI and NRPN mappings with MIDI learn; a modulation matrix (sources to value actions, with a depth); snapshot morphing (two snapshots of action values, morphed by a control; choices switch at a threshold); macros; automation recording; presets and undo.
- **[O]** Base value versus modulated value, decided FIRST: modulation must not overwrite the user's base value, so either there are two entry points or the modulation owner keeps the base.
- **[O]** Actions are control rate (the UI task), not audio rate.
- **[O]** Exposing the firmware's own stock parameters as actions is a separate large item: a provider over port values, after firmware reading.

## 9. Milestones b and c: the shortcuts manager

Status (2026-12-26): parts A to D of the sequence are merged (#1303, #1336, #1354) and dropped key releases are merged (#1391, 8.5b). Milestone b is built and waits for review and its device proof: the service part and the device page (a two-level menu, `runtime/core/menu-list/src/shortcuts/`, over `ServiceBindings` on the resident link), the stock lookup and confirm, and saving the user's changes (9.6). The wire is `dkrt_abi::provider::shortcuts_wire`, the one owner of the layouts the service writes and the page reads. Milestone c is not started. This section replaces the short rows b and c of section 7. Decisions of Em are dated and marked. The design of the shared binding list is [extensible architecture](extensible-architecture.md) 4.4 and the one `Settings` interface is its 4.9 (PR 2d); this section says only what `shortcuts` does with them (decision 14 there). Code facts were read on main on 2026-12-21 **[V]**.

### 9.1 Decisions (Em, 2026-12-21)

1. **[C] (Em, 2026-12-21):** ~~The shortcuts service owns every user override of every module's action.~~ User changes of bindings are owned by one shared binding list in the system package, not by the service (4.4, decision 14 there). Modules own their defaults; the service owns everything about keys (chord matching, capture, stock keys, clashes, the scope of an action) and stores nothing. This settles the contradiction between section 5 and 8.6 in a third way; both texts are marked **[C]** above.
2. **[C] (Em, 2026-12-21):** ~~Overrides are plain settings of the service, per project through the settings overlay.~~ The binding list saves its changes through the one `Settings` interface with an explicit scope on every write: Project, or Device for "use for all projects" (4.4, 4.9). Protobuf (8.17) is used only for the workbench link and for export. The storage line of 8.17 is marked **[C]**.
3. **The device page is DIGIKIT > SHORTCUTS in the system package** (`track-manager.md` follow-up, "or a module" settled), built from the design system's list and focus components, listing from the service through the resident `dkrt_service_query` link (`runtime/core/src/rs/src/package/menu_link.rs`), changing bindings through the binding list and capturing through the service command. No new SDK import (Em, 2026-12-21).
4. **The workbench panel is read-only first:** the list and the plan-time warnings, reading defaults and user changes through the same binding list. Editing from the workbench is a follow-up (Em, 2026-12-21).
5. **Bindings table (Em, 2026-12-21):** modules declare `dk_module_bindings` (source kind: key, CC, NRPN, note; target: an action or a parameter), which replaces `dk_module_key_bindings` (users: mantra, track-manager, track-solo, two fixtures). The rename lands in milestone b, after part D merges; milestone b is its first user (4.4). **[C] (Em, 2026-12-21):** the one table is named `dk_module_bindings` (settled in milestone b); a module has no other bindings table.

6. **Commands (Em, 2026-12-21):** a `Command` part beside `Query` with a resident `dkrt_service_command`; a query never changes a service (b.1). A rebind may take a stock combination, `global` included, after the stock confirm (`dk_ui_confirm`) that names what the combination does on stock.
7. **The device page (Em, 2026-12-22):** a two-level menu. Level one lists modules, each with its action count and a `!` when one of its actions clashes. Level two lists one module's actions, one line each, label left and keys right, with a one-character mark: `!` clash, `*` stock combination, `P` page-only, `+` changed. There are no notes under the rows (dropped for now). Only the capture prompt uses the bottom line. It is built host-first, with key-script stories. The mark column moves into `column_row` in the design system's PR B, and the page will use one `dk_focus` per level (PR B).
8. **Capture (Em, 2026-12-22):** capture belongs to the page that started it and ends at the next key press when that page is no longer on top. Starting a capture with no page on top is refused (E_CONTEXT). An unknown `Q_LIST` kind is refused loudly (E_CONTRACT), not answered with an empty list. The command part needs a `command_part` runtime floor.

### 9.2 Milestone b: the binding list, the service, the device page

**b.1 The service (`services/shortcuts`).** Owners are nouns; each has private state and verb methods.

- `Q_LIST` (`services/shortcuts/src/query.rs:20`; the wire is `runtime/core/abi/src/provider/query_list.rs`) lists the bindings in the table today, one item kind (`LIST_KIND_BINDING`) with a body of the action hash, the label, and four flag bytes. It becomes a list of every action, an unbound one included, with: the scope (part D: global or the view id), the keeper and the clash (which owner holds the keys), the full hold key and press (a group as first key and count, `KeyRange`), and the layer that decided the keys (module default, all projects, project; the service reads it from the list). The body grows by appending fields; the reply keeps its item `size`.
- `Binding.disabled` (`bindings/key_bindings.rs:24`) means two things today: another owner keeps the keys (a clash), and a key has no panel code on the device (inactive, `lacks_key`). It is split into `clashed` and `inactive`, so the page marks them differently and a rebind of a clashed binding can free it. A clash and a missing key stay in the service: it knows keys, the list does not.
- `BindingLayers` (`bindings/binding_layers.rs`) is replaced by `KeyBindings`, a table derived from the binding list and stored nowhere. The service keeps keys only and pulls everything else through the `CoreApi` reads of extensible architecture 4.4, the one home of their names: `bindings_revision()`, `bindings(kind, from, out)` (rows of `BindingRow { source, target: TargetId, owner: ModuleOwner, layer }`, layers resolved, in module load order), `action(target, out: ActionInfo { scope, kind, label })` and `fire(target, index, down)`. Settled 2026-12-21:
  - The key source is 4 bytes: hold u16 BE, press u16 BE, logical keys as in `dk_binding_def`; a group is a press value (`DK_KEYGROUP_*`). Hold 0 means no hold in the format and is inactive: the service marks such a row inactive until single-key bindings have a user (`KeyPair::is_valid`). Value actions are gone (the binding target is an action or a parameter through the ParameterStore path).
  - **[C] (Em, 2026-12-21):** the directory is the one reader of `dk_module_actions`: the service's `ActionRegistry` and its module table reader (`tables/module_tables.rs`) go. The service caches `action()` results and the derived `KeyBindings` under `bindings_revision`, which moves when the list, a module's actions or the project change. **[C] (2026-12-26):** the revision is checked at the service's tick only, never in the key walker (reading it again reads settings through project-service code). A key between a change and the next tick is matched against the old table; nothing wrong can fire, as the tick reads the list before it runs the queued calls, drops a call for another load of the file and `fire` ignores a gone target.
  - Clash rule: the first owner in load order wins, as today. The service stores no callbacks: the owner context for callbacks moves into the core's `fire`, which runs `on` or `off` through `call_module` in task context only.
  - `bindings` and `action` copy out and never hand out a pointer into a module; `fire` on a target that is gone returns E_NOT_FOUND and does nothing.
  - A binding has no scope: the scope is on the action (part D).
- Verbs of the service: `list`, `capture_next()` and `cancel_capture()`, the operations of the `Command` part below. `capture_next` reports the chord with its checks (a key the device lacks, a stock combination, a clash), so the page can confirm before it writes to the binding list; each operation is safe to repeat and a refusal leaves the matcher as it was. A rebind that clashes is kept and marked, as a module default is (section 4). Rebind and reset are the list's verbs, not the service's.
- **Capture mode** is a state of the chord matcher (`chords/chord_matcher.rs`): while it is on, the next completed chord (hold and press, or a single key) is reported to the page and not fired, and the keys are swallowed. NO cancels. It is needed because the service is the first key subscriber and sees keys before any page (section 8.5); a page cannot capture a key the service has already matched.
- **Leftovers go:** `BindingLayers::module_default` and `DefaultKeys` (kept from the `[[shortcut]]` era, with their tests in `services/shortcuts/tests/key_bindings.rs`), and the `[[shortcut]]` text of section 3, which was replaced in 8.8 and has no user.
- **The mutation path.** What exists: the provider contract has the `Query` part, a synchronous request from a resident app in the UI task with `&self` (`runtime/core/abi/src/provider/parts.rs:147`); operation numbers 1 to 0xff are the contract's (`Q_LIST`) and a service owns `Q_OWN` upward. A query cannot change the service. What is new (decided, Em 2026-12-21): a `Command` part beside `Query` (`fn command(&mut self, core, op, req, reply)`, run on the owner), with its entry for a resident app next to `dkrt_service_query` (a `dkrt_service_command` in `runtime/core/abi.toml`, `resident/exports.rs` and `menu_link.rs`). The resident ABI is not the SDK: modules get no new import. Capture is its operation from `Q_OWN`.

**b.2 The binding list and the settings interface (system package).** Built in this milestone, with the directory, by the shortcuts manager as their first user (extensible architecture 4.4 and Phase 6 step 3), not in the extensible-architecture phases. The list holds the module defaults and the user's changes, resolves the layers (project, all projects, module default), saves through `Settings` with the scope named on every write, keeps entries of missing modules and owns `rebind` and `reset`; the design, the saved form and the room are 4.4 and not repeated here. It treats a key as a kind and a few bytes. The old b.2, an overlay change that let a service's settings join the project, is removed: `Settings` (4.9, PR 2d, merged before the list) replaces it and fixes the trap that a write through the overlay also updated the card's record, which would have carried one project's rebinds into the others. A module of the list that is not loaded stays dormant; an action that no longer exists is kept and marked missing. Reopening a project changes the list's project layer, so the count moves and the service reads again; this order is a check of the device test.

**b.3 The device page (system package).** `runtime/apps/digikit-menu/src/menu.c` and `menu_link.rs` get the SHORTCUTS page under DIGIKIT, built from the design system's list and focus components (`docs/design/design-system.md` sections 15 and 16). It is the two-level menu of decision 7: modules with their action counts, then one module's actions, one row each, label left and keys right, with the one-character mark (`!`, `*`, `P`, `+`). The mark column is `column_row`'s `dk_column_mark_*` and each level has its own focus with one list (PR B, built): the page model holds the two dkcontrols `Focus`, as the MODULES browser holds its one, and draws its own one-line rows (`dk_focus_list_draw` is the browser list with the tall block, and the C list API gives no window top). The bottom line shows the capture prompt only. YES starts a capture for the focused row and records the chord; NO cancels; FUNC + NO resets the row to its default. The confirm offers "this project" or "all projects" (the scope of the write).

- It depends on the design system's `dk_focus` C glue (lane `dk-focus-glue`) and on its PR B for `column_row` marks and the list component: the focus order and the one rule for which key goes where are not rewritten here. Tests are host-first: key-script stories over a fake data source.
- Stock marks: a small per-device table, generated from `devices/*-keys.toml` (`StockKeys`, `packages/patchkit-contract/src/stock_keys.rs:80`, the one reader) into the system package at build. One source, generated; the page never reads a keys file at run time. The page asks the service for the list and marks a row from the table.
- The page reads the list through `dkrt_service_query`, captures through the new command entry, and rebinds and resets through the binding list. It holds no binding state: it shows the reply and re-reads after each change.

**Owners of milestone b.**

| Owner | Verbs |
| --- | --- |
| Binding list (system package, 4.4) | `bindings_of(kind)`, `rebind`, `reset`, `revision` |
| `Settings` (system package, 4.9) | `get`, `get_from`, `put`, `remove`, each with a scope |
| `Shortcuts` (the service) | `list`, `capture_next`, `cancel_capture` |
| Directory (core, 4.4) | `bindings_revision`, `bindings`, `action`, `fire` |
| `KeyBindings` (derived, in the service) | `refresh(revision)`, `lookup` |
| `ChordMatcher` | `capture`, `release_capture` (a mode of the matcher; the one place that sees keys first) |
| `ShortcutsPage` (system package) | `open`, `key`, `draw` |

**Tests by level.**

- Unit, over fakes (a fake `Settings`, a fake `CoreApi` that serves bindings, actions and a revision): the list's layer order, `rebind` and its repeat, `reset`, a missing module or action kept, a full pool named; in the service, the revision moves and `KeyBindings` is read again so a rebind takes effect after the next tick, a hold-0 row is inactive, a clash goes to the first owner in load order, `fire` on a gone target returns E_NOT_FOUND and is ignored, capture reports the next chord with its checks and does not fire it, and NO cancels.
- Integration, one per real seam: the assembly test that loads the service with a module and drives `Q_LIST` and the commands through the resident link; the project test that a stored change follows the project and a device-scope change follows the card (one project, then another).
- Device, one test per device (primary DT2 and DN2): rebind an action, the new keys fire it and the old keys do not; reset restores the default; reopen the project and the override is still applied. The Syntakt hardware check joins the one session at the end of the milestone (memory: Syntakt check at the end).

### 9.3 Milestone b: dependencies, size, risks

- Part D (page scopes, and the `set_chords` seam) is merged first; `Q_LIST` carries its scope, and the `dk_module_bindings` rename lands after it.
- PR 2d, the `Settings` interface, is merged before the binding list (extensible architecture, Phase 2).
- `dk-focus-glue` merged for the page.
- Size: about 3 days of agent time [estimate]: binding list, directory and rename 1 day, service 1 day, page and tests 1 day. PR 2d is counted in the extensible-architecture work.
- Risk: the room for saved bindings and the pool limit are 4.4 ("Room"); the device record is 8 KiB (section 5). The list is a shared interface (`CoreApi` and the binding count), so the other sessions are told before it is built.

### 9.4 Milestone c: the workbench panel

**[C] (Em, 2026-12-27):** the workbench page is the page of `digikit/shortcut-manager` and it changes keys ([9.8](#98-the-workbench-page-of-the-shortcut-manager-em-2026-12-27)). That replaces "read-only first" below, c.2 (the module's queries, not a session command) and c.4 (a module page, not a dock panel). c.1, c.3 and the planner warnings before an install stay open.

Read-only first (Em, 2026-12-21). Two sources, one list; the link reads defaults and user changes through the same binding list.

**c.1 Packed data (patchkit-wasm).** `packages/patchkit-wasm/src/wasm.rs` gets an export for a packed `.dkm` or `.dks`: the actions, the default bindings, the scope and the stock clashes. It calls the code that exists: `ModuleShortcuts::extract` (`packages/patchkit-module/src/module_shortcuts.rs:60`), `BindingKeys::of_file` (`packages/patchkit-module/src/key_binding_stock.rs:34`) and `StockKeys`. No new reader of the format. The result is JSON, as `workbench_files` is.

**c.2 Live data (dk-session).** A dk-session query of the service's list, and of the binding list's layers, over the existing SysEx link. None exists today (no `Q_LIST` or service query in `packages/dk-session/src` or `packages/workbench-core/src`); what is new: a command in the session protocol that forwards a provider query by service id and operation to `dkrt_service_query` in the UI task, a typed `listShortcuts()` in `packages/dk-session`, and the decode of the reply (the `Action` message of 8.17, the one place protobuf is used for the link). Read-only: no command operation is forwarded and no rebind.

**c.3 The merge (workbench-core).** A new owner `ShortcutsView` in `packages/workbench-core/src/modules/` merges the packed data of the selected modules (what would be installed) with the live list (what the card holds), by module id and action hash. Verbs: `fromPacked(files)`, `fromLive(list)`, `merged()`, `warnings()`. It marks a clash between two modules' defaults, a stock combination, and a live override that differs from the default. It has no I/O: the host and the session are passed in.

**c.4 The panel and the planner (apps/desktop).** The dock panel (`apps/desktop/ui/src/layout/dock-layout.ts`, `DockPane.tsx`, `SidePanels.tsx`) lists modules and their actions with the marks of the device page. The Transfer page and the planner (`apps/desktop/ui/src/session/plan.ts`) show a warning before install for a clash or a stock combination, from `ShortcutsView.warnings()`. The desktop app builds the view in its app object and takes the session and wasm as arguments (no module-level state).

**Owners of milestone c.**

| Owner | Verbs |
| --- | --- |
| `patchkit-wasm` export | `module_shortcuts(file)` |
| `dk-session` | `listShortcuts()` |
| `ShortcutsView` (workbench-core) | `fromPacked`, `fromLive`, `merged`, `warnings` |
| Dock panel and planner (apps/desktop) | `render`, `plan` |

**Tests by level.** Unit: `ShortcutsView` merge and warnings over fixture lists; the wasm export on the fixture module `shortcut-demo` (a unit test over a packed file, no firmware). Integration: the session query against the built service in the assembly (one). Device: one test per primary device that the live list equals the card's after a rebind from the device page.

**Size:** about 1 to 1.5 days of agent time. **Dependency:** milestone b merged (the live list needs the new `Q_LIST` body); c.1, c.3 and the planner warnings need only part D, so they can start earlier.

### 9.5 Open items

- **Decided (Em, 2026-12-21):** the command entry (9.2, b.1): a `Command` part beside `Query` and a resident `dkrt_service_command`; a query never changes a service. It is a shared interface: the other sessions are told before it is built.
- **Decided (Em, 2026-12-21):** a rebind may take a stock combination, `global` included, after a confirm on the device that names what the combination does on stock. **[O]** The confirm dialog's text and layout.
- Settled 2026-12-21 (see above, b.1): the binding list's interface to `CoreApi` and the key code bytes.
- **[O]** Export of overrides from the workbench: the format is the `Action` and `Binding` messages of 8.17; when it is built is open.
- **[O]** The Syntakt row of `ui_scope_info` (8.6a) decides whether view scopes show on that device.

### 9.6 Saving the user's changes (approved 2026-12-24)

Where this differs from 9.2 and from extensible architecture 4.4 before 2026-12-24, this text holds.

- **Owner.** `UserBindings`. Its only state is a counter; what the user changed is in the settings.
- **Saved form.** One setting per module, `~b/<module id>`: a version byte, then entries, each with a length byte (11 bytes an entry, at most 177 in a module). A target may have several entries.
- **Layers** merge per action: the user's keys win over a module's defaults. A reset goes back to the module's keys: it drops the entry of the scope that decides, and writes a "default" entry only in a project over an entry of every project.
- **Entries of actions the loaded module no longer has** are kept, and one gives way (logged, `BINDINGS_FORGOTTEN`) when a new entry has no room. So a module's value fills only with 16 entries of actions it has.
- **Scope.** The page asks each time: EVERY PROJECT (the first choice) or THIS PROJECT. THIS PROJECT needs a project save to last.
- **Every project.** The device value is written first: it is the write that can fail, for room or on the card, and then nothing has changed. Then the project's entry is dropped, which is a remove or a shorter value in the loaded project's memory and needs no room; nothing is ever written back. Should the drop fail all the same, the page says `SAVED, NOT IN THIS PROJECT`: every project has the new keys and this one keeps its own. (Writing the project first would have to be undone when the card refuses, and the undo grows the project again.)
- **Room in the table.** A change is judged by the table it would give, whatever the action had before: refused (`SHORTCUTS FULL`) when another binding would lose its place or the new keys would get none.
- **Keys that are none** (2026-12-27). One rule says which numbers are a binding's keys (`dkrt_sdk::binding_keys`): the packer and the loader judge `dk_module_bindings` by it (the loader's refusal is reason 15), and a change and a saved entry need a hold key besides. A change with other numbers is refused (`DK_E_CONTRACT`); a saved entry with them is no choice, so the action reads as without it and a new choice replaces it.
- **Unknown version.** The bytes are kept and changes are refused.
- **Damaged value.** It reads as unchanged, it is logged, and it may be overwritten.
- **Room.** The list has no pool of its own (a change to 4.4). It shares the 8 KiB device record.
- **Refusal text:** `NOT SAVED: <reason>`.
- **Save the project** (2026-12-26). A rebind and a reset report which stores they wrote (`WrittenStores`). When the project's is one of them the bottom line reads `SAVE THE PROJECT TO KEEP IT` until the next key: after THIS PROJECT, after EVERY PROJECT when it dropped or changed the project's entry, and after a reset that wrote the project. A change on the device alone says nothing, and a half made save says `SAVED, NOT IN THIS PROJECT` instead. The rule is the page's (`Mode::after`).
- **Texts** (approved 2026-12-26): `UPDATE DIGIKIT`, `TRY AGAIN`, `SAVED, NOT IN THIS PROJECT`, `USED BY OTHER KEYS` and `SAVE THE PROJECT TO KEEP IT`.

**Three PRs:** the service move; the stock lookup and confirm; saving (needs PR 2b-2, which is built).

**The stock lookup and confirm (built 2026-12-25).** `patchkit gen` writes `dkrt_abi::stock_tables` from the keys files (`StockKeys::global_chords`): the combinations of context `global` that take one press and name logical keys on both sides, each with the `name` the page shows. A binding takes one when its hold key is a hold key of the combination and its press keys share one with it (`stock_combo::stock_action`). Not in the table: double presses (their keys are those of the single press), encoder turns and pushes, and keys the SDK does not name (PLUS, MINUS, ARP, VOICE on the Digitone II; BANK, SYN, LFO, SOUND on the Syntakt); two Digitone II menu scrolls are `page:MENU`. No two rows share keys (the generator refuses them): a combination of several held keys names a pair only where no combination of one held key does, so the Digitone II's FUNC + TRIG is `MUTE TRACKS` (its `CHOOSE BANK` needs PTN held too) and PTN + TRIG is `PICK PATTERN`. A device with no table takes no key for free (`USED BY OTHER KEYS`), and the generator refuses a device file with no combination. The confirm reads `USED BY <name>` / `USE ANYWAY?`. The view opens it with `dk_ui_confirm` on its tick (not from its draw), and `PageSlot` drops an answer for a page that is gone.

**The service move (built 2026-12-25).** `CoreApi::actions(from, out)` lists the actions of the loaded modules, the ones with no binding too; with it the service reads only through `CoreApi` and keeps the one derived table `KeyBindings`. Its module table reader, `ActionRegistry` and `BindingLayers` are gone, and the lines of 9.2 b.1 that name `tables/` or `action()` results cached by the service are history. All loaded modules together declare at most `[limits.max] shortcut_bindings` (16) default key bindings and `shortcut_actions` (32) actions: the core's `Directory` refuses a module past either at its load (`BINDINGS_REFUSED`, `E_TABLE_FULL`), and a reload's check reads the new file's tables before the old module is taken down (`bindings::would_admit`: the same parse, over the unplaced image, and the same rule, `Directory::admits`, without what that module holds now) and refuses damaged tables or a file past either, so the service's table, `Q_LIST` and the page hold everything. The `Directory` also owns the load order: clashing keys stay with the module published first, and a module loaded anew is the newest.

**Saving (built 2026-12-26).**

- `UserBindings` (`runtime/core/src/rs/src/package/bindings/`) has the verbs `rebind`, `reset`, `of_module` and `project_changed`; its only state is a counter. `saved_bindings` is the saved form: entries of 11 bytes (the length byte 10, the action hash, the source kind, the state and the source), at most 177 bytes a module.
- `BindingList` gives the user's bindings of all modules first and then the defaults that no choice replaces, both in load order, so the user's keys win a clash and two of the user's clash as two defaults do. `bindings_revision` is the sum of the directory's and the user's counters; the project's install of `~b` values and the project layer coming or going move the second.
- **Room in the shortcuts.** A change is judged by the list it would give (`BindingList::each` with the change pending) and refused when it would cost another binding its place in the table or the new keys would have none. A module loaded later is admitted by its defaults alone, as before; when the total then passes 16, the user's bindings keep their places and the last defaults fall past the service's table. The user's bindings alone can pass 16 too, as a save is judged by the table of the moment (the saved values of a module that comes back, or a project's beside every project's): the last in load order then fall past it. Such an action is listed with its keys and `!` (`FLAG_NO_ROOM`), does not fire, and is logged (`SHORTCUT_NO_ROOM`).
- **The page** asks `SAVE <keys> FOR` with `EVERY PROJECT` and `THIS PROJECT`; without a project service it saves for every project. The reasons after `NOT SAVED: ` are `NO PROJECT`, `NO ROOM`, `MODULE GONE`, `UPDATE DIGIKIT` (the saved value is of a newer version), `SHORTCUTS FULL`, `CARD ERROR` (the settings store did not take it) and `TRY AGAIN` (the stock confirm could not open, so the captured keys are dropped). The half made save says `SAVED, NOT IN THIS PROJECT`. A damaged value is logged (`BINDINGS_DAMAGED`).
- The change itself does not go through the service: the page calls the runtime with the module's and action's hashes and the source that the capture report carries. The service reads it at its next tick and the page's list follows. Service `core/services/shortcuts` 0.13.1.

### 9.7 The shortcut manager is a module (Em, 2026-12-26)

**[C]** The SHORTCUTS page leaves the system package. It becomes the module `digikit/shortcut-manager`, like `digikit/project-manager` and `digikit/track-manager`. This replaces decision 7 of 9.1 and b.3 where they place the page in the package.

**One place for the menu rows of all modules:** the DIGIKIT menu. First ABOUT, HEALTH, MEMORY and MODULES, then one row for each loaded module that has a page, by name. A dotted line in the row gap separates the fixed rows from the rows of the modules. It shows only when there is a row of a module. A name of 19 capitals fits beside the logo on dt2, dn2 and st (stories in lane digikit-root-rows). The stock SETTINGS list keeps only the DIGIKIT row. The settings of a module (`dk_module_def.menu`) stay under MODULES.

- A module declares its row as an exported constant, `dk_module_menu_row` (`size`, `open`, `arg`), in the way of `dk_module_actions`. It names no place. The text is `[module] name`. A service file may give its own text (FX ROUTING).
- The package holds the rows of the loaded modules with a revision. The loader publishes and withdraws a row with its module. The DIGIKIT root reads the rows again when the revision moved.
- The registry of the rows is in the package, in load order, bounded by the module records. For each row it gives the text and a key (the path hash with a serial that is new for each publish). It opens a row by its key, in the UI task and as the owner, and refuses a key that no longer matches. The root holds no function pointer and no copy of the texts, sorts by name as MODULES does, and keeps its cursor by the key.
- PROJECT, TRACK MANAGER and FX ROUTING move there. `dk_ui_settings_row` then has no user and goes at the next MINOR with a flash.
- **[C]** An unload closes the open page of the module (core/ui does it, as today). Only the settings page of the module under MODULES refuses the unload (`E_RELOAD_MENUS`).

**The module:** written in C like the other managers, with the screens and texts of 9.6. It needs the shortcuts service, because it calls the service's imports: the list with keys and marks, its revision, capture with its result and the stock name. The changes are imports of the core: rebind, reset, and which stores can take a change. No rule or state of the bindings is in the module: `UserBindings`, `Directory` and `BindingList` stay in the package, so saved keys work when the module is not loaded. The module is not loaded by default.

**Built** (lane save-shortcuts, service 0.13.2, runtime 0.21.5; its device test passes on the emulator for dt2, dn2 and st). `modules/tool/digikit/shortcut-manager` draws the screens of 9.6 pixel for pixel, with its own row Shortcut Manager in DIGIKIT.

- The calls: `dk_shortcuts_*` (<dk/platform/shortcuts.h>) over the service's list and capture, and `dk_bindings_rebind`, `dk_bindings_reset` and `dk_bindings_stores` (<dk/platform/bindings.h>), served by the package. Only the module whose page is on top starts a capture, and only that module reads or ends it (another gets `DK_E_CONTEXT`; a cancel does nothing). A capture ends at the next UI pass after its page is gone.
- The lists are `dk_focus` lists, whose rows the module draws itself as column rows: `dk_focus_list_shown` and `dk_focus_list_top` (runtime 0.21.5) are the window.
- **[C]** Gone: the page of the system package (`menu-list/src/shortcuts*`, `shortcuts_link`, `shortcuts_view`, `shortcuts_draw`, `RootAction::Shortcuts`), its stories, and the service's `Query` and `Command` parts with `shortcuts_wire`. Where 9.6 says "the page", it is the module's now (`shortcut_page.c`).
- **Left for the next resident major** (flashed): the entries `service_query` and `service_command` of the resident table, which have no user.

**Order:** 0.21.0 (#1535, with the built-in page); module names; PR 2b-2 (lane settings-services); the menu rows; the module with saving (from lane save-shortcuts), which deletes the built-in page, its resident link and the page's service operations. Nothing after 0.21.0 needs a flash.

**Owners:** the design-system session builds the DIGIKIT root; the shortcuts session builds the declaration, the packer, the registry, the move of the three users and the module.

### 9.8 The workbench page of the shortcut manager (Em, 2026-12-27)

```
 SHORTCUTS                                      Digitone II
 MANTRA
   Mantra page        FUNC + PLAY   changed    [Edit] [Reset]
                      also used by: CLEAR PATTERN
 TRACK MANAGER
   Track name hint    TRK + YES                [Edit]

 Edit "Mantra page"
   Hold [FUNC v]   Press [PLAY v]
   ! The instrument uses these keys: CLEAR PATTERN
   Save for  (o) every project   ( ) this project
                               [Cancel] [Use anyway]
```

- The page has no rule of its own. The list, the key names, the clashes, what the instrument uses, saving and refusals come from the device through the module's queries (`workbench/shortcuts.proto`): `List`, `Keys`, `Check`, `Save`, `Reset`. `Save` and `Reset` are idempotent writes. The page follows the device by `useQuery`; it has no timer and no "changed" message.
- It shows the actions of the loaded modules, by module. Keys are chosen from two lists (hold, press). A drawing of the instrument to click on is a later step.
- The project choice shows only when the device says that a project can take the change. After a save that changed the project: "Save the project to keep it." Refusals have the words of the device page (9.6), in normal case. A short note that is one phrase has no full stop. "Keys already mapped to another action" shows on the action that does not get the keys; "Keys already mapped to <module>" shows in the edit form (Em, 2026-12-27).
- **Built:** the page, on the sample data of `workbench/preview.ts`.

**The device part (built).**

- The five handlers are in C (`shortcut_queries.c`), registered in `init`. They hold no state; a recording is left as it is.
- `dk_shortcuts_check` (service 0.13.3) gives what recording finds out about keys, by the same rule as a capture result. A module and action of 0 ask about the keys alone: `Keys` finds with it which keys and groups the device has, and `stock_name` of a listed action comes from it, so no struct changed.
- A single key can be held or pressed (recording takes any key); a group can only be pressed. The hold key as a press key is `Hold and press must be different keys` (`Check` answers it).
- One shape rule with one owner, the module's declaration: an action takes a key group or one key, as its default keys do (`ModuleBindings::declared`). Recording and `Check` read it from the action list (`ActionRow::group`), `dk_bindings_rebind` refuses the other shape, and the list says it to a page (`DK_SHORTCUT_GROUP`). A module update can change the shape: a saved entry of the other shape is then no choice of the user's, so the action reads as its default, the other entries stay, and a new save replaces it.
- A group action on a device without its group (`DK_SHORTCUT_NO_GROUP`) cannot be changed: the Workbench page has no Edit for it and says why, and the device page records nothing.
- Keys that do not fit the action (a group for one key, one key for a group, no key) are the refusal `WRONG KEYS`. `TRY AGAIN` is only for what can pass on a retry.
- The list gives a module by its name (the `NAME` entry, as MODULES and the DIGIKIT rows do; `CoreApi::module_title`), and by its id for a file without one. The device page draws it in capitals.
- Key names are those of the device page (`key_text.c`), as the panel labels the keys: `TRIG 9`, `TRIG 1-16`, `TRIG` for the trig page key.
- A device test is not needed: recording, saving and the restart are proven on the device.
- The handlers run on the host over the fake service; `dk_shortcuts_check` over the real service and binding list is the assembly case with the fixture `test/shortcut-calls`. **[O]** No test runs the handlers themselves against the real service: the runtime may not name the module.
