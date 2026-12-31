# Extensible digikit: architecture and migration plan

Status: **adopted by Em, 2026-12-17; reviewed against the code and revised 2026-12-21. Phases 0 to 2 are done but for two parts, and most of Phase 3 is on main** ([where it stands](#where-it-stands-2026-12-29)). Agreed and open decisions are in [section 10](#10-decisions-for-em).

**How sure each claim is.** Design claims carry one of these marks:

- **[checked]** read in the code by an author of this plan.
- **[scouted]** reported by a read-only agent with `file:line`, not re-read.
- **[experiment]** unknown until a probe shows it.
- **[estimate]** a judgement, not a measurement.

Firmware facts cite their finding, with the finding's own marks. The code audit behind sections 3 and 5 is [finding 208](../findings/208-architecture-audit.md), read at `cdf915b1ff`. The revision re-read the code at `2d11cd8c2f`. Nothing was run for either.

Contents: [1 Summary](#1-summary) · [2 The brief](#2-the-brief-and-where-it-is-answered) · [3 Where we are](#3-where-we-are) · [4 Architecture](#4-the-target-architecture) · [5 Duplication](#5-duplication-one-home-each) · [6 Adding things](#6-how-something-new-gets-added) · [7 Phases](#7-phases) · [8 Proof and risk](#8-proof-risk-and-order) · [9 Unknowns](#9-what-is-still-unknown) · [10 Decisions](#10-decisions-for-em) · [11 Documents](#11-documents-to-delete)

## 1. Summary

**The aim.** A better architecture: one owner for each piece of state, clear boundaries between services, no import loops, and one shared interface for what several services do. The flashed runtime stays small and everything else stays loadable.

**Architecture first, features after** (Em, 2026-12-21). Phases 2 and 3 are the architecture. An extra LFO, filters, snapshots, MIDI and the signal path picture come afterwards, and each one shows whether the new structure made it cheap to add.

**The diagnosis.** The foundation is sound. What is missing is one way to declare and reach a parameter. Each kind of module has its own, so every new kind rebuilds the same machinery.

**The change.**

1. One way to declare a parameter, for every kind of module.
2. One place to list, read, set and later modulate parameters: the system package, over a store that each owning service implements.
3. Failures that are silent today become visible.
4. One owner per piece of state in `fx` and `machines`, with one decision for where an effect goes.
5. Every limit a module can meet is a declared pool in the ledger that already exists.
6. One coordinated break of the SDK calls that load from the card, then a stable contract.

**What stays.** The layers, the loader, hot reload, the package graph, the resource ledger, `services/rows` and the split between runtime, services and modules. No new shared crate and no new service is needed for the parameter model.

**The method.** Design first. Features are used early only as probes, on paper and on the host, where being wrong is cheap.

**The size.** 28 PRs [estimate] and one planned flash. There are good stopping points after Phase 3, and after the MIDI service and the filters.

## 2. The brief, and where it is answered

- **Small runtime, loadable everything else, rare flashes:** 4.1, 4.9, 6.
- **Services as the interface to modules, offering resources:** 4.5, 4.6.
- **Coupling, cohesion, layering:** 3, 4.6, 5.
- **Locality and little churn:** 3.6, with targets in 6.2.
- **A 4th LFO, a filter:** 4.3, 4.4, Phases 4 and 5.
- **Device concepts against our own:** 4.2.
- **MIDI mapping, performance mode, scenes:** 4.4, Phase 6. Our scenes are called snapshots.
- **Devices with a different architecture, the Syntakt included:** 4.8.
- **Hot load, unload, reload and dependencies:** 4.4, 4.6, 4.9.
- **Naming, files, ownership, lifecycle:** 4.6, 4.11.
- **Duplicate code and paths:** 5.
- **How to add firmware support, ports, anchors, SDK:** 6.
- **Tests, contracts and the test pyramid:** 4.13, 8.

## 3. Where we are

### 3.1 What is sound and stays

- The layers, `CoreApi`, the provider contract, the package graph, hot reload, port files and the relay.
- A service loaded from the card can hook any site its port file lists, with no flash, including in an interrupt. The sequencer does this (`ports/fw/sequencer.toml`, `isr_build_trig_call`) [checked].
- **The resource ledger works.** Services declare pools in their manifest, the packer writes them, and the ledger judges every module's needs before it loads. A service can also claim units while it runs, with `pool_claim` and `pool_release` [checked]. `docs/ARCHITECTURE.md:181` says otherwise and is out of date.
- **A failed load is undone by the package manager,** which takes the package down from the state it reached (`runtime/core/lifecycle/src/manager/bring_up.rs:256`) [scouted].
- **Number assignment is already shared:** `machines` and `lfo` both call `dkrt_sdk::sticky::assign` [checked].
- Each of the seven services has a neutral crate, a thin `dks/` crate, one `service!` call and a contract test [scouted].

### 3.2 Coupling between services is low

- Only 7 to 8% of commits with hand-written service changes touched three or more services (November and December) [checked].
- No shipped service imports another [scouted], and the loader accepts such an import only as a hard need [checked].
- `machines` is the hotspot: 50 service commits in December, against 11 for the next busiest [checked]. It owns parameters, pages, knobs and glyphs, which other kinds need too.

### 3.3 Cohesion inside services is mixed

Files and line ranges are in [finding 208](../findings/208-architecture-audit.md). Three services have large import loops: 8 of 12 modules in `fx`, 8 of 9 in `lfo`, 6 of 28 in `machines` [checked].

- **fx:** the `Fx` owner holds no effect state. It lives in about 20 statics changed by free functions. `fxpage` and `fxsend` depend on each other. `builder.rs` (695 lines), `dsp/mod.rs` (578) and `routing.rs` (504) each hold several concepts.
- **machines:** loops through `machines.rs`. `fill_rows` handles machines, parameters and pages in one function with nine arguments. Six test-only methods sit on the owner.
- **samples:** streaming, the pool table and peak windows share one owner. One call takes 13 arguments besides `self`.
- **project:** two owners, `Project<H>` and `ProjectService`. "Engine" does not say what it is.
- **lfo:** constants in `records.rs` are imported back by five files. `graph.rs` mixes drawing with storage.
- **sequencer** and **shortcuts** are cohesive.

### 3.4 Failures that stay silent

- **An FX send that cannot be given** leaves the effect on the master, writes no log, and the load reports success (`services/fx/src/fxsend/apply.rs:79`, `:126`) [checked]. The ledger refuses most cases first, and the route popup hides SEND when saved choices fill the bus. What is left is a device with more send rows than send slots, as on DN2, and a refused table row.
- **A full shortcut queue** drops the key action (`services/shortcuts/src/shortcuts.rs:68`) [scouted].
- **Taking over an LFO shape's number** is not logged: `lfo.rs:202` passes an empty log function where `machines` passes a real one [scouted].
- **`sequencer` returns pass 0** when a device has no pass counter [scouted].
- **`machines` calls module code directly** for clicks and for page draw and input, past the check in `CoreApi::call_module` that the module is still loaded [scouted].

### 3.5 The runtime

- The flashed part is the resident core and `runtime/platform`. The rest of the core, `package/`, loads from the card as the system package. `CoreApi` is implemented there, so changing it needs every service rebuilt but no flash [scouted].
- `CoreApi` has 52 methods. `link_drain`, `table_put` and `table_row` have no service caller. `legacy_state` is still called by `machines`, and part of it is flashed [scouted].
- The DSP loader and parts of `abi` name machines and effects [scouted]. #1043 reworks that loader.
- A page canvas exists in both `runtime/platform/ui` and `machines`, held together by a conformance test [scouted].
- The device allows 12 providers (`sdk/decl/limits.toml`, `provider_max`), but the workbench has its own limit of 8 (`packages/workbench-core/src/modules/services.ts:13`). Seven services and the port file fill it, so the workbench would refuse the next service [checked].

### 3.6 What adding something costs today

- **A cross-cutting declaration:** actions and key bindings (#1222) touched 155 files in about 35 areas [checked].
- **Filters (#689, open but too old to merge):** 171 files [checked].
- **A change inside one service:** about 20 files (#1235, #1242) [checked].
- **A firmware value for a service:** named by hand in the port declaration, then once per device in the manifest [checked].

The lesson: work inside a service is cheap. Work that crosses kinds is expensive, because there is no shared place to put it.

## 4. The target architecture

### 4.1 Where something belongs

Take the first that fits:

1. **Data in a module.** A new sound, shape, parameter or preset.
2. **A module using existing services.** Snapshots, a chord generator, a track namer.
3. **A new call on the service that owns the concept.**
4. **A new service.** Only for a new firmware concept, or for policy that several modules must share.
5. **A platform change, with a flash.** Only for DSP sites, sites that run before the card loads, and tables the firmware reads that must grow. Save these up and flash once.

A feature is usually a module. Services grow with the number of firmware concepts, not the number of features.

### 4.2 The domain model

**Device concepts.** Elektron owns these. We keep no second copy. We offer typed views and places to extend.

Track, Sound, Machine, Filter, Parameter, Page, LFO, Trig, P-lock, Pattern, Kit, Project, Sample. Not every device has every one (4.8).

**digikit concepts.** We own their state and lifecycle.

- **Module:** something a user loads. **Service:** something modules depend on.
- **Parameter declaration:** a module's description of one parameter.
- **Action:** something a module offers that fires, such as "open page".
- **Binding:** links an input to an action or a parameter. A **shortcut** is a key binding.
- **Modulator:** adds an offset to a parameter without changing the user's value.
- **Snapshot:** a saved set of parameter values to recall or morph to. Not "scene", which Elektron already uses for a feature of its own on other devices.
- **Sound unit:** a module's machine, filter or effect (4.3).
- **Generator:** makes or filters trigs, as in mantra.
- **Claim:** a module's hold on a limited resource.
- **Parameter store:** the owner of a set of parameter values, as `machines` and `fx` are (4.4).
- **digikit project data:** what we save alongside an Elektron project. Never just "project".

**Where a concept exists on both sides, the device keeps the plain word.** An LFO is the device's. Ours is an "extra LFO". A project is the device's. Ours is "digikit project data".

**Words to avoid:** "Control" is already a physical knob or key in `dkcontrols` [checked]. "Processor" already means the Syntakt's second CPU. "Trigger" collides with trigs, so `DK_ACTION_TRIGGER` becomes `DK_ACTION_COMMAND`.

### 4.3 Sound units: machine, filter and effect

Each is built from the same four pieces:

- **Identity:** a permanent ID, a name and a short name.
- **Parameters:** the shared declaration (4.4).
- **Page:** knobs, or a custom canvas.
- **DSP entry points:** specific to the kind.

What differs:

- **Machine:** source stage. `note_on` and `render`. Needs a type number and a voice row.
- **Filter:** filter stage. `coef` and `process`. Needs a filter number. The first knob is always the stock cutoff and the module owns two more (#689).
- **Effect:** send or master. `process`. Needs an effect slot, and perhaps a send slot.

`Machine`, `Filter` and `Effect` stay separate types with their own lifecycles. They share what is really the same, and that is little: `fx` and `machines` have well under 100 duplicated lines between them [scouted]. The rows, the text helpers and the glyph drawing are already shared. So:

- **No new crate.** The small duplicates in section 5 move into `services/rows` and `services/bitmap`.
- **Number assignment** stays in `dkrt_sdk::sticky`. Saving and loading the map moves there too when filters become its third user.
- **DSP rows** stay separate. `DspPart` is the shared contract, and the row layouts have nothing in common.
- **No undo log** unless the test that fails a load at every step shows something the package manager does not undo (3.1).

An LFO is a modulator, not a sound unit.

### 4.4 Parameters, actions and modulation

**What a module can declare** (Em, 2026-12-21). Plain C tables in the module's own source, each with one reader. A module has only the ones it needs.

- `dk_module_machines` and `dk_module_effects`: what the module adds. `machines` reads the first and `fx` the second, which also holds routes and mix. Filters get a table of their own later.
- `dk_module_parameters`: every knob, whatever it belongs to.
- `dk_module_pages`: custom pages only. A plain knob page is made by the service.
- `dk_module_actions`: as today.
- `dk_module_bindings`: the module's default bindings, from any source. It replaces `dk_module_key_bindings`.

```c
const dk_machine_def dk_module_machines[] = {
    {.size = sizeof(dk_machine_def), .id = "pluck", .label = "Pluck", .short_label = "PLK"},
};
const dk_parameter_def dk_module_parameters[] = {
    {.size = sizeof(dk_parameter_def), .id = "decay", .unit = "pluck",
     .label = "Decay", .short_label = "DECAY",
     .max = 127 << 8, .def = 64 << 8, .glyph = &dk_glyph_env_decay},
};
```

**One table or several?** The same information with the same reader is one table. Different information or a different owner is a separate one. So machines and effects have a table each: a machine cannot be given a route. Bindings share one table with a kind: each one says that a source controls a target. Protobuf is for data that leaves the module, to the workbench and in an export, where one typed list does have a kind. It cannot hold the glyph and function addresses that the loader fills in, and the device would have to decode it.

**One way in.** Everything that controls a module goes through the same path: a source (a key, a note, a CC, an NRPN number, a snapshot, an LFO) names a target (an action or a parameter), and the directory reaches the owner. A module declares a target once and every source can use it.

This follows `dk_module_actions`, which ships. The packer reads the table from the built module, checks it, and lists the table and its count as **exports** of the module. Nothing about it goes in the header. The reader takes the table from the loaded module, with every read bounds-checked, and runs no module code (#1303) [checked]. For actions and bindings that reading code is the directory's (`runtime/core/src/rs/src/package/bindings/`), the one reader since the service move (2026-12-25); `shortcuts` asks it through `CoreApi`. `machines` and `fx` read their tables through the same one when they get them.

- `unit` names the machine, filter or effect it belongs to. Without it, the parameter is a module setting.
- Table order is DSP word order. Today that rule lives only in comments.
- The permanent ID is the module ID plus the parameter ID. Renaming one breaks saved data. Each module commits a lock file of its IDs beside `build/gen/module_ids.h`, and the packer refuses a removed or renamed ID unless the lock file is changed too.
- **Values** are stored as knob steps (step x 256), as the device already stores them for machines and effects alike. An effect may add a decimal range for its DSP. An action has no value (Em, 2026-12-21).
- **IDs** can be added, never removed or renamed. The build enforces it (Em, 2026-12-21).
- **Per track or per kit:** a parameter says which of the two it has a value for.
- **Modulation:** a field says whether an LFO may move it. Since #1489 every machine knob can be chosen as an LFO destination, on every device; before, a row copied that setting from its template. The declaration makes it explicit, so that a module can say no.
- **Options for one kind:** latched, tune role and display row stay as fields that the packer refuses on the wrong kind.
- **Callbacks and canvas pages:** action tables already hold function pointers, so a page table may too. `shot` decides it: it has click handlers, two canvas pages and knobs shared between them. [experiment]
- **#1220 adds two calls.** `dk_machine_param_set_bound` becomes a field. `dk_machine_page_set_turn_scale` stays a call, because it follows the zoom of the page on screen, and tables hold what never changes (Em, 2026-12-21).

**Who reads and sets them.** The system package offers these calls to modules and services:

- `list` and `find`, with range, kind and text.
- `get` and `set` the base value on a track. Setting goes through the stock path, so kits save as usual.
- `watch` for changes.
- `claim_offset`, `set_offset` and release, for modulation. Added in Phase 4.

**Who owns the values.** `machines`, `fx` and later filters each implement a `ParameterStore`: list, get, set, and "is this parameter there now". It is an optional part of the provider contract, adopted in `service!` the way `DspPart` is.

- The package forwards each request to the store that owns the value. The ID says which store that is, and the package asks the core for the running services on every call. It keeps no pointer, range or value.
- Setting a value has two halves (probe 2). The owner finds the target, then the stock setter runs after the owner is free again, because the setter calls back into the service.
- Offsets are a second, optional part. A claim is tied to the load it was made in and to the module that made it, so an old claim can never move a new one.
- Each store knows its own rows, and where the values are kept: the Sound for machines and filters, the kit for effects, the settings store for module settings.
- Offsets belong to the store too, beside the values they change. `machines` is the one that needs them, and it owns the interrupt hook that adds them. The package only forwards the calls. When a module unloads, its store drops the offsets before it frees any row. Probe 4 confirms this.
- **`machines` owns the values saved with the sound, `fx` those saved with the kit** (Em, 2026-12-21). That includes the device's own parameters, so that MIDI and snapshots can reach a stock cutoff.
- A stock parameter is named by its machine and its label, never by its position, which means something else on another machine. A snapshot recalled on a track with a different machine leaves that machine's knobs alone (Em, 2026-12-21).
- A filter's stock cutoff is not in the module's table. A custom page may point at it. Settled in Phase 5.
- `fx` has no way to set a value from outside today, and its state is in statics, so PR 3a comes before its store.

**Why this is not a service.** A `parameters` service would have to be imported by `machines` and `fx` when it happens to be there. The loader accepts a service import only with a hard need, a running service is not told when another one starts, and reloading `parameters` would take down `machines`, `fx` and every module they serve [checked]. The system package is always there, so there is no load order to handle. A snapshots module stays up while `machines` reloads, and its values return when their owner does. The cost is a new provider part: every service is rebuilt and older ones are refused, with no flash.

**P-locks.** Stock p-locks work by position in the Sound, so a module's machine knobs are in range for them. Nobody has tested one end to end (finding 200). A turn with a trig held takes a different route from the plain setter (finding 160 on the closed #1058 branch, to return under a new number), so `set` changes the base value and never writes a lock. It refuses while a mode key (TRK, FUNC, PAGE) is held, as the sample picker does today; with a trig held it still sets the base value (finding 238).

**How values combine.**

1. The user's base value, or the step's p-lock. Stock.
2. Smoothing, MIDI modulation and the stock LFOs. Stock.
3. Our offsets, summed and clamped.
4. The DSP.

The firmware rebuilds its working copy every audio block and adds its LFOs there (findings 04 and 149), so an offset added after that never reaches the saved value and cannot build up. The hook points exist on all three devices [checked]; see the [appendix](#appendix-firmware-facts-for-probes-3-to-5). Module code never runs in that interrupt: modules give data, and our own code does the arithmetic. Whether it works in practice, and its cost, is an [experiment].

**Cost.** The stock interrupt handler already takes much of its time on the Syntakt: about 117,000 of roughly 126,600 instructions per block, or 92%, by the figures in `devices/syntakt.toml` [checked]. Extra modulation may not fit there. Probe 4 measures the stock cost on each device before adding anything.

**Conflicts.** Offsets add up. For base values the last write wins. Both are shown in the workbench.

**Actions, parameters and bindings.** An **action** fires. A **parameter** holds a value. A **binding** says what controls one of them: a key, a MIDI note, a CC or an NRPN number. A module says what it offers and never what controls it, apart from its default keys. The value kind of action (`DK_ACTION_VALUE`) goes once parameters can be set, so the value and choice actions of [shortcuts](shortcuts.md) 8.17 become parameters. Its binders become the input services below.

**How bindings are kept** (Em, 2026-12-21). `shortcuts` and `midi` are services a user may load or leave out, so neither may need the other, and no table may belong to one of them.

1. **What a module offers** is const data in the module: its actions and parameters. It is there whichever services are loaded.
2. **What controls it by default** is one table, `dk_module_bindings`, for every kind of source:

```c
const dk_binding_def dk_module_bindings[] = {
    {.size = sizeof(dk_binding_def), .source = DK_SOURCE_KEY,
     .key = {.hold = DK_KEY_TRK, .press = DK_KEY_PAGE}, .target = "mantra"},
    {.size = sizeof(dk_binding_def), .source = DK_SOURCE_CC, .cc = 20, .target = "decay"},
};
```

3. **The directory** is in the system package, which is always loaded. It finds an action or a parameter of a loaded module by a stable ID, fires the one and sets the other. The core knows every loaded module, so it also finds the ones that need no service. A service cannot: it hears only about modules that need it [checked].
4. **The binding list** is beside it. It holds the modules' defaults and the user's changes, decides which applies, saves the changes and keeps those of missing modules. It treats the source as a kind and a few bytes and does not know what a key or a CC is.
5. **An input service** watches its input, reads the bindings of its own kind and asks the directory to act. `shortcuts` does keys and `midi` does CC, NRPN and notes. What is special to an input stays with it: chords, stock keys and clashes in `shortcuts`; channels and learn mode in `midi`.

```rust
struct TargetId { module: ModuleId, item: ItemId }      // stable: the module ID and the action or parameter ID

enum Target {
    Action(TargetId),
    Parameter { id: TargetId, track: TrackRef, range: ValueMap },
}

enum TrackRef { OfChannel, Selected, Fixed(u8) }        // which track a value goes to
struct ValueMap { from: i32, to: i32 }                  // the part of the range used; from above to turns it round

struct Source { kind: SourceKind, code: [u8; 4] }       // the input service reads the code
struct Binding { source: Source, target: Target }
```

- **How a service gets its bindings** (agreed with the shortcuts session; the calls are specified in [shortcuts](shortcuts.md) section 9). It asks the core, through `CoreApi`, for the bindings of its kind, the actions of the loaded modules (`actions`) and a count that changes with the list. `fire` runs an action as its module, and `action` reads its scope, kind and label, so a service stores no callback and reads no module. It reads them when it starts and again when the count has moved, and may keep a derived table for fast matching, as `shortcuts` needs in its key hook. The core pushes nothing and does not know who listens.
- **Built (2026-12-23, milestone b, lane binding-model).** `ModuleBindings` (`runtime/core/src/rs/src/package/bindings/`) is a checked view of one module's actions and default bindings: the module id and where each table is in the module's own image; only `parse` makes one, and every read goes through the same checks again. The loader parses both tables after placement and before `init`; a damaged table, an unknown source kind, a reserved field that is set, a kind that is not a trigger, or a module id that another loaded module has logs `BINDINGS_REFUSED` once and refuses that module (`E_FORMAT`), and the card loads on. `Directory` (the UI task's alone: the main-OS task runs the boot hook, the live jobs and the DSP steps, so no interrupt is masked and a `CoreApi` call from another task is refused) holds one view for each module record and the order they were published in (no rows kept), and refuses a module past the totals of actions and default key bindings (`[limits.max] shortcut_actions`, `shortcut_bindings`): `hold` (before `init`), `publish` (live, the revision moves), `withdraw` (failed or gone, before the block is freed); `action` copies out, and `fire` copies the callback with its module's load generation and lets the directory go before module code runs. A module that still exports `dk_module_key_bindings` is refused at load, and one with default bindings needs runtime 0.21.0 (`module_bindings` of `sdk/decl/version.toml`). `BindingList` is the pure resolver `rows(kind, from, out)` over the published defaults and the user's changes (`UserBindings`, built 2026-12-26, [shortcuts](shortcuts.md) 9.6). The service move (2026-12-25) added `actions(from, out)`, the list of every action of the live modules, and removed the service's own table reader. Value actions are gone: the three fields they used are reserved (0 or NULL), and a count is written `sizeof table / sizeof table[0]`, which `patchkit pack` checks against the table symbol's size.
- **Without the system package** there is no loader, so no module and no service runs either. The list needs no fallback in a service.
- **A page scope** belongs to the action (`scope` in `dk_action_def`), not to the binding. Capturing a chord stays in `shortcuts`.
- **A new input** adds a kind and a small service. A binding whose service is not loaded waits. A kind nobody knows is kept and skipped.
- **A key on a parameter** (step, toggle or set) fits the table and is not planned yet.
- **Which one applies:** the project's choice, then the choice for all projects, then the module's default.
- **How the user's changes are saved** (2026-12-24, [shortcuts](shortcuts.md) 9.6). As digikit settings, one per module, `~b/<module id>`: a version byte, then entries, each with a length byte (11 bytes an entry, at most 177 in a module); a target may have several. The owner is `UserBindings` of the runtime, whose only state is a counter. The value uses the two setting scopes that exist: **project** is the project's `.dkp` file, and **device** is the settings record on the card, for all projects. The page asks each time, EVERY PROJECT (the first choice) or THIS PROJECT, and THIS PROJECT needs a project save to last. For every project the device value is written first and then the project's entry is dropped; if that fails, the device value is put back. A reset goes back to the module's keys. An unknown version is kept and changes are refused; a damaged value reads as unchanged, is logged and may be overwritten. A refusal reads `NOT SAVED: <reason>`. Only changes are saved.
- **It uses the one settings interface** (4.9), with the scope named in every write. Today a project write also updates the card's copy as the last used value [checked], which would carry one project's mapping into the others.
- **Room.** A project file holds up to 16 KiB and the device record 8 KiB, each for all its settings. The device record is a fixed area at the end of the store with one buffer in the flashed core, so making it larger needs a flash and moves the area on existing cards. If device-scope bindings outgrow it, they move to a file of their own in the store, which needs neither. **[C] (2026-12-24):** the list declares no pool of its own; it shares the 8 KiB device record, and a write that does not fit is refused.

What happens when something is missing:

- **No `midi`:** module knobs still answer their stock CCs, because `machines` does that. MIDI bindings wait.
- **No `shortcuts`:** actions still work from MIDI and from the module's own page. A module with a key in its table brings `shortcuts` with it, as today (Em, 2026-12-15). A MIDI source never makes a module need `midi`.
- **Neither:** the module plays and its knobs work.
- **The module is missing:** its bindings are kept, shown as missing, and work again when it returns.
- **An action or parameter is gone from a newer version:** the binding is kept and marked. It is never moved to something else.

### 4.5 Services and the resources they offer

Each service owns one firmware concept and the limited things that go with it.

- **machines:** machine and filter types, their lists, pages and voices. Offers type numbers, parameter rows, page rows and voice rows.
- **fx:** effects, where they sit and their kit values. Offers effect slots, send slots and parameter rows.
- **lfo:** waveforms, and extra LFOs from Phase 4. Offers wave numbers and extra LFO slots.
- **sequencer:** trig shaping and trig editing. Offers track claims and step masks.
- **samples:** sample pools and waveform peaks. Offers pool entries.
- **shortcuts:** key bindings. Offers binding slots.
- **project:** digikit project data.
- **midi** (Phase 6): MIDI bindings.

The loader has room for 12 providers. Seven services and the port file use 8 [scouted], so `midi` makes 9.

**Reserving resources: declared by default.** If a module can be refused because something has run out or is taken, that thing is a pool in the ledger. `machines`, `fx` and `lfo` do this. `sequencer` (track claims), `shortcuts` (binding slots) and `samples` (pool entries) keep private counts that the ledger never sees [scouted].

- **Declare.** The manifest gives the name, the size and the reason for it: firmware format, physical limit or our budget.
- **Claim.** What a module needs is in its header, judged before it loads. What depends on the user is claimed at run time with `pool_claim`.
- **Refuse.** The refusal names the pool. Every service refuses the same way.
- **Return.** When a module unloads, its claims go back.
- **Report.** The menu and the workbench show what is used, and by whom. The ledger remembers the module of each claim, a run-time claim included (Em, 2026-12-26). Today it knows only how many.
- **What a claim says** (direction, Em, 2026-12-26; built as far as a user needs it, first with the pools of `shortcuts`): *what* (one job, such as "shape the steps"), *where* (track 3, or the whole device), *how* (alone or shared) and *by whom*. Two modules clash only over the same job in the same place, so shaping the steps of a track does not stop a filter on it. A place in the sound path is the same thing seen from the chain (4.8).
- **The service decides, the ledger shows.** Whether a job can be shared, in which order and who gets it stays with the service that owns it. The ledger records it and decides nothing beyond "is there room".

A service with no resources says so, and leaving it out fails the check. An internal queue that a module never meets is not a resource.

**Three kinds of conflict.**

- **Not enough left.** Known before loading. The ledger refuses, and nothing changes.
- **Two modules want the same thing,** such as a track. The first to claim keeps it. Which track is whose stays with the service: the ledger only counts.
- **Two modules change the same value.** That is a rule, not a limit (4.4).

The interrupt does not read claims today. It reads only the sequencer's skip mask and step masks [scouted], and that stays so.

**Why there are only 8 extra machines.** The stock firmware does keep machine data in several fixed tables (finding 100). `core/rows` already copies those tables and points the firmware at the copies. The 8 is our own reservation. DT2 already reserves 16 type rows, but only 8 have DSP voices [checked]. More needs extra DSP rows and a bigger saved map, so it belongs in the planned flash.

**Load only what is needed, and nothing twice** (Em, 2026-12-26 and 27). A user installs the system and the modules they want. Each module brings its services, and they leave with the last module that needs them.

- **A service is one concept, and the unit that is loaded.** A new feature (MIDI, filters, snapshots, a crossfader) is a service of its own, so it is there only for those who use it. Needs go down, never sideways: no service needs another one.
- **A service leaves with its last module** (agreed 2026-12-27, built in #1577). It is asked and answers for itself; the core knows no names. `samples`, `sequencer`, `lfo` and `shortcuts` go. Three stay for now, each until its reason is gone (Em, 2026-12-27, for the first two):
  - `fx`, because it holds the turned knobs of the effects in its own memory. On the emulator they came back at their defaults when `fx` left with the last effect. It leaves once the project keeps them (`docs/design/project-parts.md`).
  - `project`, because modules that save settings per project do not say so. The packer adds the need from the calls a module makes, with the rebuild of all modules at the end of the builder calls. Then `project` leaves like the others.
  - `machines`, because it makes the empty, silent placeholder (MISSING) of a machine that is not loaded. That is the job of whoever is always there: it moves to the base system (`core/rows` and the DSP side, flashed). It also covers a boot without any machine module, where a track with a type of ours now gets a row that sounds like a stock machine [from the code, not tried]. A piece of its own; the silence in the DSP is looked at first.
- **Services are not cut into parts that load by claim.** Measured on 2026-12-26 (static, Digitakt II): of the code of its services SHOT uses 99%, Ascend at best 87%, Mantra 79%, Pluck 74%; Track Solo 21% of 28 KB. Cutting `machines` as finely as possible would save a simple machine about 25 KB and SHOT nothing, for a new kind of file and one owner object cut in pieces. Looked at again if a service grows a large part that few modules use.
- **Work that two services both do is written once.** Reading a module's tables is in the system: linked into `machines` it cost 21 KB and broke the limit of 128 KB for a service file. Reading and setting parameters (3e) is the second case. Drawing a module's page is the third: `machines` and `fx` each have their own today.
- **What goes into the system** is what loading itself or almost every module needs, and nothing else. It is about 595 KB (code 348, constants 88, working memory 159), of which the menu, pages and shortcuts are about 75 KB. The first savings are three fixed blocks: the loader's (82 KB), the file jobs' (47 KB, initialised, so also in the file) and the lifecycle's (34 KB).
- **An update that changes no flashed code should need no flash** (open, 2026-12-28). Today it does: the flashed core reports the runtime version and the service ABI, and the workbench compares those, though the system package on the card is what loads and judges a module. #1577 changed only card files and still needs a flash for that reason. To design: the core reports its own version (the resident table), the package reports the runtime's, and each file is compared with the one it depends on.
- **A module depends on the contract, not on a file.** In the source that is so: a call's service is one line in `sdk/decl/imports`. The packed file names the service, so moving a call to another one means rebuilding every module. Design to Em, for the SDK break at the end of the builder calls.
- **One name per resource, in one place** (Em). An effect place has six names today: the service's pool, the record's claim, `[limits]`, `[chain.slots]`, the module's `[[fx]]`, the reserved rows. The name is the *resource*; "capability" is taken by four other things.

**One declaration per resource** (agreed with Em, 2026-12-27). The service that owns a resource declares it once, in its own `module.toml`. Everything else is generated from that or reads it:

```toml
# services/midi/dks/module.toml
[[service.resource]]
name  = "mappings"        # midi.mappings, everywhere
label = "MIDI MAPPINGS"   # what CAPACITY, MODULES and the workbench show
limit = 64                # or "device:NAME" (devices/*.toml), or "chain:PLACE" (the chain files)
why   = "budget"          # firmware | physical | budget
claim = "record:mapping"  # one for each declared mapping; or "call", at run time
```

- **From it come** the pool in the ledger, the constant for the service's array, the claim in a module's header, the lines in CAPACITY and MODULES and the texts of the workbench. Today a new one means about nine files changed by hand, with a field in `devdata.rs` and an array size in `devgen.rs` (counted on #1529). Target: the service's folder, and one line in a device file if the number differs per device.
- **Where a limit has two homes, one goes:** `[chain.slots]` and `fx_slots`/`send_slots` agree today with no check. The chain keeps the number (4.8), and the pool says `limit = "chain:slots.total"`. This is part of step 1.
- **The chain says where, the ledger says who** (Em, 2026-12-27): `planner.place(&wish)` gives the place, and the claim records the module and that place. The chain crate stays pure: it counts nothing and knows no module. Key bindings, memory and mappings are not in it.
- **The ledger says by whom.** Each claim holds the module, a run-time claim too, which today counts for the service. A place also holds which one: track 3, or the second insert. The service still decides who gets it.
- **What a user sees:** a full resource names who has it ("LFO SHAPES FULL: LFO SHAPES 1 USES 8"), and CAPACITY opens a line to the modules behind it.
- **An unknown resource is refused by name.** Today a claim on a pool that no service has is skipped without a word, so a module loads without having been judged.
- **Not in it:** no engine that shares or orders things, no new file kind, no central list. Internal queues stay private.
- **Steps:** (1) the declaration and what is generated, nothing visible changes (done, #1610); (2) by whom and where, with the texts (done, #1610); (3) key bindings, actions and track claims become resources. A step that costs more than 1 KB goes to Em first. MIDI is the first new user, and the count of 6.2 is made with it.

### 4.6 The standard service

The layout, the template, the checker and the shared tests are designed in [the standard service](../design/service-standard.md).

```text
services/NAME/
  README.md            the five answers below
  src/lib.rs           docs, `mod` lines and a short `pub use` list; no logic
  src/NAME.rs          the owner: private state, lifecycle, one method per request
  src/<noun>.rs        one concept per file; a folder of verbs past about 400 lines
  src/<x>_facet.rs     only where behaviour differs by device: the question, as a trait
  tests/contract.rs    load, unload, reload and refuse, on every supported device
  dks/module.toml      what it owns, offers, hooks and needs
  dks/src/lib.rs       the `service!` call
  dks/src/exports.rs   the calls modules make
  dks/src/hooks.rs     firmware hooks: decode, then ask the owner
  dks/src/firmware.rs  firmware calls behind the crate's traits
  dks/src/device/      dt2.rs, dn2.rs, st.rs: each device's answers to all the questions
```

Files other than `lib.rs`, `NAME.rs` and the contract test exist only when needed.

**A device difference is a fact or a facet** (Em, 2026-12-24). A number or a yes/no is a fact: it is in the device's TOML, the build turns it into `DeviceProfile` (or the chain, for the signal path), and the code is the same on every device. Only when a device needs other code is it a facet: a trait with no default methods, answered in that device's one file, so a device without an answer does not build. A facet that only returns a number is a fact in the wrong place.

**Facets and the chain work side by side; the service sits between them** (Em, 2026-12-24). They never call each other. The chain is pure data and decisions about the signal path and calls no firmware, so it stays testable without a device. A facet does the work that differs by device and may call firmware.

| Step, for a filter picked on a track | Who | Differs by device |
| --- | --- | --- |
| Read what is selected | facet | yes: Elektron keeps it in another place on each |
| Decide whether it can go there | chain (`Planner::place`) | no: same code, the device's chain data |
| Install it | facet | yes: DSP, or the peer CPU on the Syntakt |

```rust
// in the owner of the service; names are examples
let filter = Device::filter_type(&page);               // facet
let place = Planner::place(&chain, &filter.wish(), &used)?;   // chain; `fx` places effects with it today
Device::install(place, &filter)                        // facet
```

A refusal of the chain is a named `Refusal` and reaches the user before anything is installed. The facts a facet needs (which CPU runs the voice stage, the number of tracks) come from the chain or `DeviceProfile`, never from the facet itself.

**When a facet moves out of its service: at the second service that asks the same question, not before.**

```text
now, only machines asks                            when filters ask too (Phase 5)
services/machines/src/machine_type_facet.rs        services/selection/src/selected_sound.rs
services/machines/dks/src/device/{dt2,dn2,st}.rs   services/selection/src/device/{dt2,dn2,st}.rs
```

1. The trait moves to a small shared crate beside `services/rows` (`selection` is a working name) and gets the second question: `SelectedSound` with `machine_type(page)` and `filter_type(page)`.
2. Each device's answer moves with it. The firmware names it uses stay declared in the `module.toml` of each service that links it.
3. `machines` and `filters` import the crate. Neither keeps a copy, and neither imports the other.
4. The facet's shared tests move too and run for all three devices. A device that has no answer does not build.
5. The move of `machines`' part is a commit of its own with the same built bytes. The second question comes after it.

What stays in a service: a facet only it uses (`SourcePagesFacet`), and the install step, unless filters turn out to install the same way.

**Five answers in every README:** what it owns, what it offers, what limits it, what firmware it touches, what it needs.

**The same verbs everywhere.** Today the services use about fifteen words for taking and giving back [scouted].

- Lifecycle: `start_in`, `attach`, `detach`, `stop`, as now.
- Members: `check` changes nothing, `add` succeeds fully or leaves no trace, `remove` is safe to repeat.
- Limited resources: `claim` and `release`.
- Firmware-visible data: `publish` and `retract`.

**Rules.**

- One owner per piece of state, with private fields. No `_for_test` methods and no free functions changing statics.
- Tables that assembly reads stay where they are, behind their owner.
- The owner passes parts to each other. Parts never import the owner, which removes the loops in 3.3.
- Anything a module can be refused for is a declared pool (4.5).
- Six or more arguments means a missing type.
- A service may use another service, but only through its declared, versioned calls and as a hard need. Never its state, hooks or statics. One does since the module fx values moved into the `.dkp`: `fx` calls the record part of `project` (`dk_project_part_register`, `_bytes`, `_splice`), so `fx.dks` hard-needs `project.dks`, which loads before it, and a reload of `project` reloads `fx`, which registers again. Card preparation follows the needs of services (module, then `fx`, then `project`). What several services need goes through the core.

**Ending work in progress** (Em, 2026-12-27). Every service with work that goes on after a call (a sample load, a save) can end it, in the same three steps:

| Step | Question or order | `samples` | `project` |
| --- | --- | --- | --- |
| a module leaves | `detach`: end what runs for this module | cancels its loads | nothing: a save belongs to the project |
| may it go now? | the service answers for itself | yes, `detach` cancels | not while it saves |
| the service itself leaves | `can_stop`: is anything still running? | waits for the cancelled load | stays |

Cancel or finish is the service's choice, since a load can be thrown away and a save cannot. A service without such work writes nothing. To add to the standard suite: after `detach` nothing of the service writes for that module any more, and the service stops being busy after a limited number of ticks. That test would have found the fault of 2026-12-27, where `samples` could be freed under a running load.

**One owner for leaving** (agreed with Em, 2026-12-28; done in #1614; [review](../design/unload-review.md), made before it). The order, the graph and the single way back after a failure are sound and stay. The gap: the lifecycle manager believes that stopping a package and freeing its memory cannot wait. They can, so the session, the loader, the live job and `Rt` each remember a part of "still leaving", with nine loops that ask again and five ways to give up. Its model tests never see a wait there. That gave the empty sweep loop (#1594), and a block that is freed before the readers of its table rows are known to be gone.

1. **The manager owns leaving, to the end.** `stop` and `free` may answer "not yet". One state, `leaving`, one owner, one order: unpublish, wait for the readers, stop, free. Free is last, always. The copies of that fact in the session and the loader go.
2. **One driver.** The manager's `step` ends every wait by itself, in the UI pass, also when no job runs. Job and `Rt` only read what it reports.
3. **A wait is a condition, not a count.** A refusal is "wait" (playing, a menu open, busy) or final; only a final one ends the attempt. (The reload queue does this with the open-menu fix.)
4. **Work in progress cannot be forgotten.** A service must say whether it has work that outlives a call: no default. The contract suite then unloads it in the middle of that work: nothing writes afterwards, everything claimed is back, the memory is free within a bounded number of passes.
5. **A wait is asked while everything it needs still runs.** A service first finishes its own work, with its consumers gone and its tick still running; only then is it unpublished and stopped. (Found in the review of 2026-12-29: asked after the tick had stopped, work that only the tick ends never ended.) The contract case unloads a service in the same change as its last consumer, with work begun.
6. **What cannot end is shown.** After a bound the package stays, marked, and MODULES says RESTART NEEDED for it; everything else goes on working. Today it retries in silence and blocks every later load.

Proof: the fakes answer "not yet" at every step, 0, 1 or 2 times, with a load, unload or reload in between; the invariants are "gone holds nothing", "free comes last and after the readers", "the step alone ends it". Card files only, no resident code; expected size about neutral, above 1 KB to Em. It goes before anything new on the lifecycle, and before MIDI.

**Before MIDI: what the parameter review asks for** (2026-12-29, [review](../design/parameter-review.md)). The shape is sound and stays: tables, one reader, the system answers what knobs there are, a service only places a value. In this order:

1. **A knob's name is unique in its module** (done, #1613). Today the packer refuses a name twice in one machine only. Two machines of one module may both have `decay`; then the second is never found, and `dk_param_next` never ends. No module has it yet. The packer refuses it; the list of knobs ends in every case; a contract case covers it. The gallery takes its ids from the table.
2. **A saved mapping can name a knob.** The binding row gets the kind of its target (action or knob), the track, and the range that the control covers, while `shortcuts` is its only reader.
3. **Learn and stock knobs** ([design](../design/midi-seam.md), agreed with Em 2026-12-29; the size of the stock knobs still goes to Em): a store can say which knob a value belongs to, and can list knobs of its own; version 2 of that part, nothing breaks. Stock knobs are then one more store behind the same `dk_param_*` calls.
4. **A write while a key is held** (same design): one owner keeps the latest value, not a queue in each caller; whether MIDI writes as a set or as a turn (step locks, MIDI echo).
5. **Limits between two knobs** (SHOT's start and end) hold for every write, not only for turns.
6. **"A set never locks a step and sends no MIDI" has a test.**

Later, with their first user: one list of the kinds of units (filters), a device that lacks a function fails at build (new device), the cost of a call measured (snapshots).

### 4.7 Device differences

- What a device is, such as its tracks and limits, is data in `devices/*.toml`, read through the generated `DeviceProfile`. An address is data in `ports/`.
- Different behaviour is a facet: a trait with one implementation per device and no default methods. A missing one fails the build.
- Facets are small, one per concern, and the choice is fixed when the service is built. A run-time choice is only for tools and the emulator host (Em, 2026-12-15).
- A device that lacks a required firmware address fails the build. An unknown device ID fails at start, in services and in tests (Em, 2026-12-15).
- Something a device cannot do is declared, and using it returns a named refusal.
- Every implementation is compiled on every build, so one host test covers them all.

**What a missing device part does.** A service or module that is asked for on a device it is not ready for must fail before it runs:

| Missing | Today | Goal |
| --- | --- | --- |
| the site of a hook | the service is not packed, unless the hook is `optional` | the same |
| the address of a firmware function | the build fails, unless the service declares the devices that have it (PR B); `machines` guards no call since step 3b | the same |
| the behaviour for the device | the build fails where there is a facet for each device; `sequencer` has one, and `machines` has one that it picks at run time | the build fails; `fx` gets a facet when a device needs one |
| the device itself, not in `[targets]` | the service is not built for it | the same, and a module that needs it is refused by name |

The rules that keep this so are checked by a tool: [architecture rules](../design/architecture-rules.md).

**Placement decides test selection** (Em, 2026-12-21: selection not too wide, convention over configuration). Files and folders are named after a concept or feature, and a test lies beside the feature it checks. What a test needs is worked out from where it lies and from the manifest of its service, not from a hand-kept record. Every PR lists the device tests the merge check picks; a test that loads nothing the PR changed is a fault in the inputs, and is fixed there and not skipped by hand. The selection rules themselves belong to the session that reworks the device tests ("Agent orchestration and implementation review").

**Facets and `packages/chain`** (Em asked, 2026-12-21). They meet and stay apart. The chain is data and one decision: where an effect may go on this device, and whether there is room. A facet does it: how the effect is attached there. The chain never calls a device, and a facet never decides. When a second way of attaching an effect is built (a track insert, or the Syntakt's second CPU), `fx` gets a facet for it, and a build check compares the two: a place in a device's chain table that no facet can serve fails the build. Not before, since the Digitakt II and Digitone II attach effects the same way today.

**Size on the device** (Em, 2026-12-21: do not bloat memory or the card). On 2026-12-21 the seven services of a Digitakt II hold about 323 KB of code and data and 149 KB of other memory. The restructured `fx`, `lfo` and `project` add 8 KB of code and data (2.5%), most of it in `fx`, and use slightly less other memory. From here on:

- every PR reports code, data and memory of each service it changes, against main;
- memory does not grow without Em's OK, and a service that grows by more than 1 KB of code says why;
- the steps that delete a second way of doing something (3b to 3e) are expected to give back what `fx` took. Their total is reported at the end of the phase.

**Code size.** `sequencer` builds one file per device. `fx` and `machines` build one for both DT2 and DN2 and choose at run time from generated tables, and `machines` builds a second one for the Syntakt [scouted]. That stays until a facet in one of them needs otherwise. Every PR reports its size.

### 4.8 Devices built differently

No new device is planned. The design should still make one possible without changing services and modules that only use shared concepts. **The rule: share the contract, not the architecture.**

- **Concepts are optional.** A service exists on a device only if the device has the concept.
- **Modules state what they need.** The packer and loader refuse a module the device cannot run, and name what is missing.
- **Containers stay out of contracts.** No module call mentions a kit, part or pattern. A module asks for a value on a track, and the store knows where it is kept.
- **Counts are data.** Track count, voices per track and LFOs per track.
- **What it belongs to is explicit.** A parameter belongs to a track, the whole device or the module. Offsets go to a track, and our code works out which voices that means. DN2 needs this already.
- **DSP code is per processor.** A module may carry one version for each, as `shot` does.
- **No code asks which device it is.** It asks what the device has.

**The Syntakt is the test we already have.** It has a second CPU in place of the SHARC, analog voices, no kit the user sees, and a thirteenth FX track that plays its Analog FX block (findings 143 and 196).

**What we may touch on the Syntakt** (Em, 2026-12-17 and 2026-12-21):

- **Digital tracks 1 to 8:** everything in this plan.
- **Analog tracks 9 to 12:** MIDI mapping and snapshot recall may set the stock parameters, only through the firmware's own setter, the same as a knob turn. The setter is described as limiting a value to the stock range (`ports/fw/param.toml`, `cf.param.fn.set_value`), but its Syntakt match is still marked open. It stays off until a second read of the bytes and an emulator run show the limit there.
- **Never:** offsets, so no morphing and no extra LFO on analog tracks; the FX track and the Analog FX block; the analog control frame; calibration; the FPGA; and any direct write. The firmware builds the analog control frame in the same interrupt that modulation would hook, so an offset is refused for any track that is not digital.
- The packer already refuses a module that names the FPGA and peer addresses (`[protect]` in `devices/syntakt.toml`). That stays.

This may widen later, one case at a time, when something is shown to be safe.

**Device facts: use what exists, add what is needed** (Em, 2026-12-21).

A device model would describe each device in one place: its tracks, its signal path, where a machine, filter or effect can go, and its modulation. The first version of this plan built all of it at once, mainly to remove numbers typed into service code, such as `TRACKS = 16`. There are only about three to five of those [scouted], and most of the other fields would have had no reader. So it grows from `packages/chain`, one reader at a time:

1. **Now:** `DeviceProfile` stays the source of the plain facts, and the fixed 16 tracks in `machines` (`paramapi.rs:15`) and `fx` (`fxsend/layout.rs:10`) read its track count. `fx` becomes the first user of the route decision in `packages/chain` (below).
2. **The signal path in the workbench** (side track S4): a picture of the device's signal path that shows where each loaded module sits. It is the first reader of the stages, and it needs no firmware change.
3. **Filters** (Phase 5): a filter stage, where a filter can go, and on which processor.

4. **The device model as a step of its own, after filters and snapshots** (Em, 2026-12-31). `packages/chain` becomes one part of a wider, pure
   model of the device. It starts with a design that Em sees first: what moves, what stays, what exists twice and goes. It grows in small steps,
   each with a reader:
   - Three things stay apart: *what the device is* (the model), *where it is in the firmware* (`ports/`, it changes with each OS version and
     refers to the model's names), *what is happening now* (the services). The model calls no firmware, so host and device use the same code.
   - Candidates: the names of the stock knobs and the stage each belongs to (made for snapshots), the filter's place, the facts of the
     sequencer (steps, tracks, pages), plain device facts that several places read.
   - The Workbench draws it (S4): the signal path, what of ours sits where, the knobs of a stage.
   - Services give decisions about the device to the model, as `fx` does with `Planner`, and keep the work on the firmware. Which decisions
     those are is found out in the design, for each service, with the lines that go away.

**What it can allow later,** each when something needs it:

- a per-track insert of our own effects: a new place, with the same decision. It needs a DSP hook on each device, and an effect may run once per track, so its cost is measured first. Not planned yet;
- a refusal in the packer that names what the device lacks, before anything is loaded;
- modulation facts, such as one value per track or per voice;
- a new device that is mostly a data file, and a made-up device to test shared code on.

The full design, with its Syntakt sketch and guard rails, is section 4.8 of this file at `2d11cd8c2f`. Two rules from it stay: every field has a reader when it ships, and the model describes only what is true with no module loaded. It holds no state and no addresses.

**The chain projects the firmware; what we own, we model** (Em, 2026-12-21). Elektron's signal path is fixed, and we cannot redesign it. The chain is our view of it: the stages in order, and the openings where something of ours can go. Three kinds of thing, kept apart:

| | Example | Where it lives |
| --- | --- | --- |
| Elektron's, fixed | the amp, the mixer | a stage in the chain: described, never changed |
| an opening | a machine takes over the voice, a filter takes over the filter stage, an effect joins at a send or the master | in the chain, on its stage: what may go there and at which anchor |
| ours, whole | machines, filters, effects, their knobs, pages and saved values | our own types with an owner and a lifecycle, designed as we like |

An opening is of one of two kinds. At a *join*, effects share a pool of slots and the planner chooses a route. At a *take-over*, one module at a time stands in for the stock stage, and the user chooses it from the firmware's list. Today's tables have only joins. The voice and the filter are take-overs: their stages and openings are added when filters are built (Phase 5), and the machines then use the same description. A module that is not loaded leaves the stock stage in place.

How our own buses, effects in series and rerouting could fit in later is agreed as a direction: [the signal path](../design/signal-path.md). The existing path is described first; then the room on each device is measured; rerouting is decided on those figures (Em, 2026-12-21).

The chain knows no module, and a module knows no stage by name: it says what it is (`machine`, `filter`, `effect`), and the chain says where that goes on this device.

**Added on 2026-12-26 (Em):**

- **Where the knobs of an opening appear is a fact of the device**, so it belongs beside the opening in the chain data. On the Digitakt II and Digitone II an effect on the master has its knobs under FUNC+MOD, one on a send under FUNC+FX, with the amount of each track under FX. `fx` has this in its code today (`page_plan.rs`). A change of route then has two results from one fact, the DSP schedule and the pages, each worked out by a pure function and neither stored. It moves with the first step of filters (Phase 5), the second reader.
- **A place in the sound path is a resource whose number the chain knows** (Em). There are two kinds of resource: a *place* (an effect on the master or on a send, later a filter on a track) and *room* (memory, parameter rows, sample clients, key bindings, processing time). A place gets its limit from the chain, so the pool, the refusal and the picture in the workbench come from one fact. Room has nothing to do with where sound flows and stays as it is. Today the numbers are written twice (`[limits] fx_slots`, `send_slots` and `[chain.slots]`): until the first step of filters, which removes one of them, a check compares them.
- **A third kind of opening, *balance*:** one control sets the level of several tracks at the same point, for example a crossfader between two groups of tracks. It is a parameter and a level per track, not code in each machine. Not planned; it is a test of the model.
- **The sequencer is part of the device model** (Em, 2026-12-27), in front of the chain: how many steps, tracks and pages a pattern has and what can be changed is described as device data. `sequencer` changes it, as `machines` and `fx` change the chain. Today these numbers are constants in the service's code.
- **Two kinds of path.** The chain is where sound flows. What starts a note or sets a value (sequencer, keys, MIDI, LFO, snapshot) is not in it: it asks for *start a note on a track* or *set a parameter*. The second has one owner with PR 3e. The first has none yet: the MIDI design (6b, 6c) gives it one before the service is built.

**Who owns what.** The same five questions apply to anything a module can place. Each has one owner.

1. **What is possible?** Device data. Fixed.
2. **What does the module accept?** The module's declaration.
3. **What did the user choose?** A saved setting, kept by the service that owns the concept.
4. **What is true right now?** That service's state.
5. **How is it done on this device?** The service's facet or table.

Combining 1 to 4 into an answer is a pure function. The service asks, then acts.

**The first case: an effect's route.** An effect runs on the master or on a send, and the user can switch it. Today the rules are spread across `fxsend/apply.rs`, `choices.rs`, `route.rs` and `routing.rs`, and a send that cannot be given is dropped in silence (3.4).

`packages/chain` already has the decision as a pure function, `Planner::place`. It takes what the effect allows, what the user saved and what is in use, and returns a route and a row, or a named refusal such as "no slot". It has nine host tests and no caller [checked].

- **`fx`** gets an `Effect` owner with one verb, `set_route`. It asks the planner, makes the change, saves the choice, and leaves nothing behind if a step fails.
- **The planner** is fixed first: `swap` does not check whether the new route has room [checked].
- **Identity stays with the service.** A service's registry says what a member is and which firmware number it has. The planner says where it can go. Nothing registers through the planner (Em, 2026-12-16).
- **The menu and the workbench** show the choices and call `set_route`. They decide nothing.

Switching reloads the module today. Whether it can be done without that is open, and does not affect the split.

### 4.9 The runtime boundary

- The core loads, unloads, schedules and stores. It does not know what a machine or an effect is. A parameter is an ID, a range and an owner.
- New shared mechanisms go in the system package, which loads from the card. So does new UI code (Em, 2026-12-18, [UI in the system package](ui-in-system-package.md)). Only the resident core and platform need a flash.
- Remove `link_drain`, `table_put` and `Payloads` in PR 3h. Keep `table_row` if a `ParameterStore` wants it. `legacy_state` goes once `machines` stops using it, and its flashed half waits for the Phase 5 flash.
- Finish removing machine and effect knowledge from the DSP loader through #1043, not in parallel with it.

**One settings interface** (Em, 2026-12-21). Today the path a caller takes decides where a setting is saved: a module writes to the project and the card, a service and the runtime write to the card, and no type names the scope. One owner, `Settings` in the system package, replaces the three.

```rust
enum Scope { Project, Device }

settings.get(owner, key)               // the value that applies: project, then device
settings.get_from(scope, owner, key)   // that scope only
settings.put(scope, owner, key, value)
settings.remove(scope, owner, key)
```

- It decides where a value goes. The project layer and the device record are behind it, and nothing else writes them.
- A project write with no project service returns a named refusal. The caller chooses what to do, so a scope never changes in silence.
- A module's `dk_settings_put` stays as it is for authors: it saves to the project and remembers the value on the card, so that a new project starts with the last used values. That is a named choice inside the interface, not a side effect.
- The number maps stay in device scope. An effect's route is saved per project (Em, 2026-12-23), with `Scope::Project` writes under the owner `~fx` (key `~fx/route/<module id>`; built: [digikit-project](../design/digikit-project.md) section 9, "Routes for each project"). The device key `fx/route/<id>` stays as the starting point: a project with no value of its own reads the device value, and the first change in a project writes that project only (the device value is no longer written); with no project to hold it, the device value is written. The send amounts are for each kit, not settings: they go into fx's record part of the `.dkp`, and `fx/send/<id>` is only a start value (Em, 2026-12-26). Design: [digikit-project](../design/digikit-project.md) section 9.
- `CoreApi` changes, so every service is rebuilt. The flashed runtime keeps storing the device record, so there is no flash.

### 4.10 The module contract

One coordinated break, in Phase 3, for the calls that load from the card. Each service and the system package takes its own version step, as [versioning by service](sdk-versioning-by-service.md) agreed. Calls that run in flashed code wait for the Phase 5 flash if their arguments or errors change. Probe 1 lists which call is which. The differences are in [finding 208](../findings/208-architecture-audit.md), section 9 [scouted].

- **Names:** `dk_<group>_<noun>_<verb>`. The group is the concept, not the file.
- **Opening a service:** `dk_x_open(ctx, &handle)` returns a status.
- **Errors:** 0 or a negative `DK_E_*`. The separate error lists are folded in. No more bare `-1`.
- **One meaning per status.** Each code is documented as worth retrying or final. "Not on this device" gets its own code instead of sharing one.
- **Callbacks:** `arg` first, then a typed event.
- **Pointers:** typed, not `const void *`.
- **Data is declared, behaviour is called.** About 14 of the 20 machine and effect calls become table fields [estimate].
- **Counts are derived.** Authors stop typing parameter and page rows. Measured DSP costs are still measured.
- **One module layout:** `src/module.c`, `src/<noun>.c`, `src/dsp/`, `tests/`. Tools move from `src/c/`.
- **`DK_ACTION_TRIGGER`** becomes `DK_ACTION_COMMAND`.

### 4.11 Naming

- A file is named after the noun it holds. Methods are verbs.
- No abbreviations that need explaining. `fxpage` becomes `effect_pages`, `fxsend` becomes `send_cells`, `paramapi` becomes `parameter_access`, `DKRT_MF_TAB` loses `MF`.
- No vague names: `info`, `modules`, `slots`, `rows`, `engine`, `glue`.
- One word per meaning, held in `docs/design/taxonomy.md`. The new words in 4.2 go there, not into a second glossary.
- Rename as part of a file's planned move, not on its own.

### 4.12 Patterns

**Use**

- **Declared contributions:** a module states what it adds and the host wires it up. Actions do this already.
- **Base value plus offset,** as in the [CLAP plugin standard](https://cleveraudio.org/1-feature-overview/_modulation/).
- **Ports and adapters:** logic behind traits with fakes. `sequencer` is the model.
- **Pure decisions:** what to do is a function with no effects, as `Planner` is. The owner carries it out.
- **Screens as model, view model and view (MVVM),** on the device and in the workbench: a service holds the state, a pure function makes what is shown, the screen draws it and passes on what the user did. Not MVC: the firmware owns the screen and the keys.
- **Pure decisions for screens** (Em, 2026-12-25): what should be visible is a pure function of the model, and one owner makes the screen match; the screen decides nothing. The model reads the firmware's state where the firmware owns it, and keeps no second copy. This is the idea of MVVM as a rule, not a framework. For effects: `packages/chain` decides the place, a page plan turns places into page lists, `ViewPages` puts them into the firmware's open views.
- **Capability checks before loading,** which the package graph does.
- **Typed IDs,** so a machine number cannot be passed as a filter number.

**Avoid**

- An event bus, run-time dependency injection, a generic registry or a base service class. Each adds memory or hides order, and none has a user.
- Our own copy of patterns, kits or sounds.
- A shared crate or a model with one user.

### 4.13 What enforces this

A rule nothing checks does not last. Each tool answers a different question, and each is already in the repository.

- **Rust:** private by default. The strongest check, at no cost.
- **`check:layers`:** what may depend on what. It gains a check for import loops inside a service.
- **`service-check`:** is the service declared properly? It gains: every resource has a pool or the manifest says there are none, and the file layout in 4.6.
- **ast-grep:** patterns that must not appear. It has `no-device-branch`. It gains, each with today's cases listed: calling module code directly, test-only methods in product code, `call_if_bound`, a facet method with a default body, a `cfg` on a device inside behaviour code, falling back to a default device, and statics in a pure library. `no-device-branch` extends to tests (agreed 2026-12-15 and 2026-12-16).
- **Contract tests,** which replace device tests wherever the behaviour is ours:
  - every service: after its modules unload, every pool is empty;
  - every `ParameterStore`: one suite, run against the fake, `machines` and `fx`;
  - every load: failing at each step in turn leaves the state as it was;
  - every kind of module: the [common module suite](common-module-suite.md).

**Adding a rule.** Only where the mistake has happened. Existing cases go in a list that can only shrink. A rule lands no later than the PR that fixes most of its cases.

### 4.14 Things easy to overlook

- **Missing modules.** Bindings, snapshots and modulation must survive an absent module and reconnect when it returns.
- **Interrupt time** is a resource. It needs a limit, as memory has.
- **Trust.** Modules are native code with no memory protection. Beyond the rules in 4.15, it is outside this plan.
- **Wrong machine after moving a card.** A project stores machine numbers, not IDs. Phase 7 adds a warning.
- **Outside authors.** `fadedlimes` and `tom` modules are in the tree and move with the break. #1058, an outside contribution in the same area, was closed on 2026-12-23 with an invitation to resubmit as smaller PRs, each starting with a design.

### 4.15 Prototype services

An author can already write a service, load it from the card and have a module depend on it [checked]. What is missing is a way to mark it as temporary: almost every module and service is already marked `experimental`, so that word says nothing.

A **prototype service** ships with the one module that needs it. There is no shared placeholder service, because everything would come to depend on it.

**The tools enforce these rules:**

- Only its own module can import it.
- It is never in a default set, and the workbench shows a warning.
- It declares its resources like any other service.
- It cannot take a hook that another service owns. A new firmware hook needs an entry in `ports/fw`, which is where we review it.
- No flashed or DSP code, and nothing on the Syntakt's analog side.
- Its saved data is kept under its own name, so removing it cannot damage a project.

**The way out:**

1. **Prototype.** The module and its service prove the idea. The module's calls sit in one small file.
2. **Review.** Decide who owns the concept, using the five questions in 4.8.
3. **Adopt.** It becomes a call on that service, or a service of its own.
4. **Switch.** The module changes that one file, and the prototype is deleted.

Each breaking SDK version forces a decision: adopt it, renew it or drop it.

**What this cannot prevent.** Modules are native code with no memory protection, so a bad prototype can still crash the device. Safe mode starts it without modules after repeated failed boots.

This is built when a contributor first needs one (side track, PR S3). Three provider places are left after `midi`, so few can be loaded at once.

## 5. Duplication: one home each

All [scouted] unless marked.

- **Parameter declarations** (machine, effect, settings fields, menu values, workbench settings). Home: the parameter table. Phase 3 for the first three. The rest follow when next changed.
- **Route names:** eight or more spellings. Home: `dkchain::Route`. Phase 3.
- **`copy_text`** (`fx/src/fxpage/record.rs:29`, `machines/src/registry.rs:67`): identical. Home: `services/rows`. PR 2a.
- **Sizing a module's declarations** (`fx/src/builder.rs`, `machines/src/build/collection_size.rs`): about 15 lines alike. Home: `services/rows`. PR 2a.
- **Glyph drawing glue** (`dks/src/glyph.rs` in both): about 40 lines alike. Home: `services/bitmap`. PR 2a.
- **Saving and loading the number map** (`machines`, `lfo`, #689's filters). Home: `dkrt_sdk::sticky`. Phase 5, with the third user.
- **The "needs no DSP" rule** (about four places) and the lists of module kinds in `module-path.ts`, `tools/generators/module/module-kind.ts` and the site. Home: the module types already declared in `sdk/decl`. PR 3d.
- **Saving a setting:** three paths, for modules, services and the runtime. Home: `Settings` in the system package. PR 2b.
- **Page canvas** (`runtime/platform/ui`, `machines`). Home: the design-system work, which moves the parameter page into the system package.
- **Device file readers.** Home: `packages/devices` for TypeScript, one Rust crate. Side track.
- **Kit and sound layouts in tests.** Home: helpers built from device data. Side track.
- **Upload protocol in Rust and TypeScript.** Noted, not planned. Merging it is a project of its own.

Looks like duplication but is not: the commit phases and DSP rows of `machines` and `fx`, which share an outline and nothing else; the guard counters; settings keys; the port file builder and reader.

## 6. How something new gets added

### 6.1 Firmware support

1. **Find it.** Use the `firmware-query` skill on DT2 1.17, DN2 1.12 and Syntakt 1.42.
2. **Record it** in `docs/findings/`. A second agent checks the bytes before it is marked [V].
3. **Declare it** once in `ports/fw/<concept>.toml`: a hash rule per device, its context, and which devices lack it.
4. **Generate** port files and bindings with `mise run patch:port` and `patchkit gen`.
5. **Name it** once in the service manifest.
6. **Wrap it** in a trait in the neutral crate, with a fake. The firmware side goes in `dks/src/firmware.rs`.
7. **Offer it** with one entry in `sdk/decl/imports/<service>.toml`. Headers, exports and docs are generated.
8. **Test it:** rules on the host, loading in assembly, and one device test for what only the firmware shows.

PR 3d removes what is left of the repeats in steps 3 and 5. Design, agreed: [how a service is wired to the firmware](../design/firmware-wiring.md). A missing value becomes a build failure unless it is declared optional. Today it arrives as 0. **Status:** the one list in `module.toml` (PR A) and the missing-address rule (PR B, `[[firmware]]` and `devices`) are built; the facet and the end of `call_if_bound` follow with 3b.

### 6.2 Locality targets

A change to one idea should touch one place, plus what is generated from it. These are the targets, against what [finding 208](../findings/208-architecture-audit.md) measured. "Places" are hand-edited ones.

- **A parameter:** 1 table row. Today 5 places.
- **An action or a preset:** 1 table row.
- **A module of an existing kind:** its own folder only, from `mise run module:new`.
- **A module kind:** 1 declaration, its service code, its DSP contract, a template and a fixture. Today that plus about 12 lists.
- **A firmware value for a service:** 3 places: the port declaration, the manifest, and the trait with its firmware side. Today up to 7.
- **An SDK call:** 2 places: its declaration and its implementation. Today up to 6.
- **A declaration that several services read:** at most 8 areas. The last one took about 35.
- **A fact about a device:** 1 line in its TOML.
- **A new service:** its own folder only.
- **A new resource:** 1 declaration in its service, and 1 line per device file if the number differs. Today about 9 files.
- **A new device:** a device file, a port file, and the facets the compiler asks for.

**Where we are** (Em's aim, 2026-12-28: no hotspots, related things together, no foot guns). Counted over the 95 merges of 2026-12-24 to 28, files changed by hand without docs: median 4 areas, upper quarter 10. Our own large ones were wide: #1577 34 areas, #1557 18, #1560 13; a contract that moves every module once explains the first, not the others. The files that most merges touch, and what ends it:

| File | Merges | Ended by |
| --- | --- | --- |
| `tools/nx/runtime-areas.json` | 16 of 95 | the folder decides which tests run |
| `packages/patchkit-contract/src/sdkgen.rs` | 13 | each contract has its own file and its own writer |
| `tools/device/dklog_kinds.py` | 13 | a log kind is declared once, readers are generated |
| `loader/tests/assembly_tests.rs` | 13 | each seam's test beside the seam |
| `packages/patchkit-module/src/dkm.rs` | 12 | resources, step 1 to 3, then a file per part of the header |
| `sdk/decl/version.toml` | 12 | a floor stands beside the thing that needs it |
| `packages/patchkit-gen/src/devgen.rs` | 9 | resources, step 1; a file per output |

Each milestone review counts this table again. A new feature that has to add a line to one of these files says so in its PR.

**Missing support fails early, in this order:** the build (a required address, limit or place that a device lacks), then the packer (a module whose targets name a device that lacks a service or resource it uses), then the refusal at load, by name. Never later, and never by doing nothing. `optional = true` is the only way to be absent on purpose, with the reason beside it; three hooks use it today.

**How they are checked.** Each phase ends by making the change its targets describe, in a throwaway branch, and counting the files. A miss is written down with its reason. The MIDI service is the first test (a new service), and Phase 5 the hardest: filters took 171 files in #689. Outside `machines`, the DSP hooks, the SDK declaration, the template and the module itself, the new filter work should touch no more than 10 hand-edited files.

## 7. Phases

### Where it stands (2026-12-29)

- **Done:** Phases 0 to 2, the shared settings interface (2b) included, except the rest of T3. Probe 3 and the reading half of probe 5. T1, T2, T5. Of Phase 3: 3a `fx`, 3f `lfo`, 3g `project`, the firmware half of 3d (#1466 one hook list, #1494 a missing address stops the build), the chain files and the stage profile, LFO destinations for machine knobs (#1489).
- **Merged since:** the Syntakt track limit (#1495, with finding 240); `sequencer` (3h, first half, #1500); [samples by concept](../design/samples-structure.md) (3h, second half, #1503; the inside of the pool follows #1347); steps 1 to 4 of 6 of 3b `machines` (#1505; the machine contract of step 4 moved to the parameter table).
- **3b `machines`:** done with the third PR (step 5) and, after runtime 0.21.0, page calls through the core (step 6). The second PR gave the type numbers and the voice rows their owners ([machines owners](../design/machines-owners.md), #1530).
- **3c, first part:** sample modules are counted in the shared limits (#1529).
- **Merged since then:** the third `machines` PR (#1543), page calls through the core (#1548), the service template and its generator (#1523). The [parameter table](../design/parameter-table.md) first PR (#1557: the tables, one reader, the checks of the packer); reading and setting any parameter, shared part (#1560); the crash report names the running module (#1552); the Syntakt kit loader (#1554) and the same rule for pasting (#1564); the send amounts of each kit in the project (#1575); the [parameter table](../design/parameter-table.md), second and third PR in one (#1577): the system reads a module's tables once, all modules are on tables, the builder calls are gone, and a service leaves with its last module.
- **Done since:** knob tables for every module (#1577); get, set, turn, find and info of every knob, with `machines` and `fx` as parameter stores (3e, [parameter access](../design/parameter-access.md)) and `shortcuts` on the service suite (#1600); shared resources, steps 1 and 2 (#1610); a knob name is unique in its module (#1613); one owner for leaving (#1614).
- **Left of Phase 3:** the rest of 3c (step 3 of the shared resources: key bindings, actions and track claims; the checks for failing loads); `project` and `machines` able to leave (4.5); the count of 6.2 and the review of the whole architecture.
- **Waiting on others:** Phase 5 filters.
- **`shortcuts` on the service suite** (#1600): the standard folders and the shared suite; its limits as ledger pools are left to 3c.
- **Agreed:** 3c (module limits) and the owners of `machines` (machines owners). Each comes with its own PR.
- **Not started:** the nine general tests of T3, Phases 4 to 7.
- **Parked by Em:** 3i [project start check](../design/project-start-check.md) (findings 229, 230).
- **Learned on the way:** run `test:integration` before a merge, since the merge check does not cover all of it; a pure move can re-key a test when the compiler emits other bytes; a folder is checked for import loops like a file.

**Follow-up (Em, 2026-12-22): the chain in a file of its own. Done (2026-12-23):** `ChainData::from_chain_toml` refuses a chain file without `[chain]`; the generated bindings kept their code. The `[chain]` tables move out of `devices/<stem>.toml` into `devices/<stem>-chain.toml`, as the keys and LEDs already have theirs (`-keys.toml`, `-leds.toml`). Readers: `ChainData::from_device_toml` in `packages/chain/src/load.rs` (then `from_chain_toml`), `packages/patchkit-gen/src/chaingen.rs` and the generated `ports/bindings/chain/*.rs`, and `modules/fx/digikit/freqshift/tests/freqshift_ref.py`. A pure move: the generated bindings stay byte-identical. It goes before the stage profile, which adds parts to these tables.

**Stage profile. Built (2026-12-23):** `[[chain.stage.part]]` rows in the two chain files, anchors in `ports/fw/dsp/stage.toml`, `dkprof::stage` and `wb profile report --stages PORT` ([stage-profile](../design/stage-profile.md)).

### Tests: fewer device runs, the same confidence (Em, 2026-12-21)

Device tests are selected by the built files they load, not by what they prove. PR 2a showed the waste: it moved one function, all 637 functions of `machines` stayed identical, and its device tests ran again.

**T1, the [standard service](../design/service-standard.md).** One layout, a template and a checker that agree with it, and one shared suite. A service writes four example modules; the suite reads the rest from the service. Services move to it with their restructure.

**T2, the same code gives the same file.** An object is laid out in an order that depends on its content and not on the names of its modules, so a move gives identical bytes and the existing cache skips its device tests. Shown on both `machines` objects of PR 2a: 723 and 711 pieces, all equal. It re-keys every device test once, so it merges when other sessions are not proving their work, or with a change that re-keys everything anyway. They are told first.

**T3, tests that borrow a real service.** Twelve effect tests load `machines` only as a sound source, and at least seven of them run with no sound at all. Nine general tests (project, transfer, upload faults, restart, memory audit and others) use a real service only as an example. They change to a small test module or to none, and check the same things as before. The tests of `sequencer` and `shortcuts` are left alone. Starts when the `lfo` lane is free.

**T5, [architecture rules that a tool checks](../design/architecture-rules.md).** Rust gets workspace lints, a list of banned calls and a few pattern rules; today's cases are listed and the lists only shrink. After the open restructure lanes.

**T4, select by the code a test runs.** The merge check already records it and skips nothing. It is switched on for services after the restructure, and only if the records show that it would never have skipped a test that failed.

### Phase 0: correct the documents (done 2026-12-21)

**Goal:** one agreed document and one set of words. 1 PR, docs only.

1. Agree this revision.
2. Add the new words in 4.2 to `docs/design/taxonomy.md`.
3. Fix `docs/ARCHITECTURE.md`: the ledger does refuse (`:181`), and a service may use another through its declared calls (`:227`).
4. Move the rules worth keeping from `service-shape.md` and `domain-model.md` into `docs/ARCHITECTURE.md` and `docs/ENGINEERING.md`, then delete both (section 11).
5. Correct the status of `signal-chain-model.md`, which still says this plan turns `packages/chain` into the device model, and the package list in `AGENTS.md`.

**Done when:** each concept has one definition and one owner.

### Phase 1: probes on paper and host

**Goal:** find out where the parameter model is wrong while that is cheap. Only findings and probe 2's host tests are kept. **Needs:** nothing.

**Probe 1, on paper: does the declaration fit real modules?**

- Rewrite `pluck`, `ascend`, `shot`, #689's resonator and an extra LFO in the new form. Show what each loses. If `shot` needs many exceptions, change the model.
- Settle ranges, callbacks, pages and per-device differences.
- For every SDK call that breaks the rules in 4.10, record its replacement and where it runs: flashed, system package or service.
- Feed `pluck`, `ascend` and `shot` through one path over fakes and compare the rows with today's, byte for byte. Words that hold host addresses are compared by what they point to.

**Probe 2, on the host: does `ParameterStore` hold up?**

- Write the trait, a fake store and the forwarding, with two stores and one consumer.
- Test every order: a store that is missing, a module unloading while an offset is held, a reload of the owning service, a reload of the consumer, and two stores with the same ID.
- Settle who owns the device's own parameters and how they are named.
- The tests become the first version of the contract suite in 4.13. They land with PR 3e.

**If one fails:** for 1, keep builder calls, but one shared family for every kind. For 2, `machines` and `fx` each offer the same calls themselves, and snapshots talk to both.

**Result: both hold, and Em approved the model (2026-12-21).** [Finding 226](../findings/226-parameter-declaration-probe.md): the tables give the same rows and DSP words as the builder calls on every device, checked on the host. Packed size changes by +50 bytes for `pluck`, -50 for `ascend` and -450 for `shot`. Two differences are accepted: the DN2 page tab of `pluck` becomes "PLK", and page callbacks take `arg` first. [Finding 227](../findings/227-parameter-store-probe.md): 19 host tests over every load order. Nothing ran on an emulator or device, and today's builder calls were copied by hand for the comparison, so PR 3d compares against the shipped modules. The prototypes stay in their lanes; the tests of probe 2 land with PR 3e.

Three more probes need the emulator. Each runs just before the phase that depends on it, and is described there.

### Phase 2: failures become visible

**Goal:** fixes worth having whatever Phase 1 shows. Runs alongside it.

**PR 2a, `fx` and `lfo`.** Can start now.

1. An FX send that cannot be given fails the load with a named reason, on both paths.
2. A taken-over LFO number is logged.
3. The three small duplicates in section 5 move to `rows` and `bitmap`.
4. The workbench takes its limit on providers from the generated value instead of its own 8 (3.5).

*Proof:* a host test per refusal and one for the workbench limit, then one device run for sends.

**The rest of section 3.4** is done with the restructure of each service, so that a file is opened once: `machines` in 3b, `sequencer` in 3h, the dropped shortcut call with the shared binding list, and the generated lists in 3d.

**PR 2b, one settings interface.** After page-scopes. Before the shared binding list, its first new user. Split in two: 2b-1 is the package side (built; no version of its own; no service and no `SVC_ABI` change), 2b-2 is the services and `CoreApi` (built).

1. Add `Settings` with `Scope` (4.9) over the project layer and the device record. *2b-1 built:* `Scope`, `Owner` (module, service, bindings) and a typed `Refusal` in `dkrt-abi`; `Settings` in `package/settings.rs` over two ports, the overlay's `Provider` and the resident record (only `package::settings` can make that wrapper, and the table's settings slots ask for it). Two statuses: `E_SET_NO_PROJECT` (a project write with no project; it never falls back to the device) and `E_SET_SCOPE`.
2. Move the module calls, the services and the runtime's own keys to it. What each saves, and where, stays the same. *2b-1 built:* the module calls (`dk_settings_get`, `put_with_card_copy`, `remove_with_card_copy`), the workbench edits, the `CoreApi` settings calls and the capacity read. Host tests recorded the record bytes, the layer calls and the save timing of each caller first and pass unchanged. *2b-2 built:* `CoreApi` has `settings_get`, `settings_get_from` and `settings_put`, each with an `Owner`, each write with a `Scope`, and answers with a `SettingsReply` (the status word; `Refusal` is decoded only where the reason is read); no `CoreApi` remove until a service needs one; nothing else in a service or the package writes. A service is `<name>.<key>` in device scope (`lfo.shapes`, `machines.types`; no key has a `/`). The reserved owners `~fx` (device `fx/`, project `~fx/`) and `~b` have both scopes and keys with `/`. `fx`, `lfo` and `machines` save in device scope, the same bytes at the same times (recorded first); a refused save of the send amounts is now logged. `SVC_ABI` moves, so every `.dks` is rebuilt; no import of a module changed, so the runtime version stays.
3. Remove the paths it replaces from `CoreApi`. *2b-2 built.* The send amounts per kit are built (fx's record part, [digikit-project](../design/digikit-project.md) section 9). An effect's route is saved per project (`~fx`, built). Next user: the shared binding list.

*Open in 2b-1:* the resident table has no remove that leaves the project layer alone (`module_remove` also removes the project's key), so `Settings::remove` in the device scope answers `E_SET_SCOPE` for every owner until the Phase 5 flash, and the device port has no remove. The bindings' keys are `~b/<key>`; since 2b-2 the key may hold `/`.

*Proof:* host tests that record where each caller saves today, then pass unchanged, and tests for each scope with and without a project. One device run that saves, switches project and reloads.

**Done when:** section 3.4 is empty, except for any exception written down.

### Phase 3: one parameter model

**Goal:** one way to declare a sound unit and its parameters, and one way to reach them. **Needs:** 3a, 3f and 3g need nothing. 3b and 3h need #1220 merged, and 3c to 3e follow them.

**How it is done.** Each PR starts with a design that Em agrees to: the owners and their verbs, the files before and after, what moves, what is new, what is deleted and how it is tested. No code changes before that.

**Reviews at milestones** (Em, 2026-12-21). An agent that did not write the code reviews it, with a brief that names what must not change:

1. each service when it is built, old against new side by side, before it joins a device run;
2. the services of a milestone together, before the shared device run: do they follow the designs and the standard layout, do they fit each other, is anything now done twice;
3. the final difference before each PR is opened.

A finding is fixed, or listed in the PR with the reason. A fix that changes behaviour is reviewed again.

**How it is measured.** Every PR reports these for the services it touches. Counts from [finding 208](../findings/208-architecture-audit.md), except where noted.

- modules in one import loop: `fx` 8 of 12, `lfo` 8 of 9, `machines` 6 of 28, `samples` 4 of 11. Target: none.
- state changed by free functions, and test-only methods on an owner. Target: none.
- functions with eight or more arguments: 17. Target: none in a service.
- the packed size, within the budget in section 8.

**The order.** What needs nothing goes first and side by side, each in its own lane: 3a (`fx`), 3f (`lfo`) and 3g (`project`). They share one device run at the end, on the three together. While they are built, the designs of 3b and 3h are prepared. 3b (`machines`) and 3h (`samples`, `sequencer`) follow as #1220 and mantra-freeze merge. Then the shared interfaces: 3c, 3d and 3e.

**PR 3a, `fx` by concept**

1. Pure moves first, in their own commits: `effect`, `effect_pages`, `send_cells`, `routing`, `effect_rows`. Tables read by assembly do not move.
2. An `Effect` owner over the existing tables, with `set_route` as its one way to change a route, using `Planner` (4.8). Popups split from routing. `Planner::swap` first learns to check that the new route has room.
3. `Route` takes one spelling inside `fx`. The SDK names wait for 3d.
4. The fixed 16 tracks in `fxsend/layout.rs` reads the device profile.
5. The scope of each step is in [FX host model](../design/fx-host-model.md) section 9, agreed on 2026-12-16. Steps that need the parameter table wait for 3d.

*Proof:* moved-lines check for the moves, host tests over every route case, one device run for routes.

**PR 3b, `machines` by concept.** Pure moves first, then the fixes, in their own commits.

Design, agreed 2026-12-24: [machines by concept](../design/machines-structure.md). Six steps in three PRs. **Built:** 1 generated hook list, 2 no import loops and test-only methods behind a feature, 3 folders by concept, 4 the standard suite (the contract every machine module runs moved to the parameter table), the owners `TypeNumbers` and `Voices` (#1530), 5 both ways to the page's machine type behind one facet and no silent skip of a missing address (no file per device, no third build; design section 4), 6 page calls through the core, so that one place checks that the module is still loaded and names it as the running module (decision 21: yes; design section 4.1). The track limit became a fix of its own (#1495).

*Proof:* identical built files for steps 1 to 3, tests only for step 4, a host test for each fix, one device run for 5 covering clicks and pages, one for 6.

**PR 3c, shared limits in the ledger**

Design agreed with Em on 2026-12-25: module limits (`docs/design/module-limits.md`, not on main yet). The ledger takes a limit that all modules share, that is a plain count and that the module's file states. Track claims in `sequencer` and the 16 sample entries of each module stay with their owners.

1. Declare pools for sample clients in `samples`, then for key bindings and actions in `shortcuts` (after that service's open PRs). The packer states what a module takes.
2. Add the checks in 4.13 for pools and for a load that fails at each step. Fix what that test finds.
3. Take over the open capacity work in [extensibility](extensibility.md) Phase 3: what the menu and the workbench show.

*Proof:* host tests and an assembly test that loads, refuses and unloads. One device run for load, unload and reload.

**PR 3d, the parameter table and the SDK break**

1. Move the reader of module tables out of `shortcuts` into a shared library. Add the machine, effect, parameter and page tables, their exports and their packer checks.
2. `machines` and `fx` build rows from it. Both old builders are deleted. Each row's LFO setting comes from the declaration, on every device.
3. Apply 4.10 and the one spelling of route names in the same break.
4. Move all 8 modules that declare parameters, about 20 fixtures and the templates.
5. Derive the lists of module kinds and the "needs no DSP" rule from the module types in `sdk/decl`, and name firmware values once per service.
6. Fail the build when a required value is missing on a device. This is step 9 of [one-to-one declarations](one-to-one-declarations.md), already decided. Do it once, with its owner.

The header moves in [the SDK surface plan](sdk-surface-selection.md) (steps 2 and 3) touch the same files. They go first or are folded in.

*Proof:* rows identical, the [common module suite](common-module-suite.md), whose steps 0 to 4 land before this PR under their own plan, one device run for knobs, kits, p-locks and routes.

**Probe 3, on the emulator: can we set a value with no page open?** Before 3e.

**Result (2026-12-24, [finding 238](../findings/238-set-value-without-page.md), [D]): yes**, on DT2, DN2 and the Syntakt's digital tracks: no page needed, also for a track that is not shown and with the sequencer running; the setter limits a value to the row's range on every device. What 3e must do itself: refuse while a mode key (TRK, FUNC, PAGE) is held (the setter does not), and ask for a redraw when the page is open. Still open: kit save and reload, the value in the DSP frame, a trig held on the Syntakt, and a race with the page's own drawing.

- Call the stock setter without its p-lock step, with the page closed, another track selected, a trig held and the sequencer running.
- Run `shot`'s sample picker on it, including its refusal while a key is held.
- Record whether it limits the value on each device. On the Syntakt this decides the analog rule in 4.8.
- If it fails, parameters can be listed and read. MIDI and snapshots need a new design.

**Gap for 3b (found 2026-12-23), closed:** `services/machines/tests/voice/voice-path.device.test.ts` runs on every device and asserts the pitch and level of a machine of ours in the PCM, the Digitone II included.

**PR 3e, list, get and set**

1. Add the `ParameterStore` part and the directory of parameters in the system package (4.4), without offsets.
2. `machines` and `fx` implement it and pass the contract suite.
3. Remove value actions. A parameter replaces them.
4. Done: `shot`'s sample picker takes the shown value from its click and sets with `turn`, the `native-page` fixture reads with `get`, and `dk_machine_param_get` and `_set` are gone (machines 0.15.0).
5. Show parameters in the workbench.
6. Callbacks the firmware makes without an object (`Describe::describe`, the route names of `fx`) get the service's owner from the runtime, so no service keeps state in a static cell that an explicit `clear()` empties (today's pattern in `fx`, `sequencer` and `machines`). An interface change for every service (Em, 2026-12-22).

*Proof:* the contract suite, an assembly test with real files, one device run setting a value with its page closed.

**PR 3f, `lfo` by concept.** Pure moves, then the loop.

1. The constants in `records.rs` that five files import get a home of their own. Drawing (`graph.rs`) is split from storage.
2. An error after publishing leaves nothing behind.

*Proof:* moved-lines check and host tests. No device run unless the second step needs one.

**PR 3i, finish half-done project work at the start.** *Parked by Em on 2026-12-21 until 3g is merged; see the status of the [design](../design/project-start-check.md).* The tests of 3g found that a power cut just after a clear, a rename, a paste or a save into a used slot leaves digikit's data wrong or missing, because the work to do is only in memory and a start looks at the current project alone. A start should compare every slot with our files and finish what is missing. It changes behaviour, so it has its own design first, and it needs one fact: how the firmware stamps a cleared slot.

**PR 3g, `project` by concept.** One root in place of `Project<H>` and `ProjectService`, the names "engine" and `BoundProject` go, and the list for the Project Manager is separated from saving. Each piece of work is safe to repeat.

*Proof:* host tests that record today's behaviour first, then one device run that saves, loads and switches a project. Saved files stay the same byte for byte.

**PR 3h, `samples` and `sequencer` by concept.** *Status: `sequencer` is built ([design](../design/sequencer-structure.md)), and `samples` is built ([design](../design/samples-structure.md)).*

1. `samples`: streaming, the pool table and peak windows each get an owner. One request type replaces the lists of up to 13 arguments. *Done (2026-12-25) but for the inside of the pool, which follows #1347.*
2. `sequencer`: skipping trigs and shaping trigs are two owners. A port with no pass counter is refused by the build (#1494), so no refusal at run time is needed.
3. The unused core methods go (4.9).

**Read on 2026-12-24 [D], for the design to come:**

- `samples`: the design for loading in the background (#1347, agreed by Em on 2026-12-21, not merged) already gives the pool its one owner, `Entries`. 3h does not design a second one: that part follows #1347. What is left for 3h is the rest: four import loops, `PeakWindows::window` with 12 arguments, calls that do nothing without a word when the pool adapter is missing, test-only methods, and three limits outside the ledger (3c). #1356 (a contributor's fix of clearing the DT2 pool) edits the same files and goes first or is taken over.
- `sequencer`: design agreed with Em on 2026-12-24, [sequencer by concept](../design/sequencer-structure.md). Four global tables get one object, skipping and shaping get an owner each. A missing pass counter would read as pass 0, but every device has it today. No other session restructures it.
- `shortcuts` moves to the standard service suite and the generated hook list here too, after the three service PRs of the [shortcuts](shortcuts.md) plan (service move, stock lookup and confirm, saving) have merged (agreed with its session, 2026-12-24). Nobody else edits `services/shortcuts` until then.
- Neither uses the standard service suite yet. Three core methods have no caller: `link_drain`, `table_put` and `Payloads`.

*Proof:* host tests, one device run.

**Done when:** an author learns one table, any parameter can be listed, read and set, and the targets in 6.2 for parameters are met.

**The end of Phase 3: count, then review** (Em, 2026-12-26)

Before the first feature, on a throwaway branch: add a parameter to a machine and to an effect, a module, a firmware value for a service, an SDK call and a service, and count the hand-edited places against the targets in 6.2. No phase has done this so far. A miss is fixed or written down with its reason. Then one review of the whole architecture against sections 1 and 4.

### Features: after Phase 3

**The goal of this plan is the architecture, not the features** (Em, 2026-12-25). Phase 3 is finished first: `machines` and `samples`, the parameter table, one way to read and set any parameter (3e), every shared limit in the ledger (3c), and the service template (S8). Nothing of Phases 4 to 6 is pulled forward, even where it could be built without them.

Each feature after that is a test of the architecture. It is chosen for what it proves, not for what it adds, and in this order (the phase numbers are kept, because other documents use them):

| Order | Feature | What it proves |
| --- | --- | --- |
| 1 | the MIDI service (6c, with 6b) and a module that manages the mappings | a new service comes from the template and its own folder, using only what others offer; a key and a CC reach a target the same way |
| 2 | filters (Phase 5), rebuilt from the parts of #689 that hold | a new kind of module fits in without a special case in `machines` |
| 3 | snapshots (6a) | a module reads and changes parameters of others without knowing them |

**How each is judged:** by the targets in 6.2, counted in the PR: how many files outside its own folder had to change by hand, and why. A miss stops the next feature until the architecture is fixed or the target is changed with a reason. When the first two meet their targets, the architecture has done its job, and the rest is optional.

**Each starts with its probe and a design for Em.** MIDI: the emulator half of probe 5, since it hooks stock code in a task that the installer cannot pause.

### After the architecture review (Em, 2026-12-29)

Two reviews ([structure](../design/architecture-review-structure.md), [layers](../design/architecture-review-layers.md)): the architecture carries MIDI. The rest of the plan, in this order:

1. **A new SDK call is edited in two places,** not six; no shared line in the order list and the version. `callback_order` is explained in the service template.
2. **MIDI** (6b, 6c).
3. **Snapshots store like every module:** as settings at the project scope (Em, 2026-12-30: a project names its modules, and each module keeps its settings in the project). So a second record part is not needed for them, nor for MIDI mappings of one project; the part of `fx` stays the only one. What has to be watched is the room: a value has at most 1,024 bytes, a project file 16 KB for all modules, and `fx` can take up to 11.6 KB of it. A snapshot is therefore stored compactly.
4. **Filters** (Em, 2026-12-30): the support is written new, nothing of the structure of #689 is kept. The resonant filter bank of #689 is the first filter, rewritten on the new design: a filter with a sound of its own is the test that the design carries. **With it:** one table of module kinds (a new kind takes about 16 files today, 10 is the target), and one common test for every packed module.
5. **Later, one flash:** firmware addresses for code of the package, then `core/ui`, fast USB, card writing and the file routes, and the ColdFire side of the Syntakt's peer audio go to the card. It also ends the flash for a version number. Targets: DT2 160 KB, DN2 185 KB, Syntakt 146 KB flashed. **With the same flash: the package finds the functions of the flashed part by name** (Em, 2026-12-29), as modules do, no longer by their place in a table: the flashed part offers a short hash and an address for each function (about 4 bytes each, 200 bytes for the 48 of today), the package looks them up once at its start, and a missing one is refused with its name. Today a function that is added in `LinkRows.optional` moves all that follow, and an older package on a newer core would call the wrong one; until the flash a check refuses each change of that list without a new `RESIDENT_MAJOR`.

**After MIDI, a small job of its own: a loop crossfade in SHOT** ([#1511](https://github.com/ElekLabs/digikit/issues/1511); Em, 2026-12-29). XFD on knob C, only for the two loop modes, 0 (as today, bit for bit) to 127 (half of the loop). The fade takes the material just outside the loop, before START forward and after END in reverse, so the loop keeps its length and its time. Where there is none (the whole sample loops) there is no fade; the variant that makes later rounds shorter is not wanted. To find out first: room for one more value per track on DT2, where a sixth word takes the place of the machine's level. Proof: the plots of the playback modes, jumps at the wrap, peer and SHARC alike.

**Cut:** track claims as a resource (the service names the holder already); `machines` able to leave (it needs more flashed code); a module that depends on a contract instead of a service (no user). Of step 3 of the shared resources only the MIDI mappings remain, as the test of 6.2. Of "`project` can leave" only the need that the packer derives remains.

### Phase 4: an extra LFO as a module

**Dropped** (Em, 2026-12-30). The LFOs of the firmware reach the knobs of modules since #1489, which was the reason for this phase. What is lost is a fourth LFO per track and a depth scaled to the knob; both can come back later as a module of their own. The text below stays for that case. Morphing between snapshots needed the offsets of this phase, so it is out as well; recall does not need them.

**Goal:** modulation from a module, with no flash. **Needs:** Phase 3 and probe 4. **Order:** after the MIDI service and the filters, as an alternative to snapshots (see "Features: after Phase 3").

Finding 200 recommends against our own LFO, because the stock one can reach module knobs once they are listed as destinations. They are since #1489, so this phase is worth less than before: an extra LFO is for more than three per track, and for a depth scaled to the knob.

**Probe 4, on the emulator: can we modulate safely?**

- First measure the stock handler's cost on each device, in instructions per block. Em's limit is set against what is left.
- Hook the points listed in the appendix. Offset one parameter on one track on DT2 and DN2, then on one digital track of the Syntakt.
- On the Syntakt, check that the analog control frame is the same with and without the offset.
- On DN2, write the offset to every voice that belongs to the track.
- Check that the DSP value moves, the saved value does not, and unloading restores stock behaviour.
- Measure the interrupt cost for 1, 4 and 16 tracks, and confirm that `machines` owns the offsets and the hook.
- If it fails, this phase and morphing wait. Nothing else depends on it.

**One PR**

1. Add offsets to the store in `machines`: written by tasks, read in the interrupt, with a limit on how many.
2. Model the LFO in `lfo`: waveform, rate, depth, phase, sync and destination. Depth is scaled to the range the destination declares, so a full-depth LFO sweeps a knob of 0 to 15 evenly; the stock LFO adds raw units and only clips (Em, 2026-12-24).
3. A module declares one as data. Its rate and depth are ordinary parameters, so `lfo` is their `ParameterStore`.
4. Give it a page in the module's own view. The stock LFO page comes later, if wanted.
5. Save its settings per project, by permanent ID. They do not follow a change of sound or kit, and cannot be p-locked.
6. Ship `lfo4`, a template and a fixture.

**To decide in the PR:** tempo sync, retrigger on notes, and whether an LFO can target another LFO.

*Proof:* host tests for the maths, device runs on DT2 and DN2. **Done when:** it loads, modulates and unloads, and saved sounds are unchanged. Syntakt probably refuses, for lack of interrupt time. If it fits, it covers the digital tracks only.

### Phase 5: filters, with the one flash

**Goal:** prove the parameter model with a third kind. **Needs:** Phase 3 and #1043, whose own review asked for design changes first.

**Before any code, a design for Em** that shows, with the real code of that day: the shared crate split out of `machines` (4.6, "When a facet moves out"), what `Planner` and `Wish` need so that a filter can be placed (they know effects and routes today), and each device's install step.

**What we build.** Filters as a kind of module, with the resonant filter bank of #689 as the first and room for others.

**What #689 gives us.** It cannot be rebased: on 2026-12-21 it is 4,813 commits behind, conflicts in 115 files, and 72 of the files it changes are gone from `main`. It is rebuilt on today's structure instead, from its parts that still hold. A resonator filter loaded, appeared in the stock chooser, drew its curve and processed audio on both emulators. Em recalls it working on hardware too, on DT2 or DN2. Take its findings, hook sites, DSP contract, graph and tests. Do not take its service, packer or loader code, which predate today's structure. Close it when this phase starts.

**One PR,** because the flashed and loaded halves cannot be tested apart

1. *Flashed:* three DSP hooks per device and two fill slots. Stock filters are unchanged when nothing is loaded.
2. *Flashed, if wanted:* more machine voice rows.
3. *Flashed:* the SDK calls in flashed code that break 4.10, and the flashed half of `legacy_state`, once `machines` no longer calls it.
4. *Loaded:* hooks for the list, type lookup, name, graph and sound load, and the knob lookup.
5. The chain gets the filter stage with its take-over opening, for the Digitakt II and Digitone II; a filter module names no stage. Use the parameter table, `rows` and `sticky`. Saving and loading the number map moves into `sticky` here. Add the device facts a filter needs (4.8).
6. Save the choice in digikit project data, with a stock filter in the Sound. Stock firmware resets unknown types (finding 148).
7. Refresh the stock chooser when a filter loads or unloads.

**Watch:** #689 stalled because the patched filter code fell out of the emulator's fast path. Measure that first. Check flash space too: Syntakt had 52,768 bytes free in finding 184.

*Proof:* DSP rig tests, one device run each on DT2 and DN2, and Em approves the sound. **Done when:** it works, unloading falls back to the named stock filter, and it meets the filter target in 6.2. Syntakt is not included.

### Phase 6: performance

**Goal:** play parameters from MIDI and snapshots. **Needs:** PR 3e, except 6b, which needs 3d. Morphing needs the offsets of Phase 4, so it comes only if that phase is built; recall does not need it.

**PR 6a, snapshots module**

1. A snapshot is a list of parameter IDs and values, saved per project.
2. Recall sets base values. Morph uses offsets, so letting go returns to the user's sound.
3. FX parameters recall but do not morph at first. Choices switch halfway.
4. A missing module's values are kept and shown as missing.
5. On the Syntakt's analog tracks, recall only, within 4.8.

**How stock MIDI works** (finding 200, read from the code and not run). Each parameter has a fixed CC and NRPN number. The firmware builds the map when it boots, and no way for a user to remap it was found. A CC on a track's channel is looked up by machine type, and the result goes through the same setter as a knob turn. Our machine types are above the stock range, so the lookup finds nothing and our machines ignore MIDI. Our effects were not traced.

So there are two steps. The first makes module knobs respond like stock ones. The second adds what stock MIDI cannot do.

**Probe 5, on the emulator: can we answer the stock lookup, and can we hook the handler?**

- **Read so far (2026-12-24, [finding 239](../findings/239-midi-cc-nrpn-lookup.md), [D], nothing run):** row data alone is not enough, because the stock lookup is built from the stock rows only. A hook at the entry of the two lookup functions is, on every device. DT2 rows already carry the right numbers; on DN2 and the Syntakt all knobs of a machine carry one number, so 6b must also give each its own. On the Syntakt the hook tests for our machine type and a digital track before it reads anything, and passes everything else to stock.
- Both run in a task above the UI that the installer cannot pause (findings 184 and 196). Today's rules for safe patching do not cover it.
- *The lookup first,* because it is the smaller change: two functions that turn a CC or NRPN number into a parameter (DT2 `0x400dab9e` and `0x400dac80`; DN2 and the Syntakt have their own). Answer for our machine types from a table that is published last and never locked. Try it under heavy MIDI and during a reload.
- Check that the stock setter accepts the result: it also tests which page owns the parameter.
- Trace the same path for effects.
- *Then the CC handler,* which may block partway through. Find a safe way to install and remove a hook there, and pass each CC to the UI task through a queue.
- If the lookup fails, PR 6b waits. If the handler fails, 6c waits. Snapshots need neither.

**PR 6b, module knobs on stock MIDI**

1. Answer the lookup for our machines: a knob takes the CC and NRPN numbers of the stock machine knob in its position. The module declares nothing. Effects too, if the probe finds the same path.
2. It lives in `machines`, so it works without the `midi` service. Changing a number is a mapping, and belongs to `midi` (6c).
3. Stock parameters keep their stock numbers. On the Syntakt this covers the digital tracks only, and the analog tracks keep their stock MIDI untouched.

*Needs:* PR 3d, not 3e.

**PR 6c, the MIDI service**

1. Hook the firmware's CC handler the way probe 5 found. USB and DIN both pass through it.
2. Add `midi`, a small service that reads the bindings of its own kinds (4.4). A note or a CC can fire an action, and a CC or an NRPN can set a parameter. One CC can control several, and it can use a channel no track uses.
3. The directory and the binding list are there already, and `dk_module_key_bindings` was replaced then, after the page scopes merged: they come with the shortcuts manager ([shortcuts](shortcuts.md) section 9), their first user.
4. Save a mapping in the project, with the option to use it for all projects.
5. Add learn mode, and remapping of a knob's stock number. A message the user has mapped is not also handled by the firmware. Clashes with stock numbers are shown.
6. **Where a mapping is saved** (Em, 2026-12-28): the user chooses. The device is the default; a mapping can be put in the project instead. It is then saved when the project is saved, and needs the `project` service, which the choice brings with it; without it the choice PROJECT is not offered. Both are read as layers, as the shortcut manager does (#1562): a project's mapping wins over the device's for the same message, and removing it shows the device's again.
7. **Stock knobs first:** `dk_param_*` covers the knobs of modules only. Mapping the cutoff needs the stock parameters behind the same calls and the same gate; a design of its own, before this PR.
8. **Trying it on the emulator** (Em asked, 2026-12-28). The emulator takes CC, NRPN and raw MIDI today (`midi.cc`, `midi.nrpn`, `midi.in`, `midi.usb.in`), but only from code. The workbench gets a MIDI input for the emulator, as part of this PR's own tools: a small sender (CC or NRPN, channel, value slider) and a choice of a real MIDI port, forwarded to the emulated device (the desktop app has `midir` already). Tests: learn, matching, layers and clashes on the host; one device test that learns a CC through the real path, sends it again and reads the knob, then saves, restarts and reads it once more.
9. **Learn** (Em, 2026-12-29). LEARN on; the user moves freely between tracks, pages and machines; the knob turned on the device is the target, and its old value is put back; the next CC or NRPN that comes in is the source. It then waits for the next knob; NO ends it. A mapping belongs to that knob of that machine on that track ("the selected track" can be a choice later). If the message already moves something, the user is told, and the mapping wins.
10. **It behaves as stock MIDI does** (Em, 2026-12-29): a value lands also while a key is held, live recording locks the step, nothing is sent back out. A bound between two knobs is not kept for a received value (it cost about 900 bytes); SHOT itself plays the piece in between when END is before START (Em, 2026-12-29). Mappings of a module that is not loaded are kept and do nothing. At most 64 on a device, then NOT SAVED: FULL.
11. **A screen for the mappings on the device** (Em, 2026-12-29), built from the components of our design system: a list, change, delete, and a name the user can give. Text entry is OUR component: its behaviour is there (`TextField` in `packages/dkcontrols`), its drawing, pixel for pixel like the stock name editor, is still to be made. The firmware's own editor (`dk_ui_text_input`) is not used here: it does not say when it is cancelled, a name cannot be cleared in it, and it stays open when its module goes.
12. **The same in the workbench** (Em, 2026-12-29): browse, change, rename and delete the mappings, CC and NRPN, as the shortcut manager's page does for keys. One owner of the rules (what is valid, what clashes) for both.
13. **The service follows the service template,** its layout, the standard suite and the contract cases; what mappings and key shortcuts have in common (the list, layers, saving, clashes) is one part with one contract test, not two copies. The screens go to Em before they are built.
14. **Two sister screens, one set of targets** (Em, 2026-12-29; replaces the idea of one list and one screen). MIDI MAPPINGS (CC, NRPN, notes, to knobs and actions, with learn) is a module that needs `midi`. The shortcut manager (keys to actions) stays as it is and needs `shortcuts`; it gets the same look later. Each service keeps its own small list; the core holds no list for MIDI. Common are the targets (a module declares its knobs and actions once), the components of the screens, their keys and their words. A key does not move a knob for now. A CC fires an action when its value goes from below 64 to 64 or above, a note when it starts. Why: the uses differ, the data differ, and who uses only keys does not load MIDI.
15. **The look is chosen** (Em, 2026-12-29): a calm list grouped by track in which the selected row opens up, key chords as key caps, one mapping as a big dial with its range as an arc and four encoder cells, learn in the header line of the page in use, actions (learn again, rename, delete) in the side panel. Every fact once on a screen. The stories of the prototype are the reference for the build.
16. **The light of NO, small** (Em, 2026-12-29). While learn is on, NO is lit with the timed light of the firmware (`led_pulse`), called from the card by the part that owns learn, only while no other view is on top, and it goes out by itself. No flash. The general pattern ([commands of a view](../design/view-commands.md)) waits for a second user and for `core/ui` on the card: it costs about 900 flashed bytes.
17. **A budget** (Em, 2026-12-30). Always loaded: at most 1 KB for all of MIDI. On demand: about 10 KB for the service with learn, of which about 3.5 KB is what every service carries, 6 KB its own code and 1 KB the table of 64. (The first figure of 4 KB did not know that an empty service takes 7 KB; that is being cut for all services.) The screens are measured against today's shortcut manager. Each step measures after its first part, not at its end.
18. **Reviews** (Em, 2026-12-29). Every PR has one review by someone who wrote none of it; every milestone has one more, which reads the design first and then the code as a whole. Both look for: correctness and bugs; code quality and smells (duplicates, long functions, flags that repair another place, dead code); separation of concerns, one owner per state; foot guns for users, authors and us; names and places of files and folders; tests at the right level, and promises without a test; size and cost at rest. Milestones: (a) the groundwork of the seam, before the service is written; (b) the service with CC to knobs; (c) learn and the screens, on the device and in the workbench; (d) the whole of MIDI against the count of 6.2, as the test of the architecture. What a milestone finds is put right before the next step begins, or stands in the plan with a reason.

**Three layers, each with an entry question** (Em, 2026-12-29: the idea of the project). (1) Flashed: only what must work without the card or must repair it: protection from boot loops, loading and unloading, crash handling, Transfer. The size of the firmware file is the hard limit, above all on the Syntakt. (2) System package, always loaded: only what mostly everything shares. (3) Modules and their services: what a user chooses to load, and nothing else. A small footprint is also a small blast radius. Drift since the split of 2026-11-22: planned about 108 KB flashed and 167 KB package; on 2026-12-29 the runtime object is 146 KB and `core/ui` 28 KB of code and data, and the package 530 KB plus 220 KB of cleared memory. The measures differ a little; the direction does not.

**The architecture review also asks: what must be always loaded, and why?** (Em, 2026-12-29.) The system package is about 530 KB of code and data and about 220 KB of cleared memory, measured on main that day from the object. It has a block of its own, apart from the 2 MiB for modules. By part, roughly: loader 150 KB (84 KB of it one buffer), lifecycle 95 KB, file jobs 55 KB (48 KB one buffer), menu and MODULES list at least 40 KB, scan of the card 21 KB, key bindings, lists and focus at least 35 KB. The review gives a table: part, code, data and buffer, who needs it and when (start, safe mode, while a menu is open, while a file is read, always), and whether it can be claimed only while it is in use, move to a service, or go. Safe mode must reach the menu without a service. Fixed buffers come first: probably the most memory for the least risk. Linked is the plan to move `core/ui` out of the flashed part ([ui in the system package](ui-in-system-package.md)): new code in the package must then earn its place too.

**The fixed buffers of the package** (looked at 2026-12-29, static; follow-up plan: [package on demand](package-on-demand.md)). **Parked** (Em, 2026-12-29): not critical, so it comes back after this plan; only the size limit per layer goes on, because it stops further growth. The package needs about 750 KB and the firmware's heap gives powers of two, so it holds 1 MiB. No recorded or replayed run ever lacked memory (findings 231 and 243), and the block for modules is another one, so a smaller package does not make more modules fit. Worth doing, because it is little work and keeps the distance to the next size (2 MiB): (1) the file requests become cleared memory, which takes 48 KB out of the package file; (2) a file request lives in the block of its listing, 43 KB less held; (3) the list of a scan is taken for the scan only, 9 KB. Later, with a design first: the header tables of the loader, 68 KB, because a module can then be refused for lack of memory when it is planned. Not done: a second use of the idle rest (the loader's buffer cannot move there and the arena is one range everywhere) and two smaller blocks (a new file format and a flash to save memory that nobody lacks). Less than 512 KiB needs about 106 KB of CODE to move out: that is the question of the review, not of the buffers.

6b and 6c come first, then snapshots (see "Features: after Phase 3"). 6c adds a module of its own that shows and edits the mappings; the service has no page.

*Proof:* host tests for scaling, morphing and missing modules, one device run each. **Done when:** a module knob answers its CC with no code from the author, a CC moves any parameter, and a recalled snapshot sets its values. With Phase 4: a morph leaves saved values unchanged.

### Phase 7: settle and freeze

**Goal:** make the result the standard. 1 PR, one device run for the new warning.

1. Update the service template to 4.6 (see S8, which comes earlier), and finish any check in 4.13 that is still open. Older services are listed as exceptions, and the list only shrinks.
2. Warn when a project's machine numbers do not match the card. Decision 24.
3. Let outside authors run the [common module suite](common-module-suite.md), which has its own steps and lands before this phase.
4. Publish the compatibility promise. Update both skills.
5. Delete the last documents in section 11. The Syntakt rule in 4.8 is already in `docs/ARCHITECTURE.md`.

**Done when:** someone can build each kind from the docs alone.

### Side track

These can run at any time unless noted. No device runs except where noted.

- **S1, device files and package edges:** one TypeScript reader, one Rust reader, and layout helpers for tests. Extend the device-name lint to `sharc-rig-kit`. `test-support` stops importing other packages' source files. Stop if merging the Rust readers forces emulator rebuilds.
- **S5, split the shared crates by who uses them** (agreed with Em in the design-system session, 2026-12-28; each merge gets Em's own OK). `dkrt-sdk` (103 files, 46 dependents) and `dkrt-abi` (152 files, 38) make a change to one topic test everybody: 51 and 45 of the quick tasks of #1560. Counted over 80 merges: 16 touch the SDK crate; 13 of them the call tables or the version, 10 the constants (4 of these status codes), 3 the module file part, 2 the store and settings formats, 1 samples. So the quiet parts leave first, and their users are free of the busy ones. One PR per step, after `parameter-stores` and `resources-once`:
  1. The status codes in a small crate at the bottom (generated, append-only), since the store uses them.
  2. The store, settings and selection formats with their tests. The emulator uses nothing else and is free in at least 10 of the 16.
  3. What a module file may say (declaration, shortcuts, binding keys, key pairs and ranges, menu row, sample pool, limits, system package), beside `packages/module-tables`, which reads it. It is what the packer needs.
  4. Constants by topic, and the call tables with the version. Measured before it starts.
  5. Samples. 6. `dkrt-abi`, only where a service or tool uses one part.

  Pure moves on the moved-lines proof. After each step six merged PRs are replayed with `--explain`; a step that saves nothing is not merged. Never one crate per file: a crate costs build time too. Shared behaviour stays proven once, in the contract suites.
- **S2, large files:** split `sdkgen.rs`, `devgen.rs` and `dkupload-core.ts` by concept. Pure moves. Agree the first with the SDK surface plan.
  - **Proposed (2026-12-24), not decided: `patchkit` rebuilds less.** Of about 129 h of compile time in one day, about 75 h were `patchkit_*` crates; many rebuilds follow an edit of `sdk/decl`, whose text and generated Rust are compiled in [measured there, not checked here]. Fix 1: native tools read `sdk/decl` at run time, only the wasm build embeds it. Fix 2: `patchkit` stops depending on `dkrt-sdk` and `dkrt-abi`; shared formats move to small crates used by both sides. The layouts of module tables stay compile-time constants, in the table crate of the [parameter table](../design/parameter-table.md). Order: S2, fix 1, then fix 2 after the parameter table's PR 2.
- **S3, prototype services:** the rules in 4.15, a template and a short guide, tried by taking one small prototype through all four steps. When a contributor needs it.
- **S4, the signal path in the workbench:** a picture per device, drawn from the `[chain]` tables.
  1. *The path.* Stages and buses, read-only. The data comes first: a stage reads a list of buses ([signal chain](signal-chain-model.md) decision 8), because today the DT2 `master` lists only the return although it also mixes the tracks. Can start any time, with host tests only.
  2. *What is where.* The loaded machines and effects at their places, with what is in use and what is free. After PR 3a, from the same route decision that `fx` uses.
  3. *Changing it.* Switch an effect's route from the picture through `set_route`. Later, if wanted.

  The path is a handful of boxes in a fixed order, so plain SVG in Solid comes first. xyflow has official versions for React and Svelte, and the workbench uses Solid. It earns its place if people need to drag and connect boxes. The model decides what fits. The picture only shows it.
- **S9, a device test of the start of a note** (proposed 2026-12-24, waits for Em): [signal path](../design/signal-path.md) section 3. After the stereo fix (`pair-gate`), before Phase 5.
- **S5, effects in the order the user chooses:** on the master they run in load order today. After PR 3a.
- **S6, effect values in the project file:** kits have 28 spare halfwords for our values and three effects fill 27, which is the limit of three. The send amounts are saved on the card, the same for every project. Keeping both in the `.dkp` by kit removes the first limit and makes sends part of the project. First: how our values follow a kit through save, load, copy and pattern change, and what happens when an Elektron project moves without its `.dkp`. More sends also need a knob page of our own, because the stock page needs a free place in each track's sound (two on DT2, one on DN2). After PR 2b and 3a. **[C]** The knob values are now in the `.dkp` and no longer use the spare halfwords ([digikit-project.md](../design/digikit-project.md) section 9, part 1); the sends are its part 2.
- **S7, what a refused load says on the device:** the modules menu shows NO FIT for a load that fails late and does not name what ran out. FX ROUTING lists loaded effects only, so the route of a refused one cannot be changed there. After PR 2a.

- **S8, the service template and its generator** (Em, 2026-12-24; **done in this PR**): `sdk/templates/service` has the layout the restructured services have, and one Nx generator in TypeScript (`tools/generators/module`, `mise run module:new` or `nx g ./tools/generators/module:module`) replaced the Python script for all five kinds. An integration test makes a module of each kind and builds it, and checks the service and runs its contract tests ([design](../design/service-template.md)). Its first real user is `midi` (Phase 6).

**Small open items carried over from the deleted design documents:** write an explicit `lfo` capability into `devices/syntakt.toml` (agreed 2026-12-16); take the device list of the `lfo` contract test from its `[targets]` instead of `dyn_types`; remove stale mentions of `tools/nx/device-literals.mjs`; name the Syntakt in the `sdk/decl` texts that list only DT2 and DN2; derive hand-set `[uses.*]` numbers from device data where they are device facts; give each SDK status one meaning (4.10); write into `devices/syntakt.toml` that effects are not supported there yet, and settle sample zoom on the Syntakt (both agreed 2026-12-15); update the "service shape" references in the FX host model when PR 3a opens it. Each is done with the next PR that opens the file.

**Not worth doing now:** the other large `patchkit` files; splitting `CoreApi` into many traits; merging the two upload protocols; splitting `workbench-core`.

**Not audited yet,** so more may turn up: native pages, Syntakt voices, most of the project engine, the platform C code, the emulator and the Python tools. Each is read before the PR that touches it.

## 8. Proof, risk and order

**Order.** Phases 0 and 1 are done. PR 2a, then 3a, 3f and 3g side by side. 2b, 3b and 3h as #1220 and the open lanes merge. Then 3c, 3d and 3e. Then S8. The features follow in the order of "Features: after Phase 3": 6b and 6c, Phase 5, then 6a or Phase 4. Phase 7 is last.

**What we wait for** (state on 2026-12-21)

- **#1220** (second page on the Syntakt): open, waiting on a hardware check. Blocks 2b's `machines` part, 3b and everything after.
- **page-scopes, the parameter page lane, dk-focus-glue, mantra-freeze:** live lanes with no PR yet. They hold `shortcuts`, `sdk/decl`, pages and `sequencer`.
- **#1058** (DT2 polyphony): closed on 2026-12-23. Its LFO rule is replaced by 3d. Its ideas may return as separate design-first PRs: the findings, DIRECT JUMP and TUNE SNAP in `services/sequencer`, voice allocation, and loop crossfade and stretch in SHOT.
- **#1043** (DSP loader): a draft with a rework under way. Blocks Phase 5 only.

**PRs.** 0 (1), 2 (2), T1 to T3 (3), 3 (9), 4 (1), 5 (1), 6 (3), 7 (1), side track (7): 28. The common module suite has its own plan and is not counted.

**Proof, cheapest first**

- Pure moves: static comparison, no device.
- Rules and decisions: unit tests over fakes. Most tests belong here.
- Contracts: one suite run against the fake and every real implementation (4.13).
- Loading: assembly tests with real built files.
- What only firmware shows: at most one device run per PR, on the final version.
- Record today's behaviour in tests before changing it.
- A shared test replaces the tests it covers. The test count should fall.

**Budget** (Em, 2026-12-21; it was 256 bytes a step, which cost more than it saved). Every PR reports its size. A service that loads from the card may grow by up to 2 KB of code over its restructure; the services share an area of 512 KB. It stops and asks above that, or when it needs more resident memory. The flashed image stays strict: at most +256 bytes of code and +64 bytes of memory per step. A tick or a knob turn stays within 0.1% of ColdFire instructions per idle second.

**Stop and ask when**

- saved projects, kits or sounds would change
- a pure move is not identical
- the interrupt limit is exceeded
- `shot` or the resonator does not fit the model
- an existing device test must change during a refactor
- anything would go past the Syntakt rule in 4.8

**Main risks**

- **The parameter model is wrong.** Phase 1 tries five real modules before any product code is written.
- **Saved projects play the wrong machine.** Record today's numbers first, and require the same ones after.
- **The system package grows into a second set of services.** It forwards and counts. It holds no values, offsets or rows.
- **Clashes with open work.** One lane holds each service, and the list above is checked before each PR starts.
- **The emulator slows down with filters.** Known from #689, measured first.
- **Stopping halfway.** Every PR stands alone.

**Confidence** [estimate]

- High: Phases 0 and 2, PR 3a and the side track.
- Medium-high: the rest of Phase 3, and Phase 4 on DT2 and DN2.
- Medium: Phase 5, and snapshots.
- Low to medium: module knobs on stock MIDI (6b). The change is small, but it runs in a task the installer cannot pause.
- Low: the MIDI service (6c), for the same reason and because its handler can block, and modulation on the Syntakt, for lack of interrupt time.

## 9. What is still unknown

- How much of `shot` fits in tables. Probe 1.
- The size of the tables in a packed module. Probe 1.
- Where the names of stock parameters come from. PR 3e.
- Whether p-locks work end to end on module knobs, and whether the stock setter limits values on the Syntakt. Probe 3.
- What an offset costs in interrupt time, and that it behaves as read. Probe 4.
- Whether the MIDI lookup and handler can be hooked safely, and how effects receive MIDI. Probe 5.
- Whether `call_module` is safe inside a page hook, and what it costs per draw. PR 3b.
- Whether an effect can change route without reloading its module.
- How FX parameters could be modulated. Not planned.

## 10. Decisions for Em

**Agreed**

1. This plan replaces the service shape migration (2026-12-17).
2. "Parameter" and "Action" are two separate things.
3. "Sound unit" for machine, filter and effect, and "snapshot" for our own scenes.
4. A refused FX send fails the load visibly.
5. Extra LFO settings are saved per project at first.
6. The flash stays in Phase 5. The SDK break covers only what loads from the card.
7. Anything a module can be refused for is a declared pool, by default and checked.
8. Contributors can ship prototype services under the rules in 4.15.
9. Parameters are reached through the system package, not a service (2026-12-21).
10. The Syntakt rule in 4.8, for now (2026-12-21).
11. New UI code goes in the system package (2026-12-18).
12. Phases 0 and 1 start in a lane, left uncommitted for review (2026-12-21).
13. Device facts: keep `DeviceProfile`, use only the route planner, and grow a device model from `packages/chain` as something reads it: the workbench picture first, then filters (2026-12-21).
14. Bindings are kept as 4.4 says: one table in the module for every kind of source, a directory and one binding list in the system package, small input services, no module that needs `midi`, and a "use for all projects" option (2026-12-21). This replaces the part of [shortcuts](shortcuts.md) section 9 where `shortcuts` owns the user's changes.
15. What a module declares, and who owns the values, as in 4.4: a table per kind, one parameter table, values as knob steps, IDs that are never removed, `machines` for the sound and `fx` for the kit (2026-12-21).
16. One settings interface with the scope in every write, as in 4.9 (2026-12-21).
17. The parameter model and the one SDK break, after probes 1 and 2 (2026-12-21).
18. An effect loads on its route or it does not load. It never moves to another one, for a default route either (2026-12-21).
19. Architecture before features, a design shown to Em before each piece, and work that is safe to repeat (2026-12-21).
20. The test steps T1 to T4 (2026-12-21).
29. Effect pages without a restart, in the right place (entry 27) comes right after the PR that moves the `fx` values to the `.dkp`, ahead of the remaining steps of Phase 3 (2026-12-25).

**Before PR 3b**

21. Page draw and input: a new entry in the core. **Yes (Em, 2026-12-24)**, with the redraw time measured first; if it is visible, a written exception.

**Before Phase 4**

22. How much interrupt time modulation may use, in instructions per block.

**Before Phase 5**

23. The flash, and whether it includes more machine voices.

**Before Phase 7**

24. When a project's machine numbers do not match the card: warn only (recommended first), or also let the project win. The project's own bytes are never rewritten.

**Before PR 3i**

25. The design of the check at the start (3i).

**When someone wants it**

26. ~~Effect routes and send amounts per project (S6).~~ Decided 2026-12-23: part 2 of [digikit-project](../design/digikit-project.md) section 9, after 2b-2. Built. The send amounts are for each kit (2026-12-26, same section).
27. **Effect pages without a restart, in the right place** (Em, 2026-12-25; comes right after the PR that moves the `fx` values to the `.dkp`, ahead of the remaining steps of Phase 3). Today `fx` adds its pages while the firmware builds the main screen, once at the start, so an effect that is loaded live has no page until a restart. New owner `ViewPages` in `services/fx`; send effects under FX and FUNC + FX, master effects as the last page of FUNC + MOD. Two hooks go. `machines` already changes the page list of the SRC view in place; the layout of that list (begin, end, current page) gets one home that both use. Design and firmware checks come first.
28. **What the chain gives to screens** (Em, 2026-12-25; when it has a second reader): the page plan is the first reader of the places in `packages/chain` on the device, the workbench picture (S4) the first one on the host. When both exist, look at what they share before anything moves into the chain crate. The chain gives places and imports nothing from a service. Machine pages or buses can use `ViewPages` when they need it; no general page service before that.

## 11. Documents to delete

**Deleted in Phase 0.** `docs/design/service-shape.md`, `docs/design/domain-model.md` and five of the six diagrams in `docs/design/diagrams/`. The layers diagram stays, linked from `docs/ARCHITECTURE.md`. What was still true moved to `docs/ARCHITECTURE.md`, `docs/ENGINEERING.md`, `docs/design/taxonomy.md` and this plan.

**When their open items have a home.** All four still hold some [scouted].

- `docs/plans/sdk-runtime-roadmap.md`: hot reload, port file and other rows still open.
- `docs/plans/module-limits.md`: DN2 DSP area and row counts.
- `docs/plans/capabilities.md`: value text, track sample, stereo voice and more.
- `docs/plans/module-architecture.md`: decisions D12, D13 and D19.

**In Phase 7.** Code comments point at these, so the comments change in the same PR.

- `extension-model.md` (26 code files), `runtime-and-services.md` (42), `extensibility.md` (76), `sdk.md` (47).

**This file** is deleted when Phase 7 ends, once `docs/ARCHITECTURE.md` holds the result.

## Appendix: firmware facts for probes 3 to 5

Read statically on 2026-12-17. "Bytes confirmed" means the author re-read the instructions as well as the agent that found them. The rest was read once, and nothing was run. The probe that uses a fact records it as a finding.

**Order inside the audio interrupt (vector 191).** Smoother, MIDI modulation, LFO tick, then the copy to the DSP frame. On DT2 these are the calls at `0x4002e8c6`, `0x4002e90c` and `0x4002e91c` (bytes confirmed), with the copy at `0x4002eb8c`. DN2 has the same order, with its LFO tick called at `0x400272d4` (bytes confirmed).

**Offsets cannot build up.** On DT2 the smoother at `0x400d9406` writes the working copy from its own state on every run and does not read the old values back (bytes confirmed).

**Hook points,** after everything that writes the working copy and before the first copy out:

- **DT2 1.17:** `0x4002eaa0`, 6 bytes `33c2 8000 536a`. Bytes confirmed, and no branch in the handler lands inside it.
- **DN2 1.12:** `0x40027478`, 6 bytes `2039 8000 5374`. Bytes confirmed. One branch lands on its first byte, which a relay allows.
- **Syntakt 1.42:** `0x400a4cde`, 6 bytes `41f9 8000 2150`. Bytes confirmed, with the same order of calls before it.

**Which row is which.** DT2 and Syntakt have one row per track. DN2 has one per voice, and `0x80005308` holds the track number for each of its 16 voices. An offset for a track goes to every voice with that number. What writes this map was not found.

**A turn with a trig held** does not use this setter. It goes through a separate store that writes the p-lock (finding 160 on the closed #1058 branch), so the two cannot be confused.

**Setting a base value.** `cf.param.fn.set_value` is already declared for all three devices. The object it needs can be found from the project, parameter code and track, with no open page (DT2, `0x40045582`, not declared yet). Calling the Sound's own store with notify off and redraw on skips the p-lock recorder. The DN2 version was not read.

**Incoming MIDI.** One firmware task receives both USB and DIN, then calls a handler for each kind of message. The CC handler's first 8 bytes can be displaced on every device (bytes confirmed):

- **DT2 1.17:** `0x4011f5c4`, `4fef ffac 48d7 7cfc`.
- **DN2 1.12:** `0x40120f38`, the same 8 bytes.
- **Syntakt 1.42:** `0x40104258`, `4fef ffe0 48d7 0cfc`.

Notes and program changes have similar handlers. The stock handler ignores a channel that matches no track, the FX channel or the auto channel (read once), which leaves room for our own mappings. A stock CC ends in the same parameter setter as above, though whether it changes a Sound's saved value was not settled. The same handler has its limits described in finding 196: it runs above the UI, cannot be paused, and may block.

**Filters.** A filter type of 16 or more reaches the stock "no filter" path, so a missing filter module plays unfiltered instead of failing (read once, DT2 and DN2). #689 measured which DSP fields carry the three knobs.
