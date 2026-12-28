# Knob tables, get and set: milestone review (2026-12-29)

Static review of main at b176f11b0e (#1577 and #1600), by an agent that wrote none of it. Finding 1 was read again by a second reader, who found no module with the fault. Nothing was run. What follows from it is in [the plan](../plans/extensible-architecture.md), "Before MIDI: what the parameter review asks for".

**Verdict: sound, with faults.** The shape holds: tables, one reader, the system answers find/next/info from declarations, a service only places a row, one gated owner of the firmware setter. Three faults in identity and in the seam towards MIDI should be fixed before any id is saved by a MIDI mapping.

Read at local `origin/main` = b176f11b0e (the #1600 merge); `git fetch` was blocked by the hook. Nothing was run. [V] = read in code, [I] = inferred. All paths are under ``.

**Who owns what**
```text
identity   module table .id -> declared_ids.txt -> TargetId{hash(module), hash(id)}
range      table min/max -> firmware row (clamps); machines KnobTurns keeps a copy for turns
value      firmware (sound or kit); written only by StoredValue and machines' Fw::store
step lock  firmware; written only by Write::Turn in live recording; not readable per step
drawing    stock page from row words (machines/fx build rows); module canvas; PageRefresh
MIDI out   firmware setter switch; CC number is row word 6/7 from the device recipe
```
Facts that live twice [V]:
- A machine id is in `module.toml` `[[machine]]` and in the table.
- A parameter id is `pick` in `modules/machine/digikit/pluck/src/module.c` but `pick_position` (from the label) in `modules/machine/digikit/pluck/build/gen/gallery.json`.
- Table position is repeated by hand in SHOT's `enum { AT_SMP, ... }` and `SHOT_P_*`.
- `E_STATE`/`E_ARG` are hand-copied in `services/machines/src/controls/knob_turns.rs` and `sdk/include/dk/platform/param.h:11-12`.
- Scope and no-LFO have two constant sets (`DK_SCOPE_*` / `DK_PARAM_SCOPE_*`, `DK_PARAM_NO_LFO` / `DK_PARAM_INFO_NO_LFO`).

**Findings, by weight**

1. **A parameter id is not unique. Before MIDI.** [V]
   - The packer refuses a duplicate id only inside one unit (`packages/module-tables/src/check/parameters.rs:34-43`), and the id list keys by unit and id (`packages/module-tables/src/id_list.rs:2`).
   - `dk_param_find` and `TargetId` use module and id only (`runtime/core/parameters/src/parameters.rs:36-39`).
   - With two machines that both have `decay`, the second is unreachable and `dk_param_next` never ends: `seek` stops at the first match (`runtime/core/parameters/src/declarations.rs:81-88`).
   - The suite only caps the list at 1000 (`runtime/core/service-suite/src/service_cases/parameters.rs:190`); no case covers it.
   - Smallest change: the packer refuses a duplicate parameter id per module. Hashing unit and id instead changes the C call.

2. **`BindingRow` cannot name a parameter. Before MIDI.** [V] `runtime/core/abi/src/binding.rs:60-65` has no target kind, no track reference and no value map, which plan 4.4 promised. Actions and parameters share one `ItemId` space (`:12`). Change the row once, now, while `shortcuts` is its only reader.

3. **Learn and stock knobs need more than `row_code`. Design before MIDI.** [V]
   - The trait has one method (`runtime/core/abi/src/provider/parameter_store.rs:9-20`): no way from a row code back to an id (learn, change notice), and no parameters that the store itself lists (stock).
   - `Declarations` is module tables only (`runtime/core/parameters/src/declarations.rs:24,63`), and `ParameterPlace` is a place in a module table.
   - The part is versioned (`runtime/core/abi/src/provider/tables/parameter_store.rs:9`), so a version 2 with `find`, `next` and `parameter_of(code)` is additive. Today's shape need not break.
   - One hook on `cf.param.fn.set_value` could serve as the change notice. [I]

4. **`DK_E_HELD` pushes a retry queue into every caller. Before MIDI.** [V] `runtime/core/parameters/src/write_gate.rs:80-82`. `shortcuts` already has `pending_calls.rs`; MIDI and snapshots would each add one. Either one "latest value pending" owner in `Parameters`, or the rule applies to page callers only.

5. **The `above`/`min_gap` bound holds for turns only. Before MIDI maps SHOT's START and END.** [V] The doc comment in `knob_turns.rs` says a value set another way can cross it "and the module then plays nothing". Smallest change: the store returns the bounded range through the `range` argument it already has, and `Parameters` clamps.

6. **"`set` never locks a step and sends no MIDI" has no standing test.** [V for the two `set-value.device.test.ts` files; I for elsewhere] The signature in `ports/fw/param.toml` names the last arguments `notify, record, redraw`, while its own doc says record, MIDI, event. Fix the names and add one assertion to the live-recording test before MIDI, because of echo loops.

7. **gallery ids differ from table ids** (above). Fix before the workbench lists parameters: the packer writes them from the table.

8. **Kind branches in three places. Can wait for filters.** [V] `packages/module-tables/src/check/units.rs:8-23`, `packages/module-tables/src/module_declaration/parameter.rs:13-23`, and `runtime/core/parameters/src/declarations.rs:111-115` (scope derived from kind). A new kind costs about 12 hand-edited files outside its service. [I] Then: one list of unit tables with scope as a column.

9. **A new device fails late. Can wait.** [V] A missing function answers `E_MISSING` on every call (`runtime/core/src/rs/src/package/parameters/firmware.rs:20-26`), against 6.2 "never later". `VT_OBJECT_VALUE = 0x28` is a literal (`:11`). I found no branch by device name in these parts.

10. **Cost per call. Measure before snapshots.** `locate` walks every parameter of every module, hashing the module name for each entry (`runtime/core/parameters/src/declarations.rs:70`). [V for the code; I for the cost] A cache is internal and breaks no call.

**Foot guns nothing catches** [V]
- Raw units: `64` in place of `64 << 8` is accepted.
- A module's own id as text (`dk_param_find("digikit/shot", "smp")`): generate the constants into `module_ids.h`.
- Binds by table position: the packer checks only the unit (`packages/module-tables/src/check/pages.rs`).
- An ignored `DK_E_HELD` loses the value.
- Caught well: a stale id (`E_NOT_FOUND`), the wrong task (refused), Syntakt analog tracks (refused before any firmware call, `runtime/core/parameters/src/parameters/tests.rs:89-114`).

**Hotspots** [V, diff stats]
#1577 touched 7 of the 7 files of 6.2; #1600 touched 5 (not `runtime-areas.json`, not `devgen.rs`).

| Change | Hand-edited now | Target |
| --- | --- | --- |
| New knob | 1 table row and the DSP word; tools write `declared_ids.txt`, `[uses.*]`, `gallery.json` | 1 (was 5): met |
| Knob page | 0 | met |
| Custom page | 1 row | met |
| New machine or effect | 2 (`module.toml` and the table) | 1 |
| SDK call (`dk_param_turn`, 95bf16e76c) | 5, plus `version.toml` | 2 |

**Tests**
- No test: finding 1; finding 6; "every declared parameter of every module is found by name, set and read back" (`docs/design/parameter-access.md:176`), where only `test/sine` `level` is covered (`services/machines/tests/packed_machines.rs:250-268`).
- Twice: the statuses `E_CONTEXT`, `E_HELD` and the track refusal, in `write_gate/tests.rs`, `parameters/tests.rs:55-86` and per service in the suite (`service_cases/parameters.rs:328-362`). Keep "no firmware call" in the suite; drop the gate statuses there.
- Device: lean. Nothing in the two files is provable on the host.

**Names**
- `param.h` holds only the turn-scale errors; `parameters.h` holds `dk_param_*`.
- `ParameterStore` and `Stores` store nothing; they locate rows.
- `Device` in `runtime/core/parameters/src/device.rs` is a request context.
- Four things are called "Declarations".
- `dk_param_info_t` has a suffix; `dk_param_id` has none.

**Do not change**
- The tables and the one reader for packer and loader.
- No copy of values or labels in the system.
- `WriteGate` and `AdmittedTrack`.
- The one `StoredValue` and its lint rule.
- `TargetId` as hashes with no address.
- The versioned part.
- One redraw per pass.

**Em's call**
- Finding 1: unique per module (recommended) or unit in the id.
- Finding 4: does `DK_E_HELD` bind MIDI and snapshots?
- Does MIDI write with `set` or `turn` (locks, echo)?
- What module knobs send over CC on DN2 and Syntakt: marked open in `docs/design/parameter-table.md`, row words 6 and 7.

**Order:** 1 and 7, then 2, then the design of 3 and 4, then 5 and 6, then the MIDI service. Findings 8 to 10 wait for their first user.
