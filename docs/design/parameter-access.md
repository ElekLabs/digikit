# Find, read and set any parameter (plan step 3e)

Status: agreed with Em 2026-12-26. Built: the crate, the package calls and their firmware functions, the stores of `machines` and `fx`, and SHOT's sample picker over them; the click calls are gone (see "SHOT and the click"). The model is agreed (plan 4.4, 2026-12-21). This says how it is built. After the [parameter table](parameter-table.md), whose ids it uses.

## Today

- Before this work a module could read and set only its own knobs, only right after a click on its page (`dk_machine_param_get`, `_set`, gone in machines 0.15.0). A knob was named by its position, so a reorder meant another knob.
- An effect's knobs cannot be set from outside at all.
- MIDI, snapshots, bindings and the workbench would each need a way of their own.

## After

```c
dk_param_id decay;
if (dk_param_find("digikit/pluck", "decay", &decay) == DK_OK) {
    int32_t now;
    dk_param_get(decay, track, &now);
    dk_param_set(decay, track, 64 << 8);    /* knob steps, limited to the knob's range */
}
```

`dk_param_id` is the module's id and the parameter's id as two numbers. It holds no address, so it stays right when a module is reloaded, and it can be saved.

| Call | Answer |
| --- | --- |
| `dk_param_find(module, id, &p)` | the parameter, or "not found" |
| `dk_param_info(p, &info)` | labels, range, default, per track or per kit, may an LFO move it |
| `dk_param_next(&p)` | the next one, to list all |
| `dk_param_get(p, track, &value)` | the stored value, not what an LFO makes of it |
| `dk_param_set(p, track, value)` | done, or the reason why not |
| `dk_param_turn(p, track, value)` | as `set`, but as a turn of the knob: in live recording it locks the step and also changes the track's value, and it is sent over MIDI |
| `dk_param_receive(p, track, value)` | for a value from outside, with the result of a stock CC: in live recording it locks the step, and nothing is sent back (setter switches 1, 0, 1; [the MIDI seam](midi-seam.md)) |

## How it fits with `Settings`

There are two interfaces, because the values live in two places:

| | `Settings` (built, #1471) | `dk_param_*` (this design) |
| --- | --- | --- |
| What | anything a module wants to remember | a knob's value |
| Named by | the module's own key | module id and parameter id |
| Who keeps it | digikit: the project's `.dkp`, or the card | the firmware: machine knobs in the sound; `fx`: effect knobs in the kit's values |
| Scope | the caller names it: `Project` or `Device` | follows from the parameter: per track or per kit |
| When it changes | saved | the sound changes at once, and it is saved with the sound or kit |

A knob does not go through `Settings`: the firmware already stores it with the sound, and a second copy could disagree with it. A parameter that has no knob (a module setting declared in the table) is the one place where they meet: its store uses `Settings` with the scope that the table gives. So a caller always uses `dk_param_*` for a parameter and never needs to know where its value is kept.

## Rules of `set`

1. `set` writes the base value, never a step lock, also while a step key is held. `turn` is for a value the user chose: in live recording it is recorded as a step lock and it changes the track's value too, as the firmware's setter always does (finding 238 section 7), and it goes out over MIDI. All other rules hold for both.
2. It goes through the firmware's own setter, which limits the value and marks the kit as changed, so saving works as for a turn.
3. While TRK, FUNC or PAGE is held, `turn` answers "held", as the stock page refuses its own knob then. `set` and a received value land, as the value of a stock CC does, so no caller keeps a value back (agreed 2026-12-29; corrects the earlier rule, which refused every write).
4. It runs in the UI task only. Another caller is refused, not queued in secret.
5. If the page on screen shows the knob, it is drawn again, once per pass however many values changed.
6. A module that is not loaded, or a track with another machine: refused, nothing written.
7. A knob bound to another (`above`, `min_gap`) is held at the bound only by a turn of the knob on the page. Every `dk_param_*` write passes it, as a step lock, an LFO and a stock CC do, and the module then plays nothing.
8. **Syntakt: tracks 9 to 12 and the FX track are refused.** Allowing stock parameters there through the firmware's setter is a later step with its own proof and Em's OK.

## Who does what

```text
module, MIDI, snapshot -> dk_param_* -> Parameters -> Declarations: which parameters are there, what are they called?
                                                   -> WriteGate: may this be written now?
                                                   -> Stores: which running service holds its row?
                                                        machines, fx: the firmware's row of it
                                                   -> StoredValue: the firmware's getter and setter
                                                   -> PageRefresh: draw the open page again
```

| Owner | One job | Verbs |
| --- | --- | --- |
| `Parameters` | carries out one request, start to end | `find`, `next`, `info`, `get`, `set` (the base value, or as a turn) |
| `Declarations` | what the loaded modules declare with tables (trait; the core's own reads are it) | `parameter`, `module`, `locate` |
| `Stores` | the running services that own rows | `row_code` |
| `WriteGate` | the rules of a call: task, barred track, and for a turn a held key. A pure decision | `judge` |
| `PageRefresh` | one redraw per pass, only for the page on screen | `ask`, `flush` |
| `StoredValue` | one value in the firmware: the only code that calls its getter and setter | `read`, `write` |
| `ParameterStore` | what a service with parameters must answer (trait) | `row_code` |

The system already holds every module's declared parameters, so `find`, `next` and the labels come from the declarations, and no service keeps a copy. A setting of a module (no machine or effect) is not listed: nothing stores it yet. A service says only what the firmware knows. `Parameters` knows no service by name; a service knows neither the gate nor the page. `WriteGate` gets facts and gives an answer, so its tests need no fake.

```rust
/// What a service that owns parameters offers. An optional part, like `DspPart`.
pub trait ParameterStore<C: CoreApi> {
    /// The code of the row that holds the declared parameter `at`, or why it has none (on `track`).
    /// `range` comes in as declared and goes out as the row holds it.
    fn row_code(&self, core: &C, at: &ParameterPlace, track: Option<Track>, range: &mut ParameterRange) -> Result<RowCode, Status>;
}
```

`ParameterPlace` is where the parameter stands in its module's tables: the module, machine or effect, the place of that unit, and the parameter's place in the unit and among all of that kind.

## Firmware functions

The system package links only through the resident table, so the firmware's functions of a call are its last group, `ParameterFns` (table 5.13): `cf.project.fn.singleton`, `cf.param.fn.object_of`, `cf.param.fn.set_value`, `cf.input.fn.key_down` and `cf.view.fn.invalidate`. Each entry is the plain firmware function; the resident core holds no logic for them. The view on top comes from the row `dk_debug_top_view`, which was there.

- An image with an older table refuses the package by name (`Reason::Minor`) and runs the core alone. The package calls nothing there.
- A function that a device does not have is `None`. Without the project, the object function, the setter or the key state, `get` and `set` answer `DK_E_MISSING`. Without `invalidate`, a value is set and the page is drawn at its next redraw.
- Before the firmware has made the project, `get` and `set` answer `DK_E_SET_NO_PROJECT` and call nothing further.

Only `StoredValue` calls the object function and the setter (ast-grep rule `parameter-firmware-owner`). The knob turn of a module's row in `machines` still calls the setter (`Fw::store`, on the page's own track, which `RowGate` admits), so the rule excepts that one file.

## SHOT and the click

A list that a click opens needs the value the page shows: with a step key held on a locked step that is the lock's value, and `dk_param_get` answers the track's. So the click callback gets it: `void fn(void *arg, uint32_t track, int32_t value)`, read from the page (view vtable 0x54) at the pass that runs the callback. A module compiled with two arguments is accepted and unharmed: the ColdFire C ABI (cdecl) pushes arguments right to left and the caller removes them, so the old callee finds its two at the same places and never reads the third.

SHOT marks `value` in its sample list and sets the pick with `dk_param_turn`, found by name. Against the removed click calls, from the code (not run on a device):

| Case | Before (click calls) | Now | Same |
| --- | --- | --- | --- |
| plain click: the marked entry | the page's value getter | the same getter, handed to the callback | yes |
| step key held, locked step | the lock's value marked | the same | yes |
| step key held, step without a lock | the track's value | the same | yes |
| the pick: what is written | setter switches (1, 1, 1) on the view's object (vtable 0xc4) | the same switches on `object_of`, the function that slot jumps to | yes **[D]** static |
| live recording; MIDI out | a step lock; sent | the same (`Write::Turn`) | yes |
| TRK, FUNC or PAGE held at the pick | refused, "RELEASE KEY TO SET SMP" | the same | yes |
| tracks of a device | 16 (DT2, DN2), 8 (Syntakt) | the same (`WriteGate`) | yes |
| the track has another machine at the pick (changed while the list was open) | written into that machine's word | refused, "SMP NOT SET" | **no** |
| the page got a key or turn between the click and the pick | refused, "SMP NOT SET" | written | **no**; the list is modal, so no way to get there is known |

## Files

```text
runtime/core/abi/src/
  parameter.rs                  ParameterInfo, Track; the id is TargetId of binding.rs
  provider/parameter_store.rs   the trait ParameterStore

runtime/core/parameters/src/    crate dkrt-parameters: no firmware, no state but the pending redraw
  parameters.rs                 Parameters;   parameters/tests.rs
  declarations.rs               Declarations; declarations/tests.rs
  device.rs                     Device: the declarations, stores and firmware of a request
  stores.rs                     Stores;       stores/tests.rs
  write_gate.rs                 WriteGate;    write_gate/tests.rs
  stored_value.rs               StoredValue;  stored_value/tests.rs
  page_refresh.rs               PageRefresh;  page_refresh/tests.rs

runtime/core/src/rs/src/package/parameters/
  calls.rs                      the C calls dk_param_*
  firmware.rs                   the firmware over the resident table

services/machines/src/
  parameter_store.rs            impl ParameterStore for Machines

services/fx/src/
  parameter_store.rs            impl ParameterStore for Fx

sdk/decl/imports/parameters.toml              the calls, from which the headers are generated
sdk/include/dk/platform/parameters.h          for module authors
```

Shared, not copied: the id comes from the bindings, the labels and the declared range from the [parameter table](parameter-table.md) reader (`packages/module-tables`), the check of the mode keys from `Fw::mode_key_held`, which `machines` uses for turns today.

A new kind of owner, for example filters, declares its parameters and adds one `parameter_store.rs` in its service. Nothing in `dkrt-parameters` or `package/parameters/` changes.

## What is left out, on purpose

- **`watch`**, a message on each change. The plan names it, but nothing needs it yet. The first user brings it.
- **Routes.** Changing a route reloads the effect, so it is not a value. `set_route` stays its own verb.
- **Offsets** for modulation: Phase 4.
- **The store for parameters without a knob** (over `Settings`), such as Mantra's: when the first module moves.

## Steps

1. **Module knobs.** Built: the part, the calls, `machines` and `fx` as stores, SHOT's sample picker and the `native-page` fixture over them; `dk_machine_param_get` and `_set` are gone.
2. **Stock knobs** on digital tracks, named by machine and label, so that MIDI and snapshots reach a stock filter.
3. **The workbench** lists parameters from the module files and reads and sets them over the same calls. Value actions go.

Apart from these: callbacks the firmware makes without an object get the owner from the runtime (plan 3e, point 6). A change of every service, in a PR of its own.

## Tests

Most at the bottom, chosen by convention, no list to keep.

| Level | What | How it is found |
| --- | --- | --- |
| Unit | `WriteGate`: every rule as a table of facts and answers. `Parameters` over fake declarations and a made-up store. `StoredValue` over a fake firmware | `<file>/tests.rs` beside the code |
| Contract, services | one suite for every service that offers a `ParameterStore`: what is set is read back; the range limits; a refused set writes nothing; after unload the service holds no row, and after a load it does again | by itself: the service suite sees the part in the `service!` call, as for `DspPart` today. It lives in `runtime/core/service-suite/src/service_cases/parameters.rs` |
| Contract, modules | every parameter a module declares can be found by name, has its declared range and default, and can be set and read back | by folder: each module with a `dk_module_parameters` table |
| Integration | a knob of each kind of a packed module is found by name, set, read and turned through the real service | the services' packed tests (`tests/packed_*.rs`). Not through the C calls: the assembly tests of `runtime/core` cannot load a machine on the real machines service (their image has no profile words) **[O]**; the C calls have their own tests over real declarations (`parameters/calls/tests.rs`) |
| Device | only what the firmware shows: a set is drawn by the open page, and a turn in live recording writes the step lock and the track's value | `services/machines/tests/parameters/set-value.device.test.ts`; `services/fx/tests/parameters/set-value.device.test.ts` for an effect knob in the kit |

The device tests run once, before the PR of step 1 merges. Later changes in the gate, the stores or a module need none. Save and load by name have no standing test: the value lies in the sound or the kit, which the firmware saves. That was run once on DT2 with the firmware's setter (finding 238 section 7.2) and once on DN2 by name (section 6.1), with the `project` service up in both; one DN2 run without that service gave the value back too (section 6.1). SHOT's pick in live recording is the same call as the turn; its switches are host tests.

## What the probe showed (finding 238, section 7, 2026-12-26)

- Machine, stock and effect knobs are all written by **one** firmware function, `set_value`, on the object that `cf.param.fn.object_of` gives. So there is one `StoredValue`, not one per service. An effect knob uses track 16.
- DT2, run: a value set with the page closed survives save and load, marks the project as changed, and `fx` passes it on to the DSP. DN2 and Syntakt: read from the image. The device tests of step 1 run the set by name on DN2 (and on DT2), not save and load.
- The call takes three switches: record a step lock while live recording, send MIDI out, tell the page. `set` uses (0, 0, 1), so rule 1 holds during live recording too.
- A sample picked in SHOT while live recording is recorded on the step today, as in the stock sample list. `dk_param_set` would change the base value only; `dk_param_turn` records it too.
- **The firmware function checks no track.** Above the last one it takes another. `WriteGate` is therefore the only thing between a caller and the Syntakt's analog tracks: it refuses them before `object_of` is called, and that case is tested first.

Size: **limit 4 KB in all per device** (Em, 2026-12-26), of it at most 2.5 KB for the system package and the rest for the stores. Measured on DT2 (2026-12-26): 2,364 bytes of the package's parameter functions; the import rows are on top. No value is copied, so the size does not grow with the number of parameters.

Where it stands (2026-12-28), against `main` with the declaration tables (#1577), in bytes of image and bss. It covers the parameter stores, the removed click calls and the shortcuts suite.

| | DT2 | DN2 | Syntakt |
| --- | --- | --- | --- |
| system package | +700 | +700 | +700 |
| `machines.dks` | -1,508 | -1,508 | -1,504 |
| `fx.dks` | +548 | +548 | none |
| `shortcuts.dks` | 0 | 0 | 0 |
| SHOT | +48 | +48 | +48 |
| all | -212 | -212 | -756 |

The limit holds. `dk_param_next` and `dk_param_info`, which nothing calls yet, are about 460 B and their import rows.
