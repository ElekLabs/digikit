# Extensible digikit: architecture and migration plan

Status: **adopted by Em, 2026-12-17. Nothing is built.** Decisions 1 to 11 in [section 10](#10-decisions-for-em) are agreed. The model stays provisional until the Phase 1 probes end. An independent review on the same day found 12 problems, and this version answers them. This replaces the service shape migration plan of 2026-12-16, and approvals given for that plan do not carry over.

**How sure each claim is.** Design claims carry one of these marks:

- **[checked]** read in the code by the author of this plan.
- **[scouted]** reported by a read-only agent with `file:line`, not re-read.
- **[experiment]** unknown until Phase 1 shows it.
- **[estimate]** a judgement, not a measurement.

Firmware facts cite their finding, with the finding's own marks. The code audit behind sections 3, 5 and 7 is [finding 208](../findings/208-architecture-audit.md).

Contents: [1 Summary](#1-summary) · [2 The brief](#2-the-brief-and-where-it-is-answered) · [3 Where we are](#3-where-we-are) · [4 Architecture](#4-the-target-architecture) · [5 Duplication](#5-duplication-one-home-each) · [6 Adding things](#6-how-something-new-gets-added) · [7 Phases and work list](#7-phases) · [8 Proof and risk](#8-proof-risk-and-order) · [9 Unknowns](#9-what-is-still-unknown) · [10 Decisions](#10-decisions-for-em) · [11 Documents](#11-documents-to-delete)

## 1. Summary

**The aim.** Keep the flashed runtime small, keep everything else loadable, and make the next feature cheap to add: a 4th LFO, a filter, MIDI mapping, performance snapshots.

**The diagnosis.** The foundation is sound. What is missing is a shared model above it. Each kind of module has its own way to declare a parameter, a page and its DSP, so every new kind rebuilds the same machinery.

**The change.**

1. One way to declare a parameter, for every kind of module.
2. One shared layer for modules that make or change sound: machine, filter, effect.
3. One new service, `parameters`, that can list, read, set and modulate them.
4. One device model: what each device is, as checked data that services, the packer and the workbench all read.
5. One standard shape for every service, and the existing services tidied to match.
6. One breaking change to the SDK, then a stable contract.

**What is new and what is not.** The layers, the loader, hot reload and the split between runtime, services and modules stay. New are the device model, the shared layer for sound units, one parameter declaration and the `parameters` service. If the Phase 1 probes pass, Phase 3 builds them. Phase 5, adding filters, is the proof that they work.

**The method.** Design first. Features are used early only as probes: to test the design on paper and on the host, where being wrong is cheap. They ship after the design is settled.

**The size.** 18 PRs [estimate], about 9 device proofs and one planned flash. There are good stopping points after Phases 2, 3 and 4.

## 2. The brief, and where it is answered

- **Small runtime, loadable everything else, rare flashes:** 4.1, 4.9, 6.
- **Services as the interface to modules, offering resources:** 4.5, 4.6.
- **Coupling, cohesion, layering:** measured in 3 and [finding 208](../findings/208-architecture-audit.md), fixed in 4.6, 5 and the work list in 7.
- **Locality:** targets in 6.2, checked at the end of each phase.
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

The detail, with files and line ranges, is in [finding 208](../findings/208-architecture-audit.md). Three services have large import loops [checked]: in `fx`, 8 of 12 modules all depend on each other, in `lfo` 8 of 9, and in `machines` 6 of 28. `project`, `sequencer` and `shortcuts` have none. 17 functions take eight or more arguments [checked].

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

- An FX send that cannot be given leaves the effect on the master, and the load reports success. There are two paths: no free send (`services/fx/src/fxsend/apply.rs:79`) and a refused row (`:126-133`) [checked].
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
- **`ResourcePool`:** holds anything limited (4.5).
- **`RowLease`:** a `ResourcePool` whose items are rows in the platform tables.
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
- The permanent ID is the module ID plus the parameter ID. Renaming one breaks saved data. Each module commits a lock file of its IDs beside `build/gen/module_ids.h`, and the packer refuses a removed or renamed ID unless the lock file is changed too.
- **Range:** whole numbers in knob steps, plus an optional decimal range for the DSP. Effects use decimals today and machines do not. [experiment]
- **Modulation:** a field says whether an LFO may move it. On DT2 today a module knob with the default glyph cannot be chosen as an LFO destination, because the row copies that setting from its template (#1058, finding 162). The declaration makes it explicit.
- **Options for one kind:** latched, tune role and display row stay as fields that the packer refuses on the wrong kind.
- **Callbacks and canvas pages:** action tables already hold function pointers, so a page table may too. `shot` decides it: it has click handlers, two canvas pages and knobs shared between them. [experiment]
- **Header room:** the header table is at most 896 bytes [checked]. An action item is 44 bytes. No shipped module has more than 6 parameters, but the limit of 48 would not fit at that size. The item is kept compact, text stays in the module image, and the packer states the limit.

**The `parameters` service** offers:

- `list` and `find`, with range, kind and text.
- `get` and `set` the base value on a track. Setting goes through the stock path, so kits save as usual.
- `watch` for changes.
- `claim_offset`, `set_offset` and release, for modulation.

**Who depends on whom.** Only `machines` and `fx` know which firmware row a module's parameter landed in [checked], and one service must not read another's state. So the owner tells `parameters`, not the other way round.

- `machines`, later filters, and `fx` each register a `ValueStore` with `parameters`: list, get, set, and "is this parameter there now". This is an optional service import.
- `parameters` holds the IDs and forwards each request to the store that owns the value. It holds no row numbers. Rows stay with `machines` and `fx`.
- On unload, the owner withdraws a module's parameters first. `parameters` drops their offsets before any row is freed.
- With `parameters` absent, machines and effects work as they do now.

**What loads it.** The loader looks for a service on the card only for a hard need [checked], so a module that merely declares parameters does not bring `parameters` up. The modules that *use* it do: snapshots, MIDI, extra LFOs and `shot`'s sample picker. If it loads after other modules, the stores already running register with it when it starts. Probe 3 tests this order.

**Where values live.** On today's devices, machine and filter values are in the Sound, effect values in the kit, and settings in the settings store. That is a fact about these devices, known only to each store.

**P-locks.** Stock p-locks work by position in the Sound, so a module's machine knobs are in range for them. Nobody has tested one end to end (finding 200 in #1260). A turn with a trig held takes a different route from the plain setter (finding 160 in #1058), so `set` changes the base value and never writes a lock. It refuses while a trig is held, as the sample picker does today.

**How values combine.**

1. The user's base value, or the step's p-lock. Stock.
2. Smoothing, MIDI modulation and the stock LFOs. Stock.
3. Our offsets, summed and clamped.
4. The DSP.

The firmware rebuilds its working copy every audio block and adds its LFOs there (findings 04 and 149), so an offset added after that never reaches the saved value and cannot build up. The hook points exist on all three devices [checked]; see the [appendix](#appendix-firmware-facts-for-phase-1). Module code never runs in that interrupt: modules give data, and a service does the arithmetic. Whether it works in practice, and its cost, is an [experiment].

**Cost.** The stock interrupt handler already takes much of its time on the Syntakt: about 117,000 of roughly 126,600 instructions per block, or 92%, by the figures in `devices/syntakt.toml` [checked]. Extra modulation may not fit there. Probe 4 measures the stock cost on each device before adding anything.

**Conflicts.** Offsets add up. For base values the last write wins. Both are shown in the workbench.

**Actions stay in `shortcuts`.** MIDI can read the same header table, so nothing has to move first.

### 4.5 Services and the resources they offer

Each service owns one firmware concept and the limited things that go with it.

- **machines:** machine and filter types, their lists, pages and voices. Offers type numbers, parameter rows, page rows and voice rows.
- **fx:** effects, where they sit and their kit values. Offers effect slots, send slots and parameter rows.
- **parameters** (new): finding, reading, setting and modulating any parameter. Offers modulation offsets.
- **lfo:** waveforms, and extra LFOs from Phase 4. Offers wave numbers and extra LFO slots.
- **sequencer:** trig shaping. Offers track claims and step masks.
- **samples:** sample pools and waveform peaks. Offers pool entries.
- **shortcuts:** key bindings. Offers binding slots.
- **project:** digikit project data.
- **midi** (Phase 6): MIDI bindings.

That is nine. The loader has room for 12 providers [checked].

**Reserving resources: declared by default.** If a module can be refused because something has run out or is taken, that thing is a resource, and it has a pool. A service cannot hold one any other way.

Today it can. `machines`, `fx` and `lfo` declare pools. `sequencer` (track claims), `shortcuts` (binding slots) and `samples` (pool entries) keep private counts that the ledger never sees [checked]. The cause is that having a limit and declaring it are separate steps, and nothing checks the second.

- **Declare.** The manifest gives the name, the size and the reason for it: firmware format, physical limit or our budget.
- **Use.** A typed `ResourcePool` is generated from the manifest. The service claims from it and writes no counting of its own.
- **Refuse.** The pool refuses when it is full or the item is taken, and names the pool and who holds it. Every service refuses the same way.
- **Return.** When a module unloads, the shared code gives back everything it held. No service has to remember to.
- **Report.** The ledger in the system package adds up every pool, so the menu and the workbench can show what is used and by whom. It counts. What a claim means stays with the service.

A service with no resources says so, and leaving it out fails the check. An internal queue that a module never meets is not a resource.

**Three kinds of conflict.**

- **Not enough left.** Known before loading. The ledger refuses, and nothing changes.
- **Two modules want the same thing,** such as a track. This often depends on what the user does, so the pool decides at that moment. The first to claim keeps it.
- **Two modules change the same value.** That is a rule, not a limit (4.4).

Some claims are read in an interrupt, such as who owns a track. The pool must be safe and quick to read there. `sequencer` is the first to use it, because it is the hardest case.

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
- Anything a module can be refused for is a declared pool (4.5).
- Six or more arguments means a missing type.
- A service uses another only through its declared calls, never its state or hooks.

### 4.7 Device differences

- What a device is, such as its tracks, signal path and limits, comes from the device model (4.8). An address is data in `ports/`.
- Different behaviour is a facet: a trait with one implementation per device and no default methods. A missing one fails the build. `TracksFacet` in `sequencer` shows the pattern [checked], though what it holds is only a number, so it moves to the device model.
- Something a device cannot do is declared, and using it returns a named refusal.
- Every implementation is compiled on every build, so one host test covers them all.

**Code size.** `sequencer` builds one file per device, so its generics are compiled once each. `fx` and `machines` build one file for both DT2 and DN2 and choose at run time [checked]. Facets there would either hold both devices' code or need a build per device. PR 3b moves both to a build per device, as `sequencer` does, and reports the size before and after. Every PR reports its size. A small service is about 19 KB (`shortcuts`, Syntakt) to 23 KB (`lfo`, DN2) in builds from December [checked].

### 4.8 Devices built differently

No new device is planned. The design should still make one possible without changing services and modules that only use shared concepts.

**The Syntakt is the test we already have.** It differs in kind today:

- A second CPU in place of the SHARC, analog voices, and no kit the user sees.
- Its Analog FX block is neither an insert nor a send. The user routes tracks into it, and a thirteenth track, the FX track, plays it with its own trigs and locks. Its sequencer runs 13 tracks, and the thirteenth has the same fields as the rest (finding 196).

Our data does not say this yet. The Syntakt's `[chain]` table is voices, mixer, main, with no FX block, no per-track routing and no analog voices [checked].

**Syntakt: digital only** (Em, 2026-12-17). We never touch the analog side or the FPGA.

- That covers the four analog tracks, the Analog FX block and the FX track that plays it, the analog control frame, and the FPGA itself.
- Modules can use the eight digital tracks, which the second CPU plays.
- No sound unit, modulation offset or hook may reach the analog side. The firmware builds the analog control frame in the same interrupt that modulation would hook (finding 143), so an offset is refused for any track that is not digital.
- `parameters`, snapshots and MIDI mapping leave the analog tracks out too, even though a stock knob turn could reach them.
- The device model lists the analog tracks and the FX block only so that a request for them is refused by name. They offer no places.
- The packer already refuses a module that names the FPGA and peer addresses (`[protect]` in `devices/syntakt.toml`). That stays.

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

- **Track groups:** how many tracks, of which kind (digital, analog, MIDI or FX), and which stage they play.
- **Signal path:** stages, the connections between them, and which connections the user can switch per track. A stage may read several buses, which `chain` cannot say today.
- **Places:** where a machine, filter or effect can go, how many fit, and which processor runs it.
- **Modulation:** LFOs per track, and whether modulation applies per track or per voice.

A sketch for the Syntakt, to be settled in probe 0:

```toml
[[tracks]]
kind = "digital"
count = 8
plays = "voice"

[[tracks]]
kind = "analog"   # listed so it can be refused: no places
count = 4

[[tracks]]
kind = "fx"       # plays the Analog FX block: no places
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

**What it replaces, and what it cannot.** Today these facts have no single home [checked]. The TOML stays the only source, and more than one view can be generated from it.

- **Moves to the device model:** what `sequencer`, `fx` and `machines` read about tracks, places and limits, and the `[chain]` tables.
- **Stays in `DeviceProfile`:** memory, card, keys, and the fields the flashed runtime itself reads, such as the track count behind `dk_device_track_count` and the run-time machine types. They are written into the flashed image, so removing them would need a flash. They are generated from the same TOML lines, so they cannot disagree.
- **Stays with `fx`:** its facts table. It is already generated, one entry per device that has effects, and most of it is firmware offsets. Only its slot counts move.
- **Goes:** the constants listed at the end of this section.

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

- Every field has a reader in the product when it ships. Probe 0 may model more on paper, such as the Syntakt's FX block and analog voices, to test the shape. Those fields are not shipped until something reads them.
- No fields for devices we do not have.
- A device that lacks something leaves it out. There is no "unsupported" value to check.
- No code asks which device it is. It asks what the device has.
- It must remove the hand-written facts it replaces in the same PR.

**What later changes look like.** Filters add a place to a stage. Track inserts add another. An extra LFO reads the modulation facts. A new device adds a file and, where it behaves differently, facets. A new kind of thing that is not about tracks, sound or modulation does not belong here and gets its own service.

**What would be new work for such a device, and should be:** port files, facets, the platform layer, and a new installer or loader if its main processor differs. Services and modules that use only shared concepts should not change.

**What we must not do now:** add empty traits or options for devices we do not have.

**Assumptions in the code today that would block it,** removed with the device model in Phase 3:

- 16 tracks, as a constant in `machines` (`paramapi.rs:15`) and `fx` (`fxsend/layout.rs:10`), and as the mask width in `sequencer` (`track_owners.rs:11`) [checked].
- Effects as either send or master, spelled out in the SDK. The Syntakt already breaks this.

### 4.9 The runtime boundary

- The core loads, unloads, schedules and stores. It does not know what a machine or an effect is.
- New shared mechanisms go in the system package, which loads from the card. Only the resident core and platform need a flash.
- Remove `link_drain`, `table_put`, `legacy_state` and `Payloads` in PR S4. Keep `table_row`, the only way to find a row by its key, if a `ValueStore` wants it. Move the calls only `project` uses into a small trait of their own. Do not split the rest without a need.
- Finish removing machine and effect knowledge from the DSP loader through #1043, not in parallel with it.

### 4.10 The module contract

One break, in Phase 3, for every call served by a service or the system package, since both load from the card. Some calls run in flashed code, such as the `dk_ui_*` family. Renaming those probably needs no flash, because names are resolved on the card, but changing their arguments or errors does. Those changes wait for the Phase 5 flash. Probe 1 lists which call is which. The differences were audited for this plan [scouted]. The list is in [finding 208](../findings/208-architecture-audit.md), section 9.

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
- **Trust.** Modules are native code with no memory protection. That matters once people share them. Beyond the rules in 4.15, it is outside this plan.
- **Wrong machine after moving a card.** A project stores machine numbers, not IDs. Phase 7 adds a warning.
- **Outside authors.** `fadedlimes` and `tom` modules are in the tree and move with the break. #1058 is an open outside contribution in the same area.
- **Plan sprawl.** Several architecture plans overlap and disagree. Section 11 deletes them.

### 4.14 What enforces this

A rule nothing checks does not last, as the missing pools show. Each tool answers a different question, and each is already in the repository.

- **Rust:** private by default. The strongest check, at no cost.
- **`check:layers`:** what may depend on what. It gains a check for import loops inside a service.
- **`service-check`:** is the service declared properly? It gains: every resource has a pool or the manifest says there are none, the file layout in 4.6, and one facet file per device.
- **ast-grep:** patterns that must not appear. It gains: calling module code directly, test-only methods in product code, and "full" or "taken" errors written outside the shared pool.
- **The contract test** every service has: after its modules unload, every pool is empty.

Nx keeps its present job, choosing what to build and test. Its own boundary rule works through ESLint, so it would not see the Rust services.

**Adding a rule.** Only where the mistake has happened. Existing cases go in a list that can only shrink. A rule lands no later than the PR that fixes most of its cases. These checks catch known mistakes. They do not show that a design is good.

### 4.15 Prototype services

Contributors should not have to wait for this plan. An author can already write a service, load it from the card and have a module depend on it [checked]. What is missing is a way to mark it as temporary: almost every module and service is already marked `experimental`, so that word says nothing.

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
- **A new device:** a device file, a port file, and the facets the compiler asks for.

**How they are checked.** Each phase ends by making the change its targets describe, in a throwaway branch, and counting the files. A miss is written down with its reason. Phase 5 is the real test: filters took 171 files in #689. Outside `machines`, the DSP hooks, the SDK declaration, the template and the module itself, the new filter work should touch no more than 10 hand-edited files.

## 7. Phases

### Phase 0: settle the design

**Goal:** one agreed document and one set of words.

1. Agree this plan and the decisions in section 10.
2. Add the new words to `docs/design/taxonomy.md`.
3. Move the rules worth keeping into `docs/ARCHITECTURE.md` and `docs/ENGINEERING.md`: device facets, ownership, failure, budget and section 6.
4. Delete the documents in section 11, first group.
5. Fix stale statements, including `ARCHITECTURE.md:181`. Change `ARCHITECTURE.md:227`, which says a service never depends on another: it may, through declared calls only.

**Delivers:** 1 PR, docs only. **Done when:** each concept has one definition and one owner. The model stays provisional until Phase 1 ends.

### Phase 1: probe the design

**Goal:** find out where the model is wrong while that is cheap. Nothing merges but findings. Each probe uses the cheapest level that can prove it wrong.

**Probe 0, on paper and host: does the device model fit?** This runs first, because the other probes use its words.

- Model the Syntakt first, with its FX track, per-track routing and analog voices. Check it against findings and the manual.
- Model DT2 and DN2 in the same form, and run all three through the crate's checks.
- Write down the exact field each of `sequencer`, `fx` and `machines` would read, and the code that would go. It passes if at least three hand-written device facts or checks go from each of two services, and nothing is added to the third.
- Pressure test it with route switching (4.8). Run today's cases through the pure decision on the host: saved, default, not allowed, no send free, and a switch while full. Then add a made-up track insert and check that only the model's data changes.
- Then write a made-up device as a test fixture: 8 tracks, per-track inserts, no send and no loadable machines. The same checks and decisions must run on it with only its data changed. It is never shipped.
- No product code comes out of this.

**Probe 1, on paper: does the declaration fit real modules?**

- Rewrite `pluck`, `ascend`, `shot`, #689's resonator and an extra LFO in the new form.
- Show what each loses. If `shot` needs many exceptions, change the model.
- Settle ranges, callbacks, pages, per-device differences and item size.
- For every SDK call that breaks the rules in 4.10, record its replacement and where it runs: flashed, system package or service.

**Probe 2, on the host: can one path build the rows?**

- Feed `pluck`, `ascend` and `shot` through one shared path over fakes. `shot` is the hard one, with its SHARC and Syntakt versions.
- Compare the rows with today's, byte for byte. Words that hold host addresses are compared by what they point to.

**Probe 3, on the host: can one service use another?**

- Use the real pair: a small `parameters` and a fixture that registers a `ValueStore` with it, as `machines` would.
- Test every order: either service first, either absent, a module unloading while offsets are held, and a reload of each.
- The loader allows it, but no service does it yet [checked]. Both 3e and extra LFOs depend on it.

**Probe 4, on the emulator: can we modulate safely?**

- First measure the stock handler's cost on each device, in instructions per block. Em's limit is set against what is left.
- Hook the points listed in the appendix. Offset one parameter on one track on DT2 and DN2, then on one digital track of the Syntakt.
- On the Syntakt, check that the analog control frame is the same with and without the offset.
- On DN2, write the offset to every voice that belongs to the track.
- Check that the DSP value moves, the saved value does not, and unloading restores stock behaviour.
- Measure the interrupt cost for 1, 4 and 16 tracks.

**Probe 5, on the emulator: can we set a value with no page open?**

- Call the stock setter without its p-lock step, which needs no page as far as the code was read.
- Try it with the page closed, another track selected, a trig held and the sequencer running.
- Run `shot`'s sample picker on it, including its refusal while a key is held.

**Probe 6, on the emulator: can we hook incoming MIDI?**

- The CC handler runs in a task above the UI that the installer cannot pause, and it can block partway through (finding 196). Today's rules for safe patching do not cover it.
- Find a safe way to install and remove a hook there, then pass each CC to the UI task through a queue. Try it under heavy MIDI and during a reload.
- Compare with a smaller option from finding 200 in #1260: answer the firmware's own CC lookup for our machines, so stock CC mapping reaches module knobs.

**Already answered by reading,** so the probes only have to confirm it: the modulation hook points, the DN2 voice map, a setter that does not depend on the open page, and where incoming MIDI arrives. Details are in the appendix.

**Delivers:** findings, measurements and an updated section 4. **Done when:** Em approves the final model.

**If a probe fails:**

- **0:** change the model before Phase 3. If it does not simplify those three services, drop it, keep `DeviceProfile`, and only add the missing track and routing facts.
- **1 or 2:** keep builder calls, but one shared family for every kind.
- **3:** `parameters` becomes a library inside `machines` and `fx`, and extra LFOs wait.
- **4:** Phase 4 waits. Nothing else depends on it.
- **6:** PR 6b waits. Snapshots do not need it.
- **5:** parameters can be listed and read. MIDI and snapshots need a new design.

### Phase 2: safety and cheaper additions

**Goal:** fixes worth having whatever Phase 1 shows. Runs alongside it.

**PR 2a, failures become visible**

1. An FX send that cannot be given fails the load with a named reason, on both paths.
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

Another plan, `one-to-one-declarations.md`, owns part of this area. Agree the split with its owners first.

*Proof:* generated output is unchanged. No device run expected.

**PR 2c, prototype services**

1. Add the `prototype` status and the rules in 4.15 to the packer, `service-check`, the loader where it must, and the workbench.
2. Add a template for a module with its prototype service, and a short guide that includes the way out.
3. Try it by writing one small prototype and taking it through all four steps.

*Proof:* host tests for each refusal and an assembly test that loads the pair. No device run expected.

**Done when:** section 3.4 is empty, except for any exception written down, and an author can ship a prototype without changing a shared service.

### Phase 3: the shared model

**Goal:** one way to declare a sound unit and its parameters. **Needs:** Phase 1 approved, #1220, #1260 and #1270 merged, and #1058 settled.

**PR 3a, split `machines` and `fx` by concept.** Pure moves.

1. `machines`: `machine`, `machine_list`, `type_numbers`, `pages`, `clicks`, `voices`.
2. `fx`: `effect`, `effect_pages`, `send_cells`, `routing`, `effect_rows`.
3. Break the import cycles and shorten the public lists.
4. Tables read by assembly do not move.

*Proof:* moved-lines and object comparison. No device run. A step that cannot be proved this way is not a move and goes to 3c.

**PR 3b, the device model**

1. Redesign `packages/chain` in place, following probe 0. Rename it in a commit of its own first, so the move and the changes can be reviewed apart.
2. Generate one `Device` per TOML with `patchkit gen`, which refuses a file that breaks the rules. Keep the placement decision beside it as a pure function.
3. `sequencer`, `fx` and `machines` read it, and the facts listed in 4.8 move. `DeviceProfile` keeps what the flashed runtime reads.
4. `fx` and `machines` build one file per device.
5. The packer uses it to refuse a module that cannot fit, naming the device and what is missing.
6. Replace the old `[chain]` tables. Delete `docs/plans/signal-chain-model.md`.

*Proof:* host tests over all three devices, and the generated numbers equal today's. One device run, since service code changes.

**PR 3c, the shared layer**

1. Build the pieces in 4.3, each with the first service that uses it. `ResourcePool` starts with `sequencer`, then `machines` and `fx`. If it is too slow or too large in the interrupt, stop and rethink it there.
2. Give `fx` an `Effect` owner over its existing tables, with `set_route` as its one way to change a route. Split the popups in `routing.rs` from the routing.
3. Make loads undo themselves on failure. Test by failing at every step in turn.
4. Remove the test-only methods and the tests that reach inside.

*Proof:* rows identical for every module, host failure tests, one device run for load, unload and reload.

**PR 3d, one SDK break**

1. Add the parameter table, its header item and packer checks.
2. `machines` and `fx` build rows from it. Both old builders are deleted. Each row's LFO setting comes from the declaration, so stock LFOs can reach module knobs on every device. #1058 fixes this for DT2 another way, so settle that PR first.
3. Routes take the device model's names, with one spelling everywhere. This is in the break because the SDK's route names change.
4. Apply the rules in 4.10 in the same break.
5. Move all 8 modules that declare parameters, about 20 fixtures and the templates.

*Proof:* rows identical, conformance for each kind, one device run for knobs, kits, p-locks and routes.

**PR 3e, the `parameters` service**

1. Build it from the updated template, without offsets yet.
2. Remove value actions, which are declared but never called. A parameter replaces them.
3. Move `shot`'s sample picker and the `native-page` fixture to `get` and `set`, then retire `dk_machine_param_get` and `_set`.
4. Show parameters in the workbench.

*Proof:* contract tests on every device, one device run setting a value with its page closed.

**Done when:** an author learns one table, any parameter can be listed, read and set while `parameters` is loaded, and the targets in 6.2 for parameters and firmware values are met.

### Phase 4: an extra LFO as a module

**Goal:** the first new capability, with no flash. **Needs:** probes 3 and 4.

Finding 200 in #1260 recommends against our own LFO, because the stock one can reach module knobs once they are listed as destinations. That comes first, in PR 3d. An extra LFO is for more than three per track.

**One PR**

1. Add offsets to `parameters`: written by tasks, read in the interrupt, with a limit on how many.
2. Model the LFO in `lfo`: waveform, rate, depth, phase, sync and destination.
3. A module declares one as data. Its rate and depth are ordinary parameters.
4. Give it a page in the module's own view. The stock LFO page comes later, if wanted.
5. Save its settings per project, by permanent ID. They do not follow a change of sound or kit, and cannot be p-locked. Doing better needs space in the Sound, which is a later question.
6. Ship `lfo4`, a template and a fixture.
7. Split `lfo`'s drawing from its storage and adopt `NumberAssignment`, since the files are open.

**To decide in the PR:** tempo sync, retrigger on notes, and whether an LFO can target another LFO.

*Proof:* host tests for the maths, device runs on DT2 and DN2. **Done when:** it loads, modulates and unloads, and saved sounds are unchanged. Syntakt probably refuses, for lack of interrupt time. If it fits, it covers the digital tracks only.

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

*Proof:* DSP rig tests, one device run each on DT2 and DN2, and Em approves the sound. **Done when:** it works, unloading falls back to the named stock filter, and it meets the filter target in 6.2. Syntakt is not included.

### Phase 6: performance

**Goal:** play parameters from MIDI and snapshots. **Needs:** Phase 3 and probe 5. PR 6b also needs probe 6. Morphing needs Phase 4.

**PR 6a, snapshots module**

1. A snapshot is a list of parameter IDs and values, saved per project.
2. Recall sets base values. Morph uses offsets, so letting go returns to the user's sound.
3. FX parameters recall but do not morph at first. Choices switch halfway.
4. A missing module's values are kept and shown as missing.

**PR 6b, MIDI binder**

1. Hook the firmware's CC handler the way probe 6 found. USB and DIN both pass through it.
2. Add `midi`, owning only bindings: channel, CC, range and target.
3. Share binding layers with `shortcuts`: module default, user, project.
4. Add learn mode. Stock mappings keep working, and clashes are shown.

Snapshots go first because they need no new firmware hook.

*Proof:* host tests for scaling, morphing and missing modules, one device run each. **Done when:** a CC moves any parameter and a morph leaves saved values unchanged.

### Phase 7: settle and freeze

**Goal:** make the result the standard.

1. Update the service template to 4.6, and finish any check in 4.14 that is still open. Older services are listed as exceptions, and the list only shrinks.
2. Warn when a project's machine numbers do not match the card.
3. Add a conformance suite per kind that outside authors can run.
4. Publish the compatibility promise. Update both skills.
5. Delete the second group of documents in section 11.

**Delivers:** 1 PR, one device run for the new warning. **Done when:** someone can build each kind from the docs alone.

### Side track: the other packages

S2, S3 and S4 can run at any time. No device runs except where noted.

- **S1, device files:** after PR 3b, one TypeScript reader, one Rust reader built on the device model where it can be, and layout helpers for tests. Extend the device-name lint to `sharc-rig-kit`. Stop if merging the Rust readers forces emulator rebuilds.
- **S2, large files:** split `sdkgen.rs`, `devgen.rs` and `dkupload-core.ts` by concept. Pure moves.
- **S3, the map:** correct the package list in `AGENTS.md`. Fold this into Phase 0.
- **S4, the other services:** one PR of pure moves for `samples`, `project` and `sequencer`, then one after PR 3c for what is left: pools for `shortcuts` and `samples`, `samples`' request type in place of 10 to 13 arguments, one owner in `project`, and the unused core methods. The second needs one device run. `lfo` is tidied in Phase 4. These had no date in the first draft, which would have meant never.
- **S5, package boundaries:** `test-support` stops importing other packages' source files, and `env.ts` stops importing from UI. Part of the S1 PR.

### Work list

Everything the audit found, and where it goes. Details are in [finding 208](../findings/208-architecture-audit.md); the numbers are its sections.

**Phase 2**

- Silent failures: FX sends, the shortcut queue, LFO numbers, `call_if_bound`, the pass counter and step list (5).
- Clicks past the core (5).
- Kind lists, the "needs no DSP" rule, repeated firmware names and versions (1, 10).
- Checks for import loops and test-only methods, with today's cases listed (2, 8).

**Phase 3**

- `machines` and `fx`: import loops, mixed files, names (2, 3, 6).
- All duplication between the two (7).
- Loads that do not undo themselves, in both (5).
- Undeclared resources in `sequencer`, and the checks for pools (8).
- Argument lists of `fill_rows`, `write_knob_row`, `lower_param_row` and `page_add_fx_param` (4).
- SDK differences for card-loaded calls (9).
- Route names (7).

**Phase 4**

- `lfo`: its loop, `graph.rs`, the error after publishing (2, 3, 5).

**Phase 5**

- SDK differences in flashed calls (9).

**Side track**

- S1: device readers, firmware layouts in tests, device names in `sharc-rig-kit` (10).
- S2: the three largest files that mix concepts (10).
- S4: `samples`, `project`, `sequencer`, `rows`, `bitmap`, unused core methods, and undeclared resources in `shortcuts` and `samples` (2, 3, 4, 6, 8).
- S5: package boundaries (10).

**Not worth doing now**

- The other large `patchkit` files. They were not read closely, and nothing found so far shows them making a change harder.
- Splitting `CoreApi` into many traits. The calls only `project` uses move in S4. The rest would add code for no user.
- Merging the two upload protocols. It is a project of its own.
- The canvas in both `core/ui` and `machines`. The design-system work decides it.
- `workbench-core` as one large package. No change was found that it makes hard.

**Not audited yet,** so more may turn up: native pages, Syntakt voices, most of the project engine, the platform C code, the emulator and the Python tools. Each is read before the PR that touches it.

## 8. Proof, risk and order

**Order.** 0, then 1 and 2 together, then 3. After that 4 and 5 can swap. 6a needs 4 for morphing. 7 is last.

**PRs.** 0 (1), 2 (3), 3 (5), 4 (1), 5 (1), 6 (2), 7 (1), side track (4): 18. S3 is part of Phase 0.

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
- anything would reach the Syntakt's analog side or FPGA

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
- Medium for snapshots.
- Low for MIDI. The hook points are confirmed, but today's installer cannot patch them safely.
- Low for modulation on the Syntakt, for lack of interrupt time.

## 9. What is still unknown

- What an offset costs in interrupt time, and that it behaves as read. Probe 4. DT2 and DN2 have no figure for the stock handler. The Syntakt's suggests little room.
- Whether p-locks work end to end on module knobs. Probe 5 includes one.
- Whether the MIDI task can be hooked safely. Probe 6.
- Whether an effect can change route without reloading its module.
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
7. Extra LFO settings are saved per project at first.
8. The flash stays in Phase 5. The SDK break covers only what loads from the card.
9. The Syntakt is digital only. Nothing of ours touches its analog tracks, Analog FX block, FX track or FPGA.
10. Anything a module can be refused for is a declared pool, by default and checked.
11. Contributors can ship prototype services under the rules in 4.15.

**After Phase 1**

12. The final model, the `parameters` service and the one SDK break.
13. How much interrupt time modulation may use, in instructions per block.

**Before Phase 5**

14. The flash, and whether it includes more machine voices.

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

**A turn with a trig held** does not use this setter. It goes through a separate store that writes the p-lock (finding 160 in #1058), so the two cannot be confused.

**Setting a base value.** `cf.param.fn.set_value` is already declared for all three devices. The object it needs can be found from the project, parameter code and track, with no open page (DT2, `0x40045582`, not declared yet). Calling the Sound's own store with notify off and redraw on skips the p-lock recorder. The DN2 version was not read.

**Incoming MIDI.** One firmware task receives both USB and DIN, then calls a handler for each kind of message. The CC handler's first 8 bytes can be displaced on every device (bytes confirmed):

- **DT2 1.17:** `0x4011f5c4`, `4fef ffac 48d7 7cfc`.
- **DN2 1.12:** `0x40120f38`, the same 8 bytes.
- **Syntakt 1.42:** `0x40104258`, `4fef ffe0 48d7 0cfc`.

Notes and program changes have similar handlers. The stock handler ignores a channel that matches no track, the FX channel or the auto channel (read once), which leaves room for our own mappings. A stock CC ends in the same parameter setter as above, though whether it changes a Sound's saved value was not settled. The same handler has its limits described in finding 196: it runs above the UI, cannot be paused, and may block.

**Filters.** A filter type of 16 or more reaches the stock "no filter" path, so a missing filter module plays unfiltered instead of failing (read once, DT2 and DN2). #689 measured which DSP fields carry the three knobs.
