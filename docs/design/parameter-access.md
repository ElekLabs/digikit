# Find, read and set any parameter (plan step 3e)

Status: agreed with Em 2026-12-26. Built: the crate, the package calls and their firmware functions, and the stores of `machines` and `fx`. Not moved: SHOT and the click calls (see "What the probe showed"). The model is agreed (plan 4.4, 2026-12-21). This says how it is built. After the [parameter table](parameter-table.md), whose ids it uses.

## Today

- A module can read and set only its own knobs, only right after a click on its page (`dk_machine_param_get`, `_set`). A knob is named by its position, so a reorder means another knob.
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

1. It writes the base value, never a step lock, also while a step key is held.
2. It goes through the firmware's own setter, which limits the value and marks the kit as changed, so saving works as for a turn.
3. While TRK, FUNC or PAGE is held it answers "held". A caller such as MIDI keeps its last value and sends it when the key is up.
4. It runs in the UI task only. Another caller is refused, not queued in secret.
5. If the page on screen shows the knob, it is drawn again, once per pass however many values changed.
6. A module that is not loaded, or a track with another machine: refused, nothing written.
7. **Syntakt: tracks 9 to 12 and the FX track are refused.** Allowing stock parameters there through the firmware's setter is a later step with its own proof and Em's OK.

## Who does what

```text
module, MIDI, snapshot -> dk_param_* -> Parameters -> WriteGate: may this be written now?
                                                  -> Stores: which service owns it?
                                                       machines, fx: its number in the firmware
                                                  -> StoredValue: the firmware's getter and setter
                                                  -> PageRefresh: draw the open page again
```

| Owner | One job | Verbs |
| --- | --- | --- |
| `Parameters` | carries out one request, start to end | `find`, `next`, `info`, `get`, `set` |
| `Stores` | the running services that own values | `owner_of`, `each` |
| `WriteGate` | the rules of `set`: task, held key, barred track. A pure decision | `judge` |
| `PageRefresh` | one redraw per pass, only for the page on screen | `ask`, `flush` |
| `StoredValue` | one value in the firmware: the only code that calls its getter and setter | `read`, `write` |
| `ParameterStore` | what a service with parameters must answer (trait) | `find`, `info`, `row_code` |

`Parameters` knows no service by name. A service knows neither the gate nor the page. `WriteGate` gets facts and gives an answer, so its tests need no fake.

```rust
/// What a service that owns parameters offers. An optional part, like `DspPart`.
pub trait ParameterStore<C: CoreApi> {
    fn find(&self, id: TargetId) -> Option<Row>;
    fn id_at(&self, index: u32) -> Option<TargetId>;
    fn info(&self, row: Row) -> ParameterInfo;
    /// The firmware's number of the parameter on `track`, or why it has none there.
    fn row_code(&self, core: &C, row: Row, track: Track) -> Result<RowCode, Status>;
}

impl Parameters {
    /// The one way to a value, for a read and for a write.
    fn place(.., id: TargetId, track: Track, write: bool) -> Result<StoredValue, Status> {
        WriteGate::caller(moment)?;
        let (store, row) = Self::owned(stores, id, &mut info)?;
        let admitted = WriteGate::judge(moment, &info, track, write)?;
        StoredValue::at(firmware, store.row_code(row, admitted.track())?, admitted)  // the owner is free again
    }
}
```

## Firmware functions

The system package links only through the resident table, so the firmware's functions of a call are its last group, `ParameterFns` (table 5.13): `cf.project.fn.singleton`, `cf.param.fn.object_of`, `cf.param.fn.set_value`, `cf.input.fn.key_down` and `cf.view.fn.invalidate`. Each entry is the plain firmware function; the resident core holds no logic for them. The view on top comes from the row `dk_debug_top_view`, which was there.

- An image with an older table refuses the package by name (`Reason::Minor`) and runs the core alone. The package calls nothing there.
- A function that a device does not have is `None`. Without the project, the object function, the setter or the key state, `get` and `set` answer `DK_E_MISSING`. Without `invalidate`, a value is set and the page is drawn at its next redraw.
- Before the firmware has made the project, `get` and `set` answer `DK_E_SET_NO_PROJECT` and call nothing further.

Only `StoredValue` calls the object function and the setter (ast-grep rule `parameter-firmware-owner`). The click path of `machines` (`dk_machine_param_set`) still calls the setter until it goes (step 1).

## Files

```text
runtime/core/abi/src/
  parameter.rs                  ParameterInfo, Track; the id is TargetId of binding.rs
  provider/parameter_store.rs   the trait ParameterStore

runtime/core/parameters/src/    crate dkrt-parameters: no firmware, no state but the pending redraw
  parameters.rs                 Parameters;   parameters/tests.rs
  stores.rs                     Stores;       stores/tests.rs
  write_gate.rs                 WriteGate;    write_gate/tests.rs
  stored_value.rs               StoredValue;  stored_value/tests.rs
  page_refresh.rs               PageRefresh;  page_refresh/tests.rs

runtime/core/src/rs/src/package/parameters/
  calls.rs                      the C calls dk_param_*
  firmware.rs                   the firmware over the resident table

services/machines/src/
  parameter_store.rs            impl ParameterStore for Machines
  controls/parameter_access.rs  goes, with the click-only calls

services/fx/src/
  parameter_store.rs            impl ParameterStore for Fx

sdk/decl/imports/parameters.toml              the calls, from which the headers are generated
sdk/include/dk/platform/parameters.h          for module authors
```

Shared, not copied: the id comes from the bindings, the declared range from the [parameter table](parameter-table.md) reader (`packages/module-tables`), the check of the mode keys from `Fw::mode_key_held`, which `machines` uses for turns today.

A new kind of owner, for example filters, adds one `parameter_store.rs` in its service. Nothing in `dkrt-parameters` or `package/parameters/` changes.

## What is left out, on purpose

- **`watch`**, a message on each change. The plan names it, but nothing needs it yet. The first user brings it.
- **Routes.** Changing a route reloads the effect, so it is not a value. `set_route` stays its own verb.
- **Offsets** for modulation: Phase 4.
- **The store for parameters without a knob** (over `Settings`), such as Mantra's: when the first module moves.

## Steps

1. **Module knobs.** The part, the calls, `machines` and `fx` as stores. SHOT's sample picker and the test module move to the calls; `dk_machine_param_get` and `_set` go in the same SDK break as the builder calls.
2. **Stock knobs** on digital tracks, named by machine and label, so that MIDI and snapshots reach a stock filter.
3. **The workbench** lists parameters from the module files and reads and sets them over the same calls. Value actions go.

Apart from these: callbacks the firmware makes without an object get the owner from the runtime (plan 3e, point 6). A change of every service, in a PR of its own.

## Tests

Most at the bottom, chosen by convention, no list to keep.

| Level | What | How it is found |
| --- | --- | --- |
| Unit | `WriteGate`: every rule as a table of facts and answers. `Stores`, `Parameters`, `PageRefresh` over a made-up store. `StoredValue` over a fake firmware | `<file>/tests.rs` beside the code |
| Contract, services | one suite for every service that offers a `ParameterStore`: what is set is read back; the range limits; a refused set writes nothing; after unload the parameter is gone; after a reload the same id works; a barred track is refused | by itself: the service suite sees the part in the `service!` call, as for `DspPart` today. It lives in `runtime/core/service-suite/src/service_cases/parameters.rs` |
| Contract, modules | every parameter a module declares can be found by name, has its declared range and default, and can be set and read back | by folder: each module with a `dk_module_parameters` table |
| Integration | a real module sets a knob of another one, through built files | `runtime/core` assembly tests |
| Device | only what the firmware shows: a knob set with its page closed is still there after the kit is saved and loaded, and the open page shows a change | one test per device, `services/machines/tests/parameters/set-value.device.test.ts`; one for an effect on DT2 or DN2 |

The device tests run once, before the PR of step 1 merges. Later changes in the gate, the stores or a module need none.

## What the probe showed (finding 238, section 7, 2026-12-26)

- Machine, stock and effect knobs are all written by **one** firmware function, `set_value`, on the object that `cf.param.fn.object_of` gives. So there is one `StoredValue`, not one per service. An effect knob uses track 16.
- DT2, run: a value set with the page closed survives save and load, marks the project as changed, and `fx` passes it on to the DSP. DN2 and Syntakt: read from the image only; the device test of step 1 runs them.
- The call takes three switches: record a step lock while live recording, send MIDI out, tell the page. `set` uses (0, 0, 1), so rule 1 holds during live recording too.
- A sample picked in SHOT while live recording is recorded on the step today, as in the stock sample list. With `dk_param_set` it would change the base value instead. Step 1 keeps what SHOT does today; the picker says so with a flag of its own, or Em decides otherwise.
- **The firmware function checks no track.** Above the last one it takes another. `WriteGate` is therefore the only thing between a caller and the Syntakt's analog tracks: it refuses them before `object_of` is called, and that case is tested first.

Size: **limit 4 KB in all per device** (Em, 2026-12-26), of it at most 2.5 KB for the system package and the rest for the stores. Measured on DT2 (2026-12-26): 2,364 bytes of the package's parameter functions; the import rows are on top. No value is copied, so the size does not grow with the number of parameters.

The stores (2026-12-28) add 5.0 KB resident on DT2 and DN2 (`machines.dks` 2,684, `fx.dks` 2,352, the package 56 bytes) and 2.7 KB on the Syntakt, on top of the package's part. That is over the limit; Em decides.

`machines` keeps one thing the rows do not say: the place, in its module's machine table, of the machine that holds each run-time type. `row_code` reads the track's type with `CoreApi::track_type` and refuses a track without that machine.

SHOT stays on `dk_machine_param_get` and `_set`. The click path differs from the new calls in three ways: in live recording the set records a step lock and it sends MIDI out (`set_value` switches 1, 1, 1 against 0, 0, 1), and the get reads the page's value, not the stored base value. The smallest way to say "as a turn would" is a second write call, `dk_param_turn`, that passes the switches 1, 1, 1.
