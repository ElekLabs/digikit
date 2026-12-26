# Find, read and set any parameter (plan step 3e)

Status: agreed with Em 2026-12-26, not built. The model is agreed (plan 4.4, 2026-12-21). This says how it is built. After the [parameter table](parameter-table.md), whose ids it uses.

## Today

- A module can read and set only its own knobs, only right after a click on its page (`dk_machine_param_get`, `_set`). A knob is named by its position, so a reorder means another knob.
- An effect's knobs cannot be set from outside at all.
- MIDI, snapshots, bindings and the workbench would each need a way of their own.

## After

```c
dk_param decay;
if (dk_param_find("digikit/pluck", "decay", &decay) == DK_OK) {
    int32_t now;
    dk_param_get(decay, track, &now);
    dk_param_set(decay, track, 64 << 8);    /* knob steps, limited to the knob's range */
}
```

`dk_param` is the module's id and the parameter's id as two numbers. It holds no address, so it stays right when a module is reloaded, and it can be saved.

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
                                                       machines: SoundValue, firmware setter
                                                       fx:       KitValue
                                                  -> PageRefresh: draw the open page again
```

| Owner | One job | Verbs |
| --- | --- | --- |
| `Parameters` | carries out one request, start to end | `find`, `next`, `info`, `get`, `set` |
| `Stores` | the running services that own values | `owner_of`, `each` |
| `WriteGate` | the rules of `set`: task, held key, barred track. A pure decision | `judge` |
| `PageRefresh` | one redraw per pass, only for the page on screen | `ask`, `flush` |
| `ParameterStore` | what a service with values must answer (trait) | `find`, `info`, `place`, `read`, `write` |
| `SoundValue` (`machines`) | one knob of one track in the sound | `read`, `write` |
| `KitValue` (`fx`) | one knob of an effect in the kit | `read`, `write` |

`Parameters` knows no service by name. A service knows neither the gate nor the page. `WriteGate` gets facts and gives an answer, so its tests need no fake.

```rust
/// What a service that owns parameter values offers. An optional part, like `DspPart`.
pub trait ParameterStore<C: CoreApi> {
    /// Where the value lives. Copied out while the owner is entered.
    type Place: Copy;
    fn find(&self, id: TargetId) -> Option<Row>;
    fn info(&self, row: Row) -> ParameterInfo;
    fn place(&self, core: &C, row: Row, track: Track) -> Result<Self::Place, Status>;
    /// Outside the owner: the firmware's setter may call back into the service.
    fn read(core: &C, place: Self::Place) -> i32;
    fn write(core: &C, place: Self::Place, value: i32) -> Result<(), Status>;
}

impl Parameters {
    pub fn set(&mut self, core: &impl CoreApi, id: TargetId, track: Track, value: i32) -> Result<(), Status> {
        let store = Stores::running(core).owner_of(id).ok_or(E_NOT_FOUND)?;
        WriteGate::judge(&Moment::now(core), store.info(id)?, track)?;
        store.write(core, id, track, value)?;
        self.refresh.ask(id, track);
        Ok(())
    }
}
```

## Files

```text
runtime/core/abi/src/
  parameter.rs                  ParameterInfo, Track; the id is TargetId of binding.rs
  provider/parameter_store.rs   the trait ParameterStore

runtime/core/src/rs/src/package/parameters/      beside package/bindings/
  mod.rs                        exports only
  parameters.rs                 Parameters;   parameters/tests.rs
  stores.rs                     Stores;       stores/tests.rs
  write_gate.rs                 WriteGate;    write_gate/tests.rs
  page_refresh.rs               PageRefresh;  page_refresh/tests.rs
  calls.rs                      the C calls dk_param_*, one line each

services/machines/src/
  parameter_store.rs            impl ParameterStore for Machines
  controls/sound_value.rs       SoundValue;   sound_value/tests.rs
  controls/parameter_access.rs  goes, with the click-only calls

services/fx/src/
  parameter_store.rs            impl ParameterStore for Fx
  knobs/kit_value.rs            KitValue;     kit_value/tests.rs

sdk/decl/imports/parameters.toml              the calls, from which the headers are generated
sdk/include/dk/platform/parameters.h          for module authors
```

Shared, not copied: the id comes from the bindings, the declared range from the [parameter table](parameter-table.md) reader (`packages/module-tables`), the check of the mode keys from `Fw::mode_key_held`, which `machines` uses for turns today.

A new kind of value, for example filters, adds one `parameter_store.rs` and one `..._value.rs` in its service. Nothing in `package/parameters/` changes.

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
| Unit | `WriteGate`: every rule as a table of facts and answers. `Stores`, `Parameters`, `PageRefresh` over a made-up store. `SoundValue`, `KitValue` over made-up memory | `<file>/tests.rs` beside the code |
| Contract, services | one suite for every service that offers a `ParameterStore`: what is set is read back; the range limits; a refused set writes nothing; after unload the parameter is gone; after a reload the same id works; a barred track is refused | by itself: the service suite sees the part in the `service!` call, as for `DspPart` today. It lives in `runtime/core/service-suite/src/service_cases/parameters.rs` |
| Contract, modules | every parameter a module declares can be found by name, has its declared range and default, and can be set and read back | by folder: each module with a `dk_module_parameters` table |
| Integration | a real module sets a knob of another one, through built files | `runtime/core` assembly tests |
| Device | only what the firmware shows: a knob set with its page closed is still there after the kit is saved and loaded, and the open page shows a change | one test per device, `services/machines/tests/parameters/set-value.device.test.ts`; one for an effect on DT2 or DN2 |

The device tests run once, before the PR of step 1 merges. Later changes in the gate, the stores or a module need none.

## To check before step 1

- Saving and loading a kit after a `set` with the page closed (finding 238, not run).
- How an effect's kit value is marked as changed when no knob was turned.
- One firmware function has no port entry yet: the one that gives the object of a parameter (finding 238, section 6).

Size: about 2 KB in the system package and up to 1 KB in each store [estimate], against the click code that goes. **Limit: 4 KB in all per device** (Em, 2026-12-26). No value is copied, so the size does not grow with the number of parameters. Step 1 measures it; above the limit it is trimmed, or goes back to Em before the merge.
