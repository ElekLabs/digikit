# Extensible digikit: architecture and migration plan

Status: **adopted by Em, 2026-12-17. Nothing is built.** Decisions 1 to 6 in [section 10](#10-decisions-for-em) are agreed. The model stays provisional until the Phase 1 probes end. This replaces the service shape migration plan of 2026-12-16, and approvals given for that plan do not carry over.

**How sure each claim is.** Design claims carry one of these marks:

- **[checked]** read in the code by the author of this plan.
- **[scouted]** reported by a read-only agent with `file:line`, not re-read.
- **[experiment]** unknown until Phase 1 shows it.
- **[estimate]** a judgement, not a measurement.

Firmware facts cite their finding, with the finding's own marks.

Contents: [1 Summary](#1-summary) · [2 The brief](#2-the-brief-and-where-it-is-answered) · [3 Where we are](#3-where-we-are) · [4 Architecture](#4-the-target-architecture) · [5 Duplication](#5-duplication-one-home-each) · [6 Adding things](#6-how-something-new-gets-added) · [7 Phases](#7-phases) · [8 Proof and risk](#8-proof-risk-and-order) · [9 Unknowns](#9-what-is-still-unknown) · [10 Decisions](#10-decisions-for-em) · [11 Documents](#11-documents-to-delete)

## 1. Summary

**The aim.** Keep the flashed runtime small, keep everything else loadable, and make the next feature cheap to add: a 4th LFO, a filter, MIDI mapping, performance snapshots.

**The diagnosis.** The foundation is sound. What is missing is a shared model above it. Each kind of module has its own way to declare a parameter, a page and its DSP, so every new kind rebuilds the same machinery.

**The change.**

1. One way to declare a parameter, for every kind of module.
2. One shared layer for modules that make or change sound: machine, filter, effect.
3. One new service, `parameters`, that can list, read, set and modulate them.
4. One device model: what each device is, as checked data that services, the packer and the workbench all read.
5. One standard shape for every service.
6. One breaking change to the SDK, then a stable contract.

**What is new and what is not.** The layers, the loader, hot reload and the split between runtime, services and modules stay. New are the device model, the shared layer for sound units, one parameter declaration and the `parameters` service. If the Phase 1 probes pass, Phase 3 builds them. Phase 5, adding filters, is the proof that they work.

**The method.** Design first. Features are used early only as probes: to test the design on paper and on the host, where being wrong is cheap. They ship after the design is settled.

**The size.** 15 PRs [estimate], about 8 device proofs and one planned flash. There are good stopping points after Phases 2, 3 and 4.

## 2. The brief, and where it is answered

- **Small runtime, loadable everything else, rare flashes:** 4.1, 4.9, 6.
- **Services as the interface to modules, offering resources:** 4.5, 4.6.
- **Coupling, cohesion, layering, locality:** measured in 3, fixed in 4.6, 5 and 7.
- **Scaling with little churn:** 3.6 measures today's churn; 6 sets the target for each kind of addition.
- **A 4th LFO, a filter:** 4.3, 4.4, Phases 4 and 5.
- **Device concepts against our own:** 4.2.
- **Modelling LFO, Sequencer, Project, Shortcut:** 4.2, 4.5.
- **MIDI mapping, performance mode, scenes:** 4.4, Phase 6. Our scenes are called snapshots.
- **Devices with a different architecture, the Syntakt included:** 4.8, probe 0.
- **Module limits (the machine list):** 4.5.
- **Hot load, unload, reload and dependencies:** 4.6, 4.9.
- **Naming, files, ownership, lifecycle:** 4.6, 4.11.
- **Consistent services and modules:** 4.6, 4.10.
- **Duplicate code and paths:** 5.
- **How to add firmware support, ports, anchors, SDK:** 6.
- **Other packages:** 3.7, side track in 7.
- **Patterns and standards worth using:** 4.12.
- **Rust abstraction and code size:** 4.7, 8.
- **High payoff, low risk, few loops:** 8.
- **Things overlooked:** 4.13.

## 3. Where we are

### 3.1 What is sound and stays

- The layers, `CoreApi`, the provider contract, the package graph, hot reload, port files and the relay.
- A service loaded from the card can hook any site its port file lists, with no flash, including in an interrupt. The sequencer does this (`ports/fw/sequencer.toml`, `isr_build_trig_call`) [checked].
- Services already declare resource pools in their manifest. The packer writes them and the package manager reads them [checked]. `docs/ARCHITECTURE.md:181` says otherwise and is out of date.
- Every service has a neutral crate, a thin `dks/` crate, one `service!` call and a contract test [checked].

### 3.2 Coupling between services is low

- Only 7 to 8% of commits with hand-written service changes touched three or more services (November and December) [checked].
- No shipped service imports another [scouted].
- `machines` is the hotspot: 50 service commits in December, against 11 for the next busiest [checked]. It owns parameters, pages, knobs and glyphs, which other kinds need too.

### 3.3 Cohesion inside services is mixed

All [scouted] unless marked.

- **machines:** import cycles through `machines.rs`, which `apply`, `unload`, `records` and `dsp/part` all point back to. `fill_rows` handles machines, parameters and pages in one function with nine arguments. Six test-only methods sit on the owner [checked]. 25 public modules [checked].
- **fx:** the `Fx` owner holds no effect state. It lives in statics changed by free functions. `fxpage` and `fxsend` depend on each other. `builder.rs` (695 lines) holds seven concepts and `dsp/mod.rs` (578) holds eight.
- **samples:** streaming, the pool table and peak windows share one owner. `table.rs` and `tracks.rs` import each other [checked]. One call takes 12 arguments.
- **project:** two owners, `Project<H>` and `ProjectService`, with most logic in `engine/mod.rs`. "Engine" does not say what it is.
- **lfo:** constants in `records.rs` are imported back by five files. `graph.rs` mixes drawing with storage.
- **sequencer:** the best shaped. Skipping trigs and shaping trigs share one owner.
- **shortcuts:** cohesive. It is missing a name for its queue of pending calls.
- **rows and bitmap:** libraries that live under `services/`.

### 3.4 Failures that stay silent

- A refused FX send leaves the effect on the master, and the load reports success (`services/fx/src/fxsend/apply.rs:126-133`) [checked].
- A full shortcut queue drops the key action (`services/shortcuts/src/shortcuts.rs:68`) [checked].
- `call_if_bound` turns a missing firmware function into a no-op in `machines` (23 matching lines) [checked].
- Taking over an LFO shape's number is not logged (`services/lfo/src/lfo.rs:202`) [checked].
- `sequencer` returns pass 0 when a device has no pass counter [scouted].
- `machines` calls module code directly for clicks and page draw and input, past the core's check that the module is still loaded (`slots.rs:56-60`, `dks/src/native.rs:323-346`) [checked].

### 3.5 The runtime

- The flashed part is the resident core and `runtime/platform`. The rest of the core, `package/`, loads from the card as the system package [checked].
- `CoreApi` has 52 methods. Three have no service caller: `link_drain`, `table_put`, `table_row` [checked]. `legacy_state` serves only a finished migration. Several serve `project` alone.
- The core is meant to know nothing about module kinds, but its DSP loader and parts of `abi` name machines and effects [scouted]. Open PR #1043 reworks that loader.
- The provider part `Payloads` has no shipped user, and `ProcessorPart` overlaps `DspPart` [scouted].
- A page canvas exists in both `core/ui` and `machines`, held together by a conformance test [scouted].

### 3.6 What adding something costs today

- **A cross-cutting declaration:** actions and key bindings (#1222) touched 155 files in about 35 areas [checked].
- **A module kind:** about 12 hand-edited files [scouted]. The rule for which modules need no DSP is written out in four places.
- **Filters (#689, open but too old to merge):** 171 files. `filter.rs` (734 lines) carried its own copy of the number assignment, save and restore code next to the one in `machines` [checked].
- **A change inside one service:** about 20 files (#1235, #1242) [checked].
- **A firmware value for a service:** named by hand in the port declaration, then once per device in the manifest. `sequencer` lists eight names three times [checked].

The lesson: work inside a service is cheap. Work that crosses kinds is expensive, because there is no shared place to put it.

### 3.7 The other packages

All [scouted] unless marked.

- `devices/*.toml` has two general TypeScript readers and two Rust ones.
- The upload protocol is written in Rust and again in TypeScript.
- Very large files: `devgen.rs` 3,888 lines, `sdkgen.rs` 3,231, `apply.rs` 3,053, `dkupload-core.ts` 2,396.
- `sharc-rig-kit` branches on device names, outside the lint's reach.
- `AGENTS.md` lists about a third of the packages.
- The ten patchkit crates have clean dependencies. Leave the split alone.

### 3.8 What the parked plan got right and wrong

- **Keep:** device facets, ownership and failure rules, the size budget, static proof for pure moves, the test ledger, calling modules only through the core.
- **Drop:** the LFO pilot, the service-by-service restructure, the required six-part layout.
- **Change:** shared number assignment stays, because filters make it three users. It is built when the second real user moves to it, not before.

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
- **digikit project data:** what we save alongside an Elektron project. Never just "project".

**Where a concept exists on both sides, the device keeps the plain word.** An LFO is the device's. Ours is an "extra LFO". A project is the device's. Ours is "digikit project data".

**Words to avoid:** "Control" is already a physical knob or key in `dkcontrols` [checked]. "Processor" already means the Syntakt's second CPU. "Trigger" collides with trigs, so `DK_ACTION_TRIGGER` becomes `DK_ACTION_COMMAND`.

### 4.3 Sound units: the shared layer for machine, filter and effect

Each is built from the same four pieces:

- **Identity:** a permanent ID, a name and a short name.
- **Parameters:** the shared declaration (4.4).
- **Page:** knobs, or a custom canvas.
- **DSP entry points:** specific to the kind.

What differs:

- **Machine:** source stage. `note_on` and `render`. Needs a type number and a voice row.
- **Filter:** filter stage. `coef` and `process`. Needs a filter number. The first knob is always the stock cutoff and the module owns two more (#689).
- **Effect:** send or master. `process`. Needs an effect slot, and perhaps a send slot.

These are shared pieces, not a base class. `Machine`, `Filter` and `Effect` stay separate types with their own lifecycles. The shared code is:

- **`NumberAssignment`:** gives each permanent ID a firmware number, remembers it across restarts and reports when one is taken over. Users: machines, filters, LFO shapes.
- **`DeclaredUnits`:** what a module declared, checked and turned into firmware rows.
- **`RowLease`:** takes and returns rows in the platform tables.
- **`DspRows`:** finds a free DSP row, publishes it in steps and clears it.
- **`UndoLog`:** undoes the steps of a failed load in reverse.

They live in one library crate, grown from `services/rows`, with no state of their own. An LFO is a modulator, not a sound unit.

### 4.4 Parameters, actions and modulation

**One declaration for every kind.** A sketch:

```c
const dk_parameter_def dk_module_parameters[] = {
    { .size = sizeof(dk_parameter_def), .id = "decay", .unit = "pluck",
      .label = "Decay", .short_label = "DECAY",
      .kind = DK_PARAM_PERCENT, .min = 0, .max = 127, .def = 64,
      .glyph = &dk_glyph_env_decay },
};
const uint32_t dk_module_parameters_count = 1;
```

This follows `dk_module_actions`, which already ships: the packer reads the table, checks it and writes a summary into the header, and services read it with no module call [checked].

- `unit` names the machine, filter or effect it belongs to. Without it, the parameter is a module setting.
- Table order is DSP word order. Today that rule lives only in comments.
- The permanent ID is the module ID plus the parameter ID. Renaming one breaks saved data, so the packer warns.
- **Range:** whole numbers in knob steps, plus an optional decimal range for the DSP. Effects use decimals today and machines do not. [experiment]
- **Options for one kind:** latched, tune role and display row stay as fields that the packer refuses on the wrong kind.
- **Callbacks and canvas pages:** action tables already hold function pointers, so a page table may too. `shot` decides it: it has click handlers, two canvas pages and knobs shared between them. [experiment]
- **Header room:** the header table is at most 896 bytes [checked]. An action item is 44 bytes. No shipped module has more than 6 parameters, but the limit of 48 would not fit at that size. The item is kept compact, text stays in the module image, and the packer states the limit.

**The `parameters` service** offers:

- `list` and `find`, with range, kind and text.
- `get` and `set` the base value on a track. Setting goes through the stock path, so kits save as usual.
- `watch` for changes.
- `claim_offset`, `set_offset` and release, for modulation.

**How it hears about modules.** A service is only told about modules that need it. The packer adds an optional need whenever a module declares parameters. The loader already attaches optional needs when the service is present, and loads without it when it is not [checked]. One gap: a service that loads after a module is not told about it, so `parameters` catches up when it starts.

**Where values live.** On today's devices, machine and filter values are in the Sound, effect values in the kit, and settings in the settings store. That is a fact about these devices, not part of the model. `parameters` sees a `ValueStore` trait, and only its implementations know about Sounds and kits.

**How values combine.**

1. The user's base value, or the step's p-lock. Stock.
2. Smoothing, MIDI modulation and the stock LFOs. Stock.
3. Our offsets, summed and clamped.
4. The DSP.

The firmware rebuilds its working copy every audio block and adds its LFOs there (findings 04 and 149), so an offset added after that never reaches the saved value and cannot build up. The hook points exist on all three devices [checked]; see the [appendix](#appendix-firmware-facts-for-phase-1). Module code never runs in that interrupt: modules give data, and a service does the arithmetic. Whether it works in practice, and its cost, is an [experiment].

**Conflicts.** Offsets add up. For base values the last write wins. Both are shown in the workbench.

**Actions stay in `shortcuts`** until a second binder needs them. MIDI can read the same header table, so nothing has to move first.

### 4.5 Services and the resources they offer

Each service owns one firmware concept and the limited things that go with it.

- **machines:** machine and filter types, their lists, pages and voices. Offers type numbers, page rows and voice rows.
- **fx:** effects, where they sit and their kit values. Offers effect slots and send slots.
- **parameters** (new): the parameter list, values and offsets. Offers parameter rows and modulation offsets.
- **lfo:** waveforms, and extra LFOs from Phase 4. Offers wave numbers and extra LFO slots.
- **sequencer:** trig shaping. Offers track claims and step masks.
- **samples:** sample pools and waveform peaks. Offers pool entries.
- **shortcuts:** key bindings. Offers binding slots.
- **project:** digikit project data.
- **midi** (Phase 6): MIDI bindings.

That is nine. The loader has room for 12 providers [checked].

**Reserving resources.** Every pool is declared in the manifest, with its size and the reason for it: firmware format, physical limit or our budget. A module's claims are derived from what it declares. The loader checks all claims before it changes anything, and a refusal names the pool and who holds it.

**Why there are only 8 extra machines.** The stock firmware does keep machine data in several fixed tables (finding 100). `core/rows` already copies those tables and points the firmware at the copies. The 8 is our own reservation. DT2 already reserves 16 type rows, but only 8 have DSP voices [checked]. More needs extra DSP rows and a bigger saved map, so it belongs in the planned flash.

### 4.6 The standard service

```text
services/NAME/
  README.md            the five answers below
  src/lib.rs           docs, `mod` lines and a short `pub use` list; no logic
  src/NAME.rs          the owner: private state, lifecycle, one method per request
  src/<noun>.rs        one concept per file; a folder of verbs past about 400 lines
  src/<x>_facet/       only where behaviour differs by device: one file per device
  tests/contract.rs    load, unload, reload and refuse, on every supported device
  dks/module.toml      what it owns, offers, hooks and needs
  dks/src/lib.rs       the `service!` call
  dks/src/exports.rs   the calls modules make
  dks/src/hooks.rs     firmware hooks: decode, then ask the owner
  dks/src/firmware.rs  firmware calls behind the crate's traits
```

Files other than `lib.rs`, `NAME.rs` and the contract test exist only when needed.

**Five answers in every README:** what it owns, what it offers, what limits it, what firmware it touches, what it needs.

**The same verbs everywhere.** Today the services use about fifteen words for taking and giving back [scouted].

- Lifecycle: `start_in`, `attach`, `detach`, `stop`, as now.
- Members: `check` changes nothing, `add` succeeds fully or leaves no trace, `remove` is safe to repeat.
- Limited resources: `claim` and `release`.
- Firmware-visible data: `publish` and `retract`.

**Rules.**

- One owner per piece of state, with private fields. No `_for_test` methods and no free functions changing statics.
- Tables that assembly reads stay where they are, behind their owner.
- The owner passes parts to each other. Parts never import the owner, which removes the cycles in 3.3.
- Six or more arguments means a missing type.
- A service uses another only through its declared calls, never its state or hooks.

### 4.7 Device differences

- What a device is, such as its tracks, signal path and limits, comes from the device model (4.8). An address is data in `ports/`.
- Different behaviour is a facet: a trait with one implementation per device and no default methods. A missing one fails the build. `TracksFacet` in `sequencer` shows the pattern [checked], though what it holds is only a number, so it moves to the device model.
- Something a device cannot do is declared, and using it returns a named refusal.
- Every implementation is compiled on every build, so one host test covers them all.

**Code size.** Each service file is built for one device, so a generic is compiled once, not three times. Abstractions should cost little, but every PR reports its size. A small service is about 19 KB (`shortcuts`, Syntakt) to 23 KB (`lfo`, DN2) in builds from December [checked].

### 4.8 Devices built differently

No new device is planned. The design should still make one possible without changing services and modules that only use shared concepts.

**The Syntakt is the test we already have.** It differs in kind today:

- A second CPU in place of the SHARC, analog voices, and no kit the user sees.
- Its Analog FX block is neither an insert nor a send. The user routes tracks into it, and a thirteenth track, the FX track, plays it with its own trigs and locks. Its sequencer runs 13 tracks, and the thirteenth has the same fields as the rest (finding 196).

Our data does not say this yet. The Syntakt's `[chain]` table is voices, mixer, main, with no FX block, no per-track routing and no analog voices [checked].

**The rule: share the contract, not the architecture.** We do not build one model that covers every Elektron device. It would fit none of them well and grow with each.

- **Concepts are optional.** A service exists on a device only if the device has the concept. No analog-filter device has to pretend to offer filter modules.
- **Modules state what they need,** such as "a filter stage with our DSP" or "a per-track insert". The packer and loader refuse a module the device cannot run, and name what is missing.
- **Containers stay out of contracts.** No module call mentions a kit, part or pattern. A module asks for a value on a track, and the service knows where it is kept.
- **Placement is data.** Where a sound unit can sit comes from the device model below.
- **Counts and shapes are data.** Track count, track type, voices per track and LFOs per track.
- **Scope is explicit.** A parameter belongs to a track, the whole device or the module. Offsets go to a track, and the service works out which voices that means. DN2 needs this already.
- **DSP code is per processor.** A module may carry one version for each, as `shot` does. A device with none of them refuses it.

**The device model.** One small crate describes every device. It is today's `packages/chain`, redesigned in place and renamed, because it will describe more than the signal chain. Each `devices/*.toml` generates one `Device`, checked when it is built. The working name is `packages/device-model`, crate `dkdevice`.

Keeping the crate keeps what already works: a pure library with no firmware in it, its place in the layer checks, its generator in `patchkit`, its validation and its tests. Nothing in the product calls it yet, so its types can change freely.

It holds four kinds of thing:

- **Track groups:** how many tracks, of which kind (audio, MIDI or FX), and which stage they play.
- **Signal path:** stages, the connections between them, and which connections the user can switch per track. A stage may read several buses, which `chain` cannot say today.
- **Places:** where a machine, filter or effect can go, how many fit, and which processor runs it.
- **Modulation:** LFOs per track, and whether modulation applies per track or per voice.

A sketch for the Syntakt, to be settled in probe 0:

```toml
[[tracks]]
kind = "audio"
count = 12
plays = "voice"

[[tracks]]
kind = "fx"
count = 1
plays = "fx-block"

[[stage]]
id = "fx-block"
reads = [{ from = "voice", per_track = true }, { from = "returns" }]
writes = "mix"
```

**What belongs in it.** A fact goes in if it is true with no modules loaded and never changes while the device runs.

- **Device model:** "the Syntakt has an FX block, and tracks can be routed into it".
- **Service:** "this filter is loaded, as number 17".
- **Facet:** "this is how the Syntakt switches that routing".

It is a description, not a layer. Calls do not pass through it, it holds no state, and it knows no addresses. It imports nothing from the repository, as `chain` does not today.

**What it replaces.** Today these facts have no single home [checked]:

- The musical fields of `DeviceProfile`: tracks, machine types and voices. Memory addresses, card and key codes stay there, because only the runtime and input need them.
- The `[chain]` tables, which become part of the fuller device description.
- The facts table inside `fx`, and the track-count facet in `sequencer`.
- The constants listed at the end of this section.

**Who reads it.**

- `sequencer`, for which tracks exist.
- `fx`, `machines` and later filters, for where a sound unit can go and how many fit.
- `parameters`, for which tracks have values and how a track maps to voices.
- The packer, to refuse a module before it reaches the device.
- The workbench, to show where a module fits.

**Who owns what.** The same five questions apply to anything a module can place: an effect, a machine, a filter or an extra LFO. Each has one owner.

1. **What is possible?** The device model. Fixed.
2. **What does the module accept?** The module's declaration.
3. **What did the user choose?** A saved setting, kept by the service that owns the concept.
4. **What is true right now?** That service's state.
5. **How is it done on this device?** The service's facet.

Combining 1 to 4 into an answer is a pure function in the device model crate: it takes what is possible, wanted, chosen and in use, and returns a place or a named refusal. It changes nothing. The service asks, then acts.

**Pressure test: switching an effect's route.** Today an effect runs on the master or on a send, and the user can switch it. There is no per-track insert yet. The rules are spread across `fx` [checked]:

- `fxsend/apply.rs` decides the route, loads and saves send amounts, names the knob, leases a row and publishes it, in one function. If no send is free it quietly uses the master.
- `routing.rs` (504 lines) holds the menu text, the popups, saving the choice, and waiting for the module to reload.
- `chain` already has the decision as a pure `Planner`, with `place` and `swap`. Nothing calls it. `swap` also does not check whether a send is free.

With the split above:

- **Device model:** this device has a master place and a send place, with this many slots. It also holds the decision, with `swap` fixed.
- **Module:** "I accept send or master, and prefer send".
- **`fx`:** owns `Effect`, with one verb, `set_route`. It asks for a decision, makes the change, saves the choice, and undoes everything if a step fails.
- **Facet:** connects the effect's DSP on this device.
- **Menu and workbench:** show the choices and call `set_route`. They decide nothing. The popup code leaves the routing logic.

So `fx` does less, not more. It stops knowing which routes exist and keeps only its effects. A per-track insert would then be a new place in the model, a new facet method and the firmware hook. The module call, the menu and the decision would not change.

Switching reloads the module today. Whether it can be done without that is open, and does not affect the split.

**Guard rails.**

- Every field has a reader in the product. No fields for devices we do not have.
- A device that lacks something leaves it out. There is no "unsupported" value to check.
- No code asks which device it is. It asks what the device has.
- It must remove the sources it replaces in the same PR. A fifth copy would be worse than today.

**What later changes look like.** Filters add a place to a stage. Track inserts add another. An extra LFO reads the modulation facts. A new device adds a file and, where it behaves differently, facets. A new kind of thing that is not about tracks, sound or modulation does not belong here and gets its own service.

**What would be new work for such a device, and should be:** port files, facets, the platform layer, and a new installer or loader if its main processor differs. Services and modules that use only shared concepts should not change.

**What we must not do now:** add empty traits or options for devices we do not have.

**Assumptions in the code today that would block it,** removed with the device model in Phase 3:

- 16 tracks, as a constant in `machines` (`paramapi.rs:15`) and `fx` (`fxsend/layout.rs:10`), and as the mask width in `sequencer` (`track_owners.rs:11`) [checked].
- Exactly two devices in `fx` (`fxpage/tables.rs:7`) [checked].
- Effects as either send or master, spelled out in the SDK. The Syntakt already breaks this.

### 4.9 The runtime boundary

- The core loads, unloads, schedules and stores. It does not know what a machine or an effect is.
- New shared mechanisms go in the system package, which loads from the card. Only the resident core and platform need a flash.
- Remove the three unused `CoreApi` methods, `legacy_state` and `Payloads` when their files are next changed. Move the calls only `project` uses into a small trait of their own. Do not split the rest without a need.
- Finish removing machine and effect knowledge from the DSP loader through #1043, not in parallel with it.

### 4.10 The module contract

One break, in Phase 3, covering everything below. The differences were audited for this plan [scouted]. Probe 1 records the full list as a finding, so the break can be checked against it.

- **Names:** `dk_<group>_<noun>_<verb>`. The group is the concept, not the file.
- **Opening a service:** `dk_x_open(ctx, &handle)` returns a status.
- **Errors:** 0 or a negative `DK_E_*`. The separate error lists for parameters, samples, jobs and I/O are folded in. No more bare `-1`.
- **Callbacks:** `arg` first, then a typed event.
- **Pointers:** typed, not `const void *`.
- **Data is declared, behaviour is called.** About 14 of the 20 machine and effect calls become table fields [estimate].
- **Counts are derived.** Authors stop typing parameter and page rows. Measured DSP costs are still measured.
- **One module layout:** `src/module.c`, `src/<noun>.c`, `src/dsp/`, `tests/`. Tools move from `src/c/`.

### 4.11 Naming

- A file is named after the noun it holds. Methods are verbs.
- No abbreviations that need explaining. `fxpage` becomes `effect_pages`, `fxsend` becomes `send_cells`, `paramapi` becomes `parameter_access`, `DKRT_MF_TAB` loses `MF`.
- No vague names: `info`, `modules`, `slots`, `rows`, `engine`, `glue`.
- One word per meaning, held in `docs/design/taxonomy.md`. The new words in 4.2 go there, not into a second glossary.
- Rename as part of a file's planned move, not on its own.

### 4.12 Patterns

**Use**

- **Declared contributions,** as in VS Code extensions: a module states what it adds and the host wires it up. Actions do this already.
- **Base value plus offset,** as in the [CLAP plugin standard](https://cleveraudio.org/1-feature-overview/_modulation/).
- **Ports and adapters:** logic behind traits with fakes. `sequencer` is the model.
- **Capability checks before loading,** which the package graph does.
- **Undo log** for multi-step loads.
- **Typed IDs,** so a machine number cannot be passed as a filter number.

**Avoid**

- An event bus, run-time dependency injection, a generic registry or a base service class. Each adds memory or hides order, and none has a user.
- Our own copy of patterns, kits or sounds.

### 4.13 Things easy to overlook

- **Missing modules.** Bindings, snapshots and modulation must survive an absent module and reconnect when it returns.
- **Interrupt time** is a resource. It needs a limit, as memory has.
- **Trust.** Modules are native code with no memory protection. That matters once people share them, and is outside this plan.
- **Wrong machine after moving a card.** A project stores machine numbers, not IDs. Phase 7 adds a warning.
- **Outside authors.** `fadedlimes` and `tom` modules are in the tree and move with the break. #1058 is an open outside contribution in the same area.
- **Plan sprawl.** Several architecture plans overlap and disagree. Section 11 deletes them.

## 5. Duplication: one home each

All [scouted] unless marked.

- **Collected machines, effects, pages and parameters** (`fx/src/builder.rs`, `machines/src/build/`): the sizing code is near-identical [checked]. Home: `DeclaredUnits`. Phase 3.
- **Glyph drawing glue** (`dks/src/glyph.rs` in both): 65 and 67 lines with about 10 lines different [checked]. Home: the bitmap library. Phase 3.
- **Commit phases** (both). Home: `DeclaredUnits`. Phase 3.
- **Claiming and publishing DSP rows** (both). Home: `DspRows`. Phase 3.
- **Returning rows on unload** (both). Home: `RowLease`. Phase 3.
- **Text copying, record decoding** (both). Home: the shared library and the SDK record types. Phase 3.
- **Number assignment** (`machines`, `lfo`, and #689's filters): the rule is shared, the saving and loading around it is not [checked]. Home: `NumberAssignment`. Phase 3.
- **Parameter declarations** (machine, effect, settings fields, menu values, workbench settings). Home: the parameter table. Phase 3 for the first three. The rest follow when next changed.
- **Route names:** eight or more spellings. Home: the device model. Phase 3.
- **Device facts in services** (`DeviceProfile`, `chain`, the `fx` table, constants) [checked]. Home: the device model. Phase 3.
- **Page canvas** (`core/ui`, `machines`). Home: decided with the design-system work, not here.
- **NUL-terminated string scans** (`project`, `samples`). Home: `dkrt_abi::mem`. When next changed.
- **Kind lists and the "needs no DSP" rule.** Home: one declaration, generated. Phase 2.
- **Device file readers.** Home: `packages/devices` for TypeScript, one Rust crate. Side track.
- **Kit and sound layouts in tests.** Home: helpers built from device data. Side track.
- **Upload protocol in Rust and TypeScript.** Noted, not planned. Merging it is a project of its own.

Looks like duplication but is not: the guard counters in `machines` and `fx`, settings keys, and the port file builder and reader.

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

Phase 2 removes the repeats in steps 3, 5 and 7: hand-kept `users` lists, names repeated per device, and a version number in three files. A missing value becomes a build failure unless it is declared optional. Today it arrives as 0.

### 6.2 What each addition should cost

- **A parameter, action or preset:** one table row.
- **A module of an existing kind:** `mise run module:new`, then its own folder.
- **A new firmware value for a service:** the port declaration, the manifest, the trait and its firmware side.
- **A new kind of sound unit:** one declaration, its service code, its DSP contract, a template and a fixture. No packer, loader or tool lists.
- **A new service:** `mise run module:new -- service NAME`, then its own folder.
- **A new device:** a device file, a port file and the facet files the compiler asks for. The device model's checks say what is missing from the file.

Phase 5 tests this: the filter is measured against #689's 171 files.

## 7. Phases

### Phase 0: settle the design

**Goal:** one agreed document and one set of words.

1. Agree this plan and the decisions in section 10.
2. Add the new words to `docs/design/taxonomy.md`.
3. Move the rules worth keeping into `docs/ARCHITECTURE.md` and `docs/ENGINEERING.md`: device facets, ownership, failure, budget and section 6.
4. Delete the documents in section 11, first group.
5. Fix stale statements, including `ARCHITECTURE.md:181`.

**Delivers:** 1 PR, docs only. **Done when:** each concept has one definition and one owner. The model stays provisional until Phase 1 ends.

### Phase 1: probe the design

**Goal:** find out where the model is wrong while that is cheap. Nothing merges but findings. Each probe uses the cheapest level that can prove it wrong.

**Probe 0, on paper and host: does the device model fit?** This runs first, because the other probes use its words.

- Model the Syntakt first, with its FX track, per-track routing and analog voices. Check it against findings and the manual.
- Model DT2 and DN2 in the same form, and run all three through the crate's checks.
- Write down the exact field each of `sequencer`, `fx` and `machines` would read, and the code that would go.
- Pressure test it with route switching (4.8). Run today's cases through the pure decision on the host: saved, default, not allowed, no send free, and a switch while full. Then add a made-up track insert and check that only the model's data changes.
- Then write a made-up device as a test fixture: 8 tracks, per-track inserts, no send and no loadable machines. The same checks and decisions must run on it with only its data changed. It is never shipped.
- No product code comes out of this.

**Probe 1, on paper: does the declaration fit real modules?**

- Rewrite `pluck`, `ascend`, `shot`, #689's resonator and an extra LFO in the new form.
- Show what each loses. If `shot` needs many exceptions, change the model.
- Settle ranges, callbacks, pages, per-device differences and item size.
- Record every SDK call that breaks the rules in 4.10, with its replacement.

**Probe 2, on the host: can one path build the rows?**

- Feed `pluck` and `ascend` through one shared path over fakes. Compare the rows with today's, byte for byte.

**Probe 3, on the host: can one service use another?**

- Build a small pair of fixture services. Test loading order, an absent optional service, unloading and reload.
- The loader allows it, but nothing uses it and no fixture was found [checked]. Extra LFOs depend on it.

**Probe 4, on the emulator: can we modulate safely?**

- Hook the points listed in the appendix. Offset one parameter on one track on DT2 and DN2, then the Syntakt.
- On DN2, write the offset to every voice that belongs to the track.
- Check that the DSP value moves, the saved value does not, and unloading restores stock behaviour.
- Measure the interrupt cost for 1, 4 and 16 tracks.

**Probe 5, on the emulator: can we set a value with no page open?**

- Call the stock setter without its p-lock step, which needs no page as far as the code was read.
- Try it with the page closed, another track selected, a trig held and the sequencer running.

**Already answered by reading,** so the probes only have to confirm it: the modulation hook points, the DN2 voice map, a setter that does not depend on the open page, and where incoming MIDI arrives. Details are in the appendix.

**Delivers:** findings, measurements and an updated section 4. **Done when:** Em approves the final model.

**If a probe fails:**

- **0:** change the model before Phase 3. If it does not simplify those three services, drop it, keep `DeviceProfile`, and only add the missing track and routing facts.
- **1 or 2:** keep builder calls, but one shared family for every kind.
- **3:** extra LFOs live inside `parameters`.
- **4:** Phase 4 waits. Nothing else depends on it.
- **5:** parameters can be listed and read. MIDI and snapshots need a new design.

### Phase 2: safety and cheaper additions

**Goal:** fixes worth having whatever Phase 1 shows. Runs alongside it.

**PR 2a, failures become visible**

1. A refused FX send fails the load with a named reason.
2. A dropped shortcut call and a taken-over LFO number are logged.
3. `sequencer` returns a named refusal when a device has no pass counter.
4. `call_if_bound` goes. Each function is required, or declared optional.
5. Module clicks go through the core. Page draw and input follow if a hook-safe core call proves sound, otherwise the exception is written down.

*Proof:* a host test per refusal, then one device run covering sends, clicks and pages.

**PR 2b, cheaper additions**

1. Generate kind lists and the "needs no DSP" rule from one declaration.
2. Name firmware values once per service.
3. Derive `users` lists from manifests, and keep service versions in one place.
4. Fail the build when a required value is missing on a device.

*Proof:* generated output is unchanged. No device run expected.

**Done when:** section 3.4 is empty, except for any exception written down.

### Phase 3: the shared model

**Goal:** one way to declare a sound unit and its parameters. **Needs:** Phase 1 approved, and #1220, #1260 and #1270 merged.

**PR 3a, split `machines` and `fx` by concept.** Pure moves.

1. `machines`: `machine`, `machine_list`, `type_numbers`, `pages`, `clicks`, `voices`.
2. `fx`: `effect`, `effect_pages`, `send_cells`, `routing`, `effect_rows`.
3. Break the import cycles and shorten the public lists.
4. Tables read by assembly do not move.

*Proof:* moved-lines and object comparison. No device run. A step that cannot be proved this way is not a move and goes to 3c.

**PR 3b, the device model**

1. Redesign `packages/chain` in place, following probe 0. Rename it in a commit of its own first, so the move and the changes can be reviewed apart.
2. Generate one `Device` per TOML with `patchkit gen`, which refuses a file that breaks the rules. Keep the placement decision beside it as a pure function.
3. `sequencer`, `fx` and `machines` read it. The constants, the `fx` facts table, the track facet and the moved `DeviceProfile` fields go.
4. The packer uses it to refuse a module that cannot fit, naming the device and what is missing.
5. Replace the old `[chain]` tables. Delete `docs/plans/signal-chain-model.md`.

*Proof:* host tests over all three devices, and the generated numbers equal today's. One device run, since service code changes.

**PR 3c, the shared layer**

1. Build the five pieces in 4.3, each with the first service that uses it.
2. Give `fx` an `Effect` owner over its existing tables, with `set_route` as its one way to change a route. Split the popups in `routing.rs` from the routing.
3. Make loads undo themselves on failure. Test by failing at every step in turn.
4. Remove the test-only methods and the tests that reach inside.

*Proof:* rows identical for every module, host failure tests, one device run for load, unload and reload.

**PR 3d, one SDK break**

1. Add the parameter table, its header item and packer checks.
2. `machines` and `fx` build rows from it. Both old builders are deleted.
3. Routes take the device model's names, with one spelling everywhere. This is in the break because the SDK's route names change.
4. Apply the rules in 4.10 in the same break.
5. Move all 8 modules that declare parameters, about 20 fixtures and the templates.

*Proof:* rows identical, conformance for each kind, one device run for knobs, kits, p-locks and routes.

**PR 3e, the `parameters` service**

1. Build it from the updated template, without offsets yet.
2. Remove value actions, which are declared but never called. A parameter replaces them.
3. Retire `dk_machine_param_get` and `_set`. No module was found calling them [checked].
4. Show parameters in the workbench.

*Proof:* contract tests on every device, one device run setting a value with its page closed.

**Done when:** an author learns one table, and any parameter can be listed, read and set.

### Phase 4: an extra LFO as a module

**Goal:** the first new capability, with no flash. **Needs:** probes 3 and 4.

**One PR**

1. Add offsets to `parameters`: written by tasks, read in the interrupt, with a limit on how many.
2. Model the LFO in `lfo`: waveform, rate, depth, phase, sync and destination.
3. A module declares one as data. Its rate and depth are ordinary parameters.
4. Give it a page in the module's own view. The stock LFO page comes later, if wanted.
5. Save it per project by permanent ID.
6. Ship `lfo4`, a template and a fixture.
7. Split `lfo`'s drawing from its storage and adopt `NumberAssignment`, since the files are open.

**To decide in the PR:** tempo sync, retrigger on notes, and whether an LFO can target another LFO.

*Proof:* host tests for the maths, device runs on DT2 and DN2. **Done when:** it loads, modulates and unloads, and saved sounds are unchanged. Syntakt works or refuses clearly.

### Phase 5: filters, with the one flash

**Goal:** prove the shared layer with a third kind. **Needs:** Phase 3 and #1043.

**What #689 gives us.** A resonator filter loaded, appeared in the stock chooser, drew its curve and processed audio on both emulators. Em recalls it working on hardware too, on DT2 or DN2. Take its findings, hook sites, DSP contract, graph and tests. Do not take its service, packer or loader code, which predate today's structure. Close it when this phase starts.

**One PR,** because the flashed and loaded halves cannot be tested apart

1. *Flashed:* three DSP hooks per device and two fill slots. Stock filters are unchanged when nothing is loaded.
2. *Flashed, if wanted:* more machine voice rows.
3. *Loaded:* hooks for the list, type lookup, name, graph and sound load, and the knob lookup.
4. Use the shared layer for numbers, parameters, rows and unloading.
5. Save the choice in digikit project data, with a stock filter in the Sound. Stock firmware resets unknown types (finding 148).
6. Refresh the stock chooser when a filter loads or unloads.

**Watch:** #689 stalled because the patched filter code fell out of the emulator's fast path. Measure that first. Check flash space too: Syntakt had 52,768 bytes free in finding 184.

*Proof:* DSP rig tests, one device run each on DT2 and DN2, and Em approves the sound. **Done when:** it works, unloading falls back to the named stock filter, and the file count is far below #689's. Syntakt is not included.

### Phase 6: performance

**Goal:** play parameters from MIDI and snapshots. **Needs:** Phase 3 and probe 5. Morphing needs Phase 4.

**PR 6a, snapshots module**

1. A snapshot is a list of parameter IDs and values, saved per project.
2. Recall sets base values. Morph uses offsets, so letting go returns to the user's sound.
3. FX parameters recall but do not morph at first. Choices switch halfway.
4. A missing module's values are kept and shown as missing.

**PR 6b, MIDI binder**

1. Hook the firmware's CC handler. USB and DIN both pass through it, and it runs in a task, so nothing here is in an interrupt.
2. Add `midi`, owning only bindings: channel, CC, range and target.
3. Share binding layers with `shortcuts`: module default, user, project.
4. Add learn mode. Stock mappings keep working, and clashes are shown.

Snapshots go first because they need no new firmware hook.

*Proof:* host tests for scaling, morphing and missing modules, one device run each. **Done when:** a CC moves any parameter and a morph leaves saved values unchanged.

### Phase 7: settle and freeze

**Goal:** make the result the standard.

1. Update the service template and its checks to 4.6. Older services are listed as exceptions, and the list only shrinks.
2. Warn when a project's machine numbers do not match the card.
3. Add a conformance suite per kind that outside authors can run.
4. Publish the compatibility promise. Update both skills.
5. Delete the second group of documents in section 11.

**Delivers:** 1 PR, one device run for the new warning. **Done when:** someone can build each kind from the docs alone.

**Not scheduled:** `samples`, `project` and `sequencer` are tidied when next changed, using 3.3 as the list. Restructuring them now would be churn without a feature behind it.

### Side track: the other packages

S2 and S3 can run at any time. No device runs.

- **S1, device files:** after PR 3b, one TypeScript reader, one Rust reader built on the device model where it can be, and layout helpers for tests. Extend the device-name lint to `sharc-rig-kit`. Stop if merging the Rust readers forces emulator rebuilds.
- **S2, large files:** split `sdkgen.rs`, `devgen.rs` and `dkupload-core.ts` by concept. Pure moves.
- **S3, the map:** correct the package list in `AGENTS.md`. Fold this into Phase 0.

## 8. Proof, risk and order

**Order.** 0, then 1 and 2 together, then 3. After that 4 and 5 can swap. 6a needs 4 for morphing. 7 is last.

**PRs.** 0 (1), 2 (2), 3 (5), 4 (1), 5 (1), 6 (2), 7 (1), side track (2): 15.

**Proof, cheapest first**

- Pure moves: static comparison, no device.
- Rules: host tests over fakes.
- Loading: assembly tests with real built files.
- What only firmware shows: one device run per PR, on the final version.
- Record today's behaviour in tests before changing it.
- A shared test replaces the tests it covers. The test count should fall.

**Budget** [carried over]. +256 bytes of code and +64 bytes of memory per step, and +512 bytes of code per existing service. New services get their own budget. Knob and interrupt paths are measured in instructions.

**Stop and ask when**

- saved projects, kits or sounds would change
- a pure move is not identical
- the interrupt limit is exceeded
- `shot` or the resonator does not fit the model
- an existing device test must change during a refactor

**Main risks**

- **The device model grows into a model of everything.** The rule in 4.8 and the need for a product reader keep it small. Many projects will depend on it, so it must settle early.
- **The shared model is wrong.** Phase 1 tries five real modules, three real devices and a made-up one before any product code is written.
- **Saved projects play the wrong machine.** Record today's numbers first, and require the same ones after.
- **Clashes with open work.** #1220, #1260, #1270 and #1271 touch the same areas. They merge first, and one lane holds each service.
- **The emulator slows down with filters.** Known from #689, measured first.
- **Stopping halfway.** Every PR stands alone.

**Confidence** [estimate]

- High: Phases 0 and 2, and the side track.
- Medium-high: Phase 3.
- Medium-high for DT2 and DN2: Phase 4. The hook points are confirmed, and probe 4 has yet to run.
- Medium: Phase 5. The firmware side worked once, but the code must be rebuilt.
- Medium for snapshots and MIDI. The MIDI hook points are confirmed, but nothing has used them.

## 9. What is still unknown

- What an offset costs in interrupt time, and that it behaves as read. Probe 4. No figure for the stock handler was found.
- What the setter does while a trig is held. Probe 5. Two findings disagree.
- How a hook behaves in the MIDI task, which runs above the UI and cannot be paused.
- Whether an effect can change route without reloading its module.
- The exact signal path inside the Syntakt's FX block. Its current table is marked open.
- Whether page draw and input can go through the core from inside a hook. PR 2a.
- How much of `shot` fits in tables. Probe 1.
- How FX parameters could be modulated. Not planned.
- What was not reviewed line by line: the native page and peer voice folders, parts of the project engine, the emulator's internals and the Python analysis tools.

## 10. Decisions for Em

**Agreed by Em, 2026-12-17**

1. Adopt this plan in place of the service shape migration, under a new filename.
2. "Parameter" and "Action" are two separate things. This changes the 2026-12-14 note that parameters are actions.
3. "Sound unit" for machine, filter and effect, and "snapshot" for our own scenes.
4. A refused FX send fails the load visibly.
5. Delete the documents in section 11.
6. One device model, with behaviour left in services. `packages/chain` is kept, redesigned in place and renamed. It goes ahead if probe 0 shows `sequencer`, `fx` and `machines` getting simpler.

**After Phase 1**

7. The final model, the `parameters` service and the one SDK break.
8. How much interrupt time modulation may use.

**Before Phase 5**

9. The flash, and whether it includes more machine voices.

## 11. Documents to delete

**In Phase 0.** No code refers to these [checked]. Anything still true moves first.

- `docs/design/service-shape.md` and `docs/design/domain-model.md`, with the six diagrams in `docs/design/diagrams/`.
- `docs/plans/module-architecture.md`, `capabilities.md`, `module-limits.md`.
- `docs/plans/sdk-runtime-roadmap.md`, if nothing in it is still open.

Links to fix: `ARCHITECTURE.md`, `fx-host-model.md`, `sequencer-change.md`, `signal-chain-model.md`, `typed-log-events.md`.

**In Phase 7.** Code comments point at these, so the comments change in the same PR.

- `extension-model.md` (26 code files), `runtime-and-services.md` (42), `extensibility.md` (76), `sdk.md` (47).

**This file** is deleted when Phase 7 ends, once `docs/ARCHITECTURE.md` holds the result.

## Appendix: firmware facts for Phase 1

Read statically on 2026-12-17. "Bytes confirmed" means the author re-read the instructions as well as the agent that found them. The rest was read once. Phase 1 records these as a finding.

**Order inside the audio interrupt (vector 191).** Smoother, MIDI modulation, LFO tick, then the copy to the DSP frame. On DT2 these are the calls at `0x4002e8c6`, `0x4002e90c` and `0x4002e91c` (bytes confirmed), with the copy at `0x4002eb8c`. DN2 has the same order, with its LFO tick called at `0x400272d4` (bytes confirmed).

**Offsets cannot build up.** On DT2 the smoother at `0x400d9406` writes the working copy from its own state on every run and does not read the old values back (bytes confirmed).

**Hook points,** after everything that writes the working copy and before the first copy out:

- **DT2 1.17:** `0x4002eaa0`, 6 bytes `33c2 8000 536a`. Bytes confirmed, and no branch in the handler lands inside it.
- **DN2 1.12:** `0x40027478`, 6 bytes `2039 8000 5374`. Bytes confirmed. One branch lands on its first byte, which a relay allows.
- **Syntakt 1.42:** `0x400a4cde`, 6 bytes `41f9 8000 2150`. Bytes confirmed, with the same order of calls before it.

**Which row is which.** DT2 and Syntakt have one row per track. DN2 has one per voice, and `0x80005308` holds the track number for each of its 16 voices. An offset for a track goes to every voice with that number. What writes this map was not found.

**Setting a base value.** `cf.param.fn.set_value` is already declared for all three devices. The object it needs can be found from the project, parameter code and track, with no open page (DT2, `0x40045582`, not declared yet). Calling the Sound's own store with notify off and redraw on skips the p-lock recorder. The DN2 version was not read.

**Incoming MIDI.** One firmware task receives both USB and DIN, then calls a handler for each kind of message. The CC handler's first 8 bytes can be displaced on every device (bytes confirmed):

- **DT2 1.17:** `0x4011f5c4`, `4fef ffac 48d7 7cfc`.
- **DN2 1.12:** `0x40120f38`, the same 8 bytes.
- **Syntakt 1.42:** `0x40104258`, `4fef ffe0 48d7 0cfc`.

Notes and program changes have similar handlers. The stock handler ignores a channel that matches no track, the FX channel or the auto channel (read once), which leaves room for our own mappings. A stock CC ends in the same parameter setter as above, though two readings disagree on whether a Sound's saved value changes.

**Filters.** A filter type of 16 or more reaches the stock "no filter" path, so a missing filter module plays unfiltered instead of failing (read once, DT2 and DN2). #689 measured which DSP fields carry the three knobs.
