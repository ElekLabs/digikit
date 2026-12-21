# 227: probe 2, `ParameterStore` with forwarding in the system package

Marks: **[V]** verified here, **[D]** measured or read once, **[O]** open, **[C]** corrects an earlier claim. Host probe over fakes plus a read of `services/machines`, `services/fx` and the runtime contract on the tree at `2d11cd8c2f`. No firmware, no device run, no emulator. Probe code: `runtime/core/parameters` (crate `dkrt-parameters`, 19 unit tests, not used by any product code). Plan: [extensible architecture](../plans/extensible-architecture.md) 4.4, 4.9, 4.13 and Phase 1.

## Verdict

The model holds in every load order we could build, **with four changes to the plan** that the tests forced or the code showed. It does not hold as written for a `set` that runs inside the owner. **[D]**

1. **`get` and `set` have two halves.** The stock setter fires hooks that call back into the service, which is why `machines` runs its firmware calls outside its owner (`services/machines/dks/src/fw.rs:12`). A single `set(&mut self)` run under the owner's guard meets a busy owner in its own hooks. The probe's trait has `target(&self)` (owner half) and `read` / `write` (no `self`, run by the table's thunk after the guard is released). With `write` inside the guard the test `a_set_whose_stock_setter_calls_back_into_the_owner_finds_it_idle` fails; with the two halves it passes. **[D]**
2. **The forwarder must not hold the store, a range or the owner.** It asks the core's list of live providers on every call (`Live`). Holding a pointer makes the take-down order a rule the forwarder can break; holding a range makes a second copy that is out of date after a reload. The range is the store's, listed on demand. The plan's "an ID, a range and an owner" becomes: **an ID whose kind names the owner**, nothing else.
3. **An offset claim needs the owner's load count.** A new store after a reload hands out the same slot and the same count as the old one. The mutation test (drop the generation check) fails `a_reload_of_the_owner_keeps_the_consumer_and_cannot_move_a_new_claim_with_an_old_handle`: the old holder moves the new claim. The forwarder's `OffsetHandle` therefore carries the generation the core gives with each live provider. **[D]**
4. **Offsets are a second optional part, and claims carry their consumer.** `fx` has no offsets and, with no default bodies, would otherwise need four empty methods. A consumer that reloads must have its claims dropped, or an offset stays on a parameter for good; only the store knows which claims are whose.

Everything else in the plan stands: no `parameters` service, forwarding from the system package, offsets in the owning store, no wake-up needed for load order (the list of live providers is asked each time).

## The interface

All in `runtime/core/parameters/src/`, `no_std`, no heap, no trait object, no default method.

```rust
pub trait ParameterStore {
    const KINDS: &'static [Kind];            // one store per kind; the core refuses a second at load
    type Access;                             // plain data from the owner half to the firmware half
    fn list(&self, from: usize, out: &mut [ParamInfo]) -> usize;   // what is there now
    fn is_present(&self, id: ParamId) -> bool;
    fn target(&self, id: ParamId, track: Track) -> Result<Self::Access, Refusal>;  // owner half
    fn read(a: &Self::Access) -> Result<i32, Refusal>;                              // firmware half
    fn write(a: &Self::Access, value: i32) -> Result<(), Refusal>;                  // firmware half
}
pub trait ParameterOffsets {                  // second part; `fx` has none
    fn claim(&mut self, consumer: ConsumerId, id: ParamId, track: Track) -> Result<OffsetClaim, Refusal>;
    fn set_offset(&mut self, claim: OffsetClaim, offset: i32) -> Result<(), Refusal>;
    fn release(&mut self, claim: OffsetClaim);            // safe to repeat
    fn release_consumer(&mut self, consumer: ConsumerId); // safe to repeat
}
```

- **Typed ids.** `ParamId { kind: Kind, key: u32 }`. The key is the hash of module ID plus parameter ID (plan 4.4). `Kind` is the kind of module (machine, effect, later filter) or a stock kind. The loader's record kinds (`dkheader::KIND_*`) cannot serve: they are local to a service (`KIND_EFFECT` and `KIND_LFO_SHAPE` are both 1, `gen_limits.rs:221,226`). **[D]**
- **Typed refusals.** `NotFound`, `NotLoaded`, `OutOfRange`, `TrigHeld`, `NotOnThisDevice`, plus three the cases forced: `StaleClaim`, `NoRoom`, `Busy`. `Contract` is a status the caller does not know. `is_absent()` groups `NotFound` and `NotLoaded`.
- **Tables.** `ParameterV1` and `OffsetsV1` are `repr(C)` function tables in the shape of `QueryV1` (`runtime/core/abi/src/provider/tables/query.rs`): instance first, `of::<P>()` and `of_in::<P, G: Enter<P>>()` over generic thunks, results as `0` or a refusal's status; a busy owner answers `Busy`. The `kinds` array is in the table.
- **The forwarder, `Parameters`.** Verbs `list` (paged, cursor over stores in load order), `is_present`, `get`, `set`, `claim_offset`, `set_offset`, `release_offset`, `watch`, `unwatch`, `poll`, `consumer_down`. Its only state is a table of 16 watches. It takes `&impl Live` on each call.
- **Contract suite.** `contract::{run, run_with_offsets}` are generic functions over a `Rig<S>` (a store with one parameter loaded, plus moves the trait lacks: unload, load, hold a trig). The fake runs them on a Digitakt-shaped and a Syntakt-shaped device.

### Adoption in `service!`

Parts are named in the macro (`services/fx/dks/src/lib.rs:21`: `parts = [Records, Dsp, Tick, Describe, Reentry]`). The store adds `Parameters` and, for `machines`, `Offsets`:

```text
parts = [Records, Dsp, Tick, Describe, Reentry, Parameters, Offsets]
```

Needed in the contract: `PART_PARAMETERS = 10` and `PART_OFFSETS = 11` in `provider/row.rs` (beside `PART_PROCESSOR = 9`), the two tables in `provider/tables/`, two optional pointers in `ProviderHandle` (`handle.rs:20-33`), and `Live` is implemented over the handle list the core already keeps. A part is optional, so a service without it is untouched; adding the part constants is an SVC_ABI change (every service rebuilt, no flash), as the plan says. `of_in::<P, G>` takes the owner's guard exactly as the query part does. **[D]**

## Cases and results

All in `forwarder/tests.rs` unless noted; each asserts one behaviour.

| Case | Result |
| --- | --- |
| Store missing (get, set, claim, list, watch) | `NotLoaded`, nothing changes; a watch is kept |
| Owner loads later | The watcher gets one `Back(v)`, then nothing on the next poll |
| Module unloads while an offset is held | Claim dies first, the working value has no offset, the claim stays stale after the module returns, a new claim works |
| Owner reloads, consumer stays | `Gone` then `Back(v)` (the Sound kept the value); the old handle cannot move the new claim, which has the same slot and count. **Needed the generation (change 3)** |
| Consumer reloads | `consumer_down` gives back claims and watches; a second call is a no-op |
| Consumer goes down while the owner is busy | `Busy`, watches and claims kept, repeating the call finishes |
| Two stores for one kind | The second is refused at attach, in either order; the first keeps working; after it goes, the second can attach |
| Same ID after reload, changed range | `list` shows the new range, `set` refuses with it, `get` returns the Sound's old value |
| `set` while trig held, kit loading, out of range | `TrigHeld`, `NotLoaded`, `OutOfRange`; value unchanged; no watcher event |
| Offsets on Syntakt analog tracks, and on a store without the part | `NotOnThisDevice`; `set` on an analog track is allowed; track 12 is refused |
| Module load fails at each of its steps | State equal to before (rows, values, claims) |
| Claim fails at each of its steps | No slot taken |
| Watch table full | `NoRoom`, nothing added |
| Listing over two stores in pages of two | Every parameter once, in load order |
| Firmware changes a value by itself | `poll` reports `Changed` |
| `set` whose hook reads back through the forwarder | Succeeds only with the two halves (change 1) |
| Module unloads and loads between two polls | **Not seen** by the watcher; its claims are stale (see below) |
| Contract suite on the fake, Digitakt and Syntakt shapes (`fake/tests.rs`) | Pass |

Two of these are limits, not passes. A reload between two polls is invisible to a watcher, so "a parameter came back" is level-triggered. The modulator is told by `StaleClaim` on its next write; a value consumer needs no event, because the value is the Sound's and unchanged. A consumer that must know about a gap needs a per-parameter count from the store (a new method); the plan does not need it. And `NotFound` against `NotLoaded` cannot be told apart for a module parameter once its module is gone: both mean "not there now".

## What the plan asked us to settle

### Who owns the device's own parameters, and how they are named

**Owner: `machines` for the Sound array, `fx` for the kit.** `machines` already calls the stock setter (`ports/fw/param.toml`, `cf.param.fn.set_value` lists `core/services/machines`), and the Sound array is what the debug module already reads for a track (finding 119: `native_track_sound(active_kit, track)`, word `i` at `record + 0x14 + 2 * i`, 71 words on DT2 and 101 on DN2). Effect values are in the kit array, which `fx` reads every pass (`services/fx/src/fxpage/tick.rs:70-84`). Two kinds: `STOCK_SOUND` and `STOCK_KIT`. A store answers for several kinds through `KINDS`. **[D]**

**Name: neither the code nor the Sound-array index.** Finding 119: the index is a position, and "the same index has other codes on other machines". Finding 200: mirror indices 25 to 34 are shared by all machine types, so a lock or a snapshot saved for one machine meets another parameter after a machine change. Table addresses differ per device and per firmware (`param.toml` rules), and no cross-version stability of codes is shown **[O]**. So the key is the hash of a name we choose: the stock name in a table generated from the firmware's descriptor strings (`machine type` + `parameter label`), with a lock file like a module's. The machine type is part of the name, so recalling a snapshot onto a track that now has another machine gives `NotLoaded` and writes nothing. That makes presence depend on the track, not on the id alone; for stock ids `target` answers it and `is_present` means "in the table". No such name table exists today. **[O]**

**How a consumer lists them:** `list` over the store, in the same pages as module parameters, and the kind says which they are. A stock id is `NotFound` when it is not in the table (a closed set), `NotLoaded` when its machine is not on that track.

### Do offsets belong to the store in `machines`

Yes, as a second part. The tests that need the store's knowledge: claims die before their rows (`claim_dies_with_the_parameter`, in the contract suite), claims are counted per slot, claims are released by consumer. None can be done by a forwarder that holds no rows. The claim table must be written next to the code that adds offsets in the interrupt; the hook and its cost are probe 4. A host test cannot prove the interrupt side (a table read while a task writes it). **[O]**

### What `watch` needs

Nothing from the store beyond `target` and `read`. The stock paths (knob, MIDI, p-lock restore, LFO) write the array without telling anyone, and finding 119 settles that reading it once per UI pass is the way to see a change; `fx` already does the same for the kit (`fxpage/tick.rs:70`). `poll` does one `target` plus `read` per watch, 16 at most, and writes one event per difference; an event that does not fit waits for the next pass, none is lost or repeated. A push model would miss every stock write. **[D]**

### How a consumer learns that a parameter came back

By `Change::Back(v)` from `poll`, when the watcher saw it absent; and by `StaleClaim` on the next `set_offset`, which tells a modulator its claim died whatever the poll saw. The gap case above is the limit.

### What `machines` and `fx` lack today

| Need | `machines` | `fx` |
| --- | --- | --- |
| Reach by permanent id | Only (module record, word index) in a click flow: `paramapi.rs:46-62` (`row_of_word`), `:68` (`target` needs `ctx`, else `E_STATE` `:9`). No id table exists; needs the lock file's key beside each row | Rows are (effect row k, word j) (`fxpage/state.rs:23`); same need |
| Outside a click | `read` uses the page's view (`paramapi.rs:88-98`, `fw.object(view, code, track)`); a viewless path by track is needed (finding 119 anchors exist) | Reads the kit array directly (`tick.rs:73`); fine for reads |
| Write | Stock setter, owner-free half already exists (`dks/src/fw.rs:12`, `paramapi.rs:102`) | **None.** Only `seed_row` (`fxpage/kit.rs:27`) and defaults (`tick.rs:122`) write the array; whether a direct write or the stock setter is right for saving and notification is open **[O]** |
| Track | `TRACKS = 16` (`paramapi.rs:15`), checked in `target`; read the device's count (plan 4.8) | Values are per kit, sends per track (`fxsend/layout.rs:10`, `SOUND_ARRAY` `:17`): a parameter needs a **scope** (track, kit), which the probe's `Track` argument does not carry **[O]** |
| Typed refusals | Bare `i32`: `E_STATE`, `E_ARG` (conflates id, track and range), `E_HELD` (is `TrigHeld`) `paramapi.rs:9-13`. Range is clamped by the stock setter, not refused | None |
| Range | Rows carry min and max (`build/collection.rs:231`) | Knob range `0..RAW_MAX` (`tick.rs:115`) and a float `min`/`span` for the DSP (`state.rs:33-34`): the decimal range of 4.4 is separate |
| Present now | `reg.params.consumers()` gives the owner per row (`machines.rs:116`) | `s.owner[k] != 0` (`tick.rs:70`) |
| List | None by id | None |
| Offsets | None (no offset state) | Not wanted |
| An owner object | Yes | **State is statics:** `fs()` (`fxpage/state.rs:59`) returns `&'static mut FxpState`. A part needs an owner; this is a Phase 3 move first |

### Cost in the system package

Estimates, not measures **[O]**. The forwarder is about 10 small generic methods over one `Live`: on the order of 2 KiB of code and 384 bytes of watch table (16 entries of 24 bytes). Each store adds, in its own service file, a 24-byte table, a 16-byte offsets table and about 0.5 KiB of thunks. The package is placed at 518,632 bytes on the 1 MiB buddy block (finding 219), so room is not the issue; the cost is the SVC_ABI bump and the rebuild of every service. No flash.

## What a host test does not prove **[O]**

- That `machines` and `fx` can implement the trait: they are not adapted. The table above is the list; the contract suite is the check once they are.
- The real owner guard (`Owner<T>`) and `service!` adoption: the probe uses `Plain` and two test guards. `dkrt_abi` has no `PART_PARAMETERS`.
- The interrupt side of offsets: the read of the claim table by the hook, its cost, and tearing.
- p-locks, kits saving and the stock setter limiting values on the Syntakt (probe 3).
- Whether a module reload reseeds the Sound's values: the fake keeps them, `fx` has `seed_row` (`kit.rs:27`), `machines` unread.
- Stock names across firmware versions and the name table itself.
- That the live provider list's generation changes on every owner start: the core must give it.
