# digikit architecture: domain, services and modules

Status: replaced by [the extensible architecture plan](../plans/extensible-architecture.md) (Em, 2026-12-17), whose Phase 0 deletes this file once the rules worth keeping have moved. Do not reshape a service to it. Nothing is built. Marks: **[read]** read in the tree on this branch (head the current commit of this branch, base `38d450911`) or in the named plan, **[inferred]** concluded from what was read, **[open]** undecided or unmeasured. A signature in a `[proposed]` block is a sketch drawn from the real code beside it, not a spec.

Sources read: AGENTS.md; `docs/ARCHITECTURE.md` (layers, interfaces A/B/C, ownership table, "Calling module code", "Choosing a site", roles, rules); `docs/TESTING.md` (levels, rules, service contract suite, assembly tests, move procedure); `docs/design/service-shape.md` (which absorbed `docs/design/device-facets.md`); `docs/design/fx-host-model.md`; `docs/design/device-data.md`; `docs/plans/signal-chain-model.md`; `docs/plans/sequencer-change.md`; `docs/plans/shortcuts.md` (8.8b); the code of `services/{machines,fx,lfo,samples,sequencer}`, `runtime/core/abi` (`provider`, `module_callback`, `core_api`, `fw`), `packages/{chain,dkcontrols}`, `services/rows`. Working notes by earlier passes (two architect passes, two domain studies, one map per service group) supply the problem evidence. The service maps were read at `cdbb8953f` (main), a few commits after this branch's base; every `file:line` below was re-read on this branch, and where a map's line differs the branch's line is cited. The DT2 manual in the tree is OS 1.03A; the device is analysed on 1.17 (DN2 1.12).

Companion: [service-shape.md](service-shape.md) is the normative reference for what every service looks like (crate layout, device facets and port seams, framework pieces, patterns, other component kinds, enforcement). This document stays the why, the path (Part C) and the test strategy (Part D); it cites service-shape for the shape and service-shape cites its Part C moves. It absorbed the former `device-facets.md`.

Em's standing constraints, which every part below answers to:

1. No speculative architecture: only what existing code or agreed plans need.
2. No tangible change to firmware size, in-memory size or performance.
3. One path on every device; device specifics behind abstractions; a missing device implementation fails at compile time or loudly at run time.

## Diagrams

Six editable Excalidraw diagrams sit beside this document; open them at excalidraw.com (menu, Open) or with the VS Code Excalidraw extension. Each carries a badge at the top right: TODAY (drawn from the code on this branch), PROPOSED, or TODAY + PROPOSED. The layers are unchanged; the proposal changes the inside of each service.

- What a service looks like in files and traits is drawn in text in [service-shape.md](service-shape.md) (section 1 tree, section 2.3 adapters, section 4 the lfo example).
- [`diagrams/architecture-layers.excalidraw`](diagrams/architecture-layers.excalidraw) (TODAY): L0 to L4, their components and interfaces A, B and C (Part A1). The layers are the same in the proposal.
- [`diagrams/modules-and-dependencies.excalidraw`](diagrams/modules-and-dependencies.excalidraw) (TODAY + PROPOSED): module kinds, owning services, shared libraries; the dashed red import is the proposed part (Part A3).
- [`diagrams/service-machines-today.excalidraw`](diagrams/service-machines-today.excalidraw) (TODAY): the machines service as it is: one owner, loose statics, direct calls into module code (Part B1).
- [`diagrams/service-parts-machines.excalidraw`](diagrams/service-parts-machines.excalidraw) (PROPOSED): the proposed parts inside the machines service and who calls whom (Part A2).
- [`diagrams/lifecycle-place-machine-today.excalidraw`](diagrams/lifecycle-place-machine-today.excalidraw) (TODAY): load, place on a track, knob turn, unload, as the code does them (Part A5).
- [`diagrams/lifecycle-place-machine.excalidraw`](diagrams/lifecycle-place-machine.excalidraw) (PROPOSED): the same four rows in the proposal; dashed is new (Part A5).

## How to read this

| If you want to | Read |
| --- | --- |
| see the whole thing on one page | "The architecture on a page", below |
| see the layers and what lives in each | Part A1 |
| see what a service is made of, with its interfaces | Part A2 |
| see what a service looks like: crate and file layout, device facets, framework, patterns, enforcement | [service-shape.md](service-shape.md) |
| see who may call whom, and how modules and services connect | Part A3 |
| see what we own and what we only view | Part A4 |
| follow a code path or a lifecycle | Part A5 |
| know why this design, and what it does not do | Part B |
| know how we get there, in what order and at what cost | Part C |
| know how we prove each step without extensive device tests | Part D |
| decide | Part E |
| look up the domain nouns, the per-device differences and signal paths | Appendix |

## The architecture on a page

```text
  HOST SIDE (outside the device stack)   apps/desktop, apps/web, workbench-core, dk-session ---SysEx/USB--> device
  ----------------------------------------------------------------------------------------------------------------
  L4  CONTENT MODULES (.dkm)   machine | fx | lfo-shape | tool (mantra, track-solo)        APPS: digikit-menu
         |  A  SDK imports (dk_machine_*, dk_fx_*, ...), declared service-local imports   (module -> service)
         |  ^  ModuleCallback: a service keeps it, the core enters the module                  (service -> module)
  L3  SERVICES (.dks)     samples 100  machines 200  fx 300  lfo 400  shortcuts 500  project 600  sequencer 700
         |                each: ROOT + PARTS WITHIN A SERVICE
         |                      Collection . Registry . Instance . Parameter model . Composition . Adapters (facets)
         |  A  declared imports, service -> service (hard or soft; never hooks, statics or anchors)
         |  C  CoreApi (dkrt-abi)                                    ^  B  ProviderRow part tables (declared callbacks)
  L2  RUNTIME CORE        boot, package graph + admission, loader, registry, relay/hooks, DSP load + link,
         |                settings broker, store, ModuleCall (the one place module code is entered), tick
         |  platform interface
  L1  INSTALLER + PLATFORM  reset installer, UI/MIDI/boot hooks, DSP slots, tables services use instead of patching
         |                  sites (rows, input keys, LFO waves), ports/bindings (generated), the port file
  L0  STOCK FIRMWARE + HARDWARE (ColdFire, SHARC, card, USB)

  Beside the layers:  DATA   devices/*.toml . ports/fw . sdk/decl   (one reader per language)
                      STATIC LIBRARIES compiled into L3 (no identity, no lifetime): dkcontrols . dkchain . services/rows .
                                       services/bitmap . dksample
  Inside an L3 crate: per-device impls of the facet traits (NOT a layer). They use C and L1 tables only.
```

Three sentences carry the design:

1. **Layers do not change.** L0 to L4 and the interfaces A, B and C stay as `docs/ARCHITECTURE.md` has them; this document adds structure inside L3 and says which direction each call may go.
2. **Each service is one root with the same six kinds of part,** so a reader who knows one service can read another, and a new device or ownership change touches one part.
3. **We own what we add, we view what the firmware owns.** An owned object has one owner type with private state and verb methods; a view is a narrow typed read over stock state, one impl per device, and keeps no state.

# Part A: the proposed architecture

## A1. The layers

L0 to L4 are unchanged (`docs/ARCHITECTURE.md:5-30`). The interfaces between them are the three the architecture file defines (`:32-34`):

| Interface | Direction | What crosses | Real type or file |
| --- | --- | --- | --- |
| **A** | consumer to service | SDK imports, or declared service-local imports (`[[service_import]]`: provider, minimum version, symbols). A consumer is a module or **another service** | `sdk/decl`, `services/*/dks/surface.toml` |
| **B** | runtime to service | the `ProviderRow` of part tables: lifecycle, records, DSP, tick, query, describe, state; declared callbacks | `dkrt_abi::provider` (`runtime/core/abi/src/provider/`) |
| **C** | service to runtime | `CoreApi`: the only way a service reaches settings, rows, the DSP link, the registry, module calls | `runtime/core/abi/src/core_api.rs`; `FakeCore` in tests (`runtime/core/test-support/src/lib.rs:165`) |

```text
 L4  module .dkm  ----A---->  L3 service  ----C---->  L2 core  ----platform---->  L1  ----bindings---->  L0
     (init: builder calls)      ^  ^  |                 |  ^
                                |  |  +--A (declared)-->service        (ModuleCall: the one place
                      B (rows)--+  +-- parts within the service          module code is entered)
                                         (not layers)       <----------- ModuleCallback::call -------- L3 keeps it
```

### What each layer contains, owns and never owns

| Layer | Components | Owns | Never owns |
| --- | --- | --- | --- |
| **L4 Modules and apps** | Content modules by kind: **machine** (voice and parameter pages), **fx** (effect and its page), **lfo-shape**, **tool** (mantra, track-solo; they extend through surfaces, not records). Apps: `digikit-menu` | Policy and behaviour: what a machine sounds like, which trigs a generator emits. Their own state and settings | Firmware addresses, sites, other modules' state (`docs/ARCHITECTURE.md:132-142`). They never see a device: what a device lacks is declared in data |
| **L3 Services** | `samples` (100), `machines` (200), `fx` (300), `lfo` (400), `shortcuts` (500), `project` (600), `sequencer` (700), from `callback_order` in each `dks/module.toml`. Each is a crate `dkrt-svc-NAME` (`services/NAME`) and a `.dks` built per device | One firmware concept turned into nouns, plus the mechanism: registry, records, composition between consumers, each consumer's lifecycle (a service removes what a module registered when the module leaves) | Product policy (what a key does, which trigs to drop). A firmware address (they hold none: a `.dks` names firmware through `dk_fw_*` imports, `docs/ARCHITECTURE.md:37`). The entry into module code |
| **L2 Runtime core** | `boot` (`runtime/core/src/rs/src/boot.rs:182`), the package manager and graph (`dkrt-lifecycle`), the loader (`package/loader/`), the record-kind registry walker, sites and the relay, DSP load and link, the settings broker, the store, `ModuleCall` (`module_call.rs`), the tick, `RealCore` (the `CoreApi` implementation) | Sites and the relay, loading and unloading, memory, the lifecycle of services and modules, safe mode | A firmware concept (trig, key, page). The meaning of a service's records |
| **L1 Installer and platform** | `core/expansion` (reset-time installer), platform adapters `runtime/platform/*` (UI, MIDI and boot hooks; `dsp-voice`, `fx`, `dynfx`; tables `rows`, `input`, `lfo-table`), `ports/bindings` (generated), the port file | The firmware sites and stock fallbacks, the tables services fill instead of patching, the device's facts at the metal | A domain decision. A service name (rule 10, `de-naming`) |
| **L0 Firmware and hardware** | stock ColdFire firmware, SHARC, card, USB | The project, bank, pattern, trig, p-lock, kit, Sound and everything else the vendor owns | Nothing of ours |

Beside the layers:

- **Data** (`devices/*.toml`, `ports/fw`, `sdk/decl`) with one reader per language (`docs/design/device-data.md:36-49`). Code branches on `[capabilities]`, never on a device name (`tools/lint/rules/no-device-branch.yml`).
- **Static libraries** (`dkcontrols`, `dkchain`, `services/rows`, `services/bitmap`, `dksample`): code compiled into the L3 crate that links it. They have no provider identity and no managed lifetime (`docs/ARCHITECTURE.md:36`). Shared live state, such as reserved descriptor rows, still needs a named owner. A library never imports a repo crate other than a pure leaf.
- **Host side** (apps, `workbench-core`, `dk-session`): talks to the device over SysEx. It holds no stock layout; it asks the device-side view (decision 5).

### What "facets are not a layer" means

A per-device implementation of a facet trait lives **inside** an L3 service crate. It is built from port bindings and device data, and it reaches firmware only through `CoreApi` and L1 tables, as all service code does. It adds no tier between L3 and L2 and no new dependency direction. The older domain draft ordered "data, glue, facets, domain, UI, app"; that was an ordering of code inside a service or app, so it is renamed **parts within a service** (A2) and the word "layer" is kept for L0 to L4 alone.

### The two enforcement points that exist now

- `layercheck` (`mise run check:layers`): roles, sources, objects, the arrows inside the runtime, the resident/package boundary, de-naming (`docs/ARCHITECTURE.md:229-259`). `LEAF_CRATES` (`tools/nx/layercheck/leaf-crates.mjs:7`) holds `dkchain`; each new leaf joins it (`dkcontrols` has not yet joined; service-shape 7.5 lists the changes).
- The ast-grep rule `no-device-branch`, plus service-shape E1 to E5 (2.10) as the facet lint. The full table of boundaries and what holds each is "Enforcement" in A3.

This document needs one change to the architecture file: the roles table sentence "Never another service" (`docs/ARCHITECTURE.md:227`) becomes the service-surface rule of A3. That is decision 8.

## A2. Inside a service: the parts

Every L3 service is one **root** plus up to six kinds of **part**. The word "part" is deliberate: parts are not layers. They sit inside one crate and obey the call rules below, and no part is a separate artifact. Today's services have most of the parts already, mixed together in the root (the maps found 11 mixed files in `machines`, 13 of 48 in `fx`); the proposal names them, gives each an interface and moves code so each file holds one.

| Part | Job | One question it answers |
| --- | --- | --- |
| **Service root** | Implements the provider parts (`Provider`, `Records`, `DspPart`, `Ticker`, `Describe`, `State`); holds the other parts; owns the lifecycle | "When does the service start, load a module, tick, stop?" |
| **Collection** | An ordered set of members, each backed by stock or owned | "What is in the list, in what order, and who backs each member?" |
| **Registry** | Decides which candidates become members: settle, check, mint, retire, park. Each service names its own after what it registers (`MachineRegistry`, `ShapeRegistry`); it knows every registered member and its firmware number | "May this module's record become a member, and as which number or row?" |
| **Instance** | One live member (a `Machine`, an `Effect`): attach, detach, tick, read and write its values | "What does this member do while it is loaded?" |
| **Parameter model** | The kind, range, default, role, turn and text of a parameter. Pure | "How does a knob step, show and store?" |
| **Composition** | Pages: layout and drawing built from UI components over narrow traits | "What does this page look like and how does it take an event?" |
| **Adapters** | The device facets: one trait per concern, one impl per device, firmware glue only | "How is it done on this device?" |

### Where today's code stands

`[read]` unless marked; "none" means no type or file owns the job and its code is spread over the files named.

| Part | machines | fx | lfo | samples | sequencer |
| --- | --- | --- | --- | --- | --- |
| Root | `Machines` with 13 fields (`machines.rs:39-63`) | `Fx` with 4 fields: builder, guard, routing, ui (`fx.rs:15-21`) | `Lfo`: sticky map, selection, waves (`lfo.rs:24-36`) | `Samples` (`samples.rs:22`) | `Sequencer<P, T>` (`sequencer.rs:33`): claims only |
| Collection | the list order `list::order` (`list.rs:16`); `PageTable` (`native_page/table.rs:25`) | none: 4 rows, `MAX_FX` | `SHAPES` (`shapes.rs:30`) | `PoolTable` entries (`table.rs:69`) | none: the count is a facet fact |
| Registry | `RegState`, sticky numbers `assign.rs`, `Parking` (`parking.rs:26`), `check.rs`, `Carry` | none: `RowWants` (`wants.rs:10`) counts claims, `dsp/mod.rs` claims rows | the sticky map in `Lfo`, the lease in `Waves` (`waves.rs`) | `PoolTable` slot, status, token | `SkipClaims` (`skip_claims.rs:24`), `TrackOwners` (`track_owners.rs:53`) |
| Instance | none: `Applied` (`apply.rs:24`) and `unload.rs` take 7 to 9 sibling parts | none: column `k` of `FxpState`, `SendState`, `FxRows`, `VIEW` | none: a shape is data plus a lease plus a graph slot | `Tracks` per client, `PeakWindows`, `StorePool` | `PassClock` (`pass_clock.rs:112`) per owner |
| Parameter model | `Steps` over `dkcontrols` (`steps.rs:25`), `validate.rs`, `build/lower.rs` | none: kinds, ranges, raw to float in 6 files | none | none | none |
| Composition | `native_page/` (well shaped), `build/` pages | stock rows by template (`fxpage/apply.rs:54-58`) | tiles in `graph.rs` | none (the waveform is a UI component) | none (the trig pipeline is a producer) |
| Adapters | `Fw` trait (`runtime/core/abi/src/fw.rs`), `DkFw` (`dks/src/fw.rs:14`), `FwView`, `FwSurface`, `FwStock` (`dks/src/native.rs`), peer `Host` | `DeviceFacts` (`fxpage/facts.rs:6`), generated `DEVICES`, `Ui` (`routing.rs:36`) | `Waves`, `Wave`, hooks | `Backing` enum (`backing.rs:17`), `Pool` (`pool.rs:42`), `Device` (`tracks.rs:347`) | `TracksFacet` (`tracks_facet.rs:16`), `PatternFields` (`pattern_fields.rs:21`), `PassCounters` (`pass_counters.rs:5`) |

The sequencer is the shape the others move toward (service-shape section 1 draws it as the standard crate; the service template is to mirror it, decision 23): a root that holds claims and delegates each verb to a named owner, two facets over generics, and a pipeline whose stages are pure functions over statics (`services/sequencer/src/lib.rs:1-16`).

### The service root

**Job.** Implement the provider parts, hold the parts, own start, attach, detach, tick and stop. **Rule:** no logic. A provider method is a call to one part. State is private; no `*_for_test` accessor (the six in `machines.rs:140-184` go); no device `cfg` field (`machines.rs:61,82,361,365,383,493,517` go behind facets).

```rust
// [read] runtime/core/abi/src/provider/contract.rs:9 and parts.rs:15,56,136,153,170 (abridged)
pub trait Provider<C: CoreApi>: Sized {
    fn declare(&self, d: &mut Declarations) {}
    fn start_in(core: &C, slot: &mut MaybeUninit<Self>) -> Result<(), Status>;      // state is made in place; it never moves
    fn attach(&mut self, core: &C, consumer: &Consumer<'_>) -> Result<(), Status> { Ok(()) }
    fn detach(&mut self, core: &C, consumer: ConsumerId) {}                          // idempotent; frees everything the consumer owns
    fn can_stop(&self, core: &C) -> Result<(), Status> { Ok(()) }
    fn stop(&mut self, core: &C) {}
    fn settle(&mut self, core: &C, s: &SettleCtx) {}                                 // once per boot, no module loaded yet
    fn reload_done(&mut self, core: &C) {}
}
pub trait Records<C: CoreApi>: Sized { fn validate(..); fn scratch_bytes(..); fn begin(..); fn commit(..); fn check(..); fn apply(..); }
pub trait DspPart<C: CoreApi>: Sized { fn check_sections(..); fn check_rows(..); fn check_types(..); fn admit(..); fn claim(..);
                                       fn release(..); fn clear(..); fn row_step(..); fn loaded(..); fn attribute(..); fn diag(..); }
pub trait Ticker<C: CoreApi> { fn tick(&mut self, core: &C, phase: u32); fn pre_tick(core: &C, phase: u32) {} }
pub trait State<C: CoreApi>: Sized { const VERSION: u16; const ACCEPTS_FROM: u16; fn export(..); fn import(..); }
```

```rust
// [proposed] machines after M1-M4 and facet step 1; today's fields grouped by part (A2 table)
pub struct Machines<D: SourcePageFacet + ParamStoreFacet + RowsFacet + MachineTypesFacet + VoicesFacet + DrawFacet> {
    registry: MachineRegistry, // reg, parking, carry, sticky map
    instances: Instances,      // applied, declared, clicks
    params: ParamModel,        // steps, settle_at, settle_clock, glyphs
    pages: PageTable,          // composition, exists
    builder: Builder,          // declare side, exists (build/)
    _device: PhantomData<D>,   // the facets: zero-sized impls, one per device build, no value held (service-shape 2.7); replaces the peer-audio cfg fields. The bound lists the small facets of service-shape 2.6 (the repeated bound is written out here; a pure alias trait that only combines them, as service-shape 2.10 decision 2 allows, may stand for it)
}
impl<C: CoreApi, D: SourcePageFacet + ParamStoreFacet + RowsFacet + MachineTypesFacet + VoicesFacet + DrawFacet> Provider<C> for Machines<D> {
    fn attach(&mut self, core: &C, consumer: &Consumer<'_>) -> Result<(), Status> {
        self.instances.attach(core, &mut self.registry, &mut self.params, &mut self.pages, consumer)  // Instances::attach::<D>
    }
    fn detach(&mut self, core: &C, consumer: ConsumerId) { /* one call: Instances::detach */ }
}
```

**May call.** Its parts. Nothing else of its own crate. Across layers: `CoreApi` only (interface C). **Called by:** L2 through the `ProviderRow` part tables (interface B), at most one entry at a time: the `Owner<T>` guard refuses a nested call and counts it (`runtime/core/svc-rt/src/owner/`), and `Owner::step(input, decide, act)` (`owner/step.rs:20`) runs `decide` on the object with no firmware handle and `act` after the owner is idle, so a firmware function that calls back finds it free.

### Collection

**Job.** The members of one list, their displayed order, and for each member **who backs it**: stock (the firmware's n-th) or owned (our slot). A collection is the place where ownership can change without its users noticing (A4).

```rust
// [proposed] a convention, not a trait (B5): each service writes the same verbs over its own member type
pub enum Origin { Stock(u16), Digikit(Slot) }       // two words; Slot(u8) indexes the owner's table: a handle, not a pointer
impl MachineList /* FxSlots, Shapes, Entries, Tracks, PageList */ {
    pub fn len(&self) -> usize;
    pub fn source(&self, at: usize) -> Option<Origin>;            // who backs the member shown at position `at`
    pub fn order(&self, out: &mut [u16]) -> usize;                // pure; machines already has it:
    pub fn insert(&mut self, at: usize, s: Origin) -> Result<(), Refusal>;
    pub fn remove(&mut self, at: usize);                          // idempotent
}
// [read] services/machines/src/list.rs:16
pub fn order(stock: &[u32], positions: &[u32], first: u32, list: &mut [u32]) -> usize
```

| Service | Collection | Stock-backed members | Owned members |
| --- | --- | --- | --- |
| machines | machine list; page list per machine | the firmware's types (DT2 7, DN2 5, Syntakt 45) and its parameter pages | module machines (`first + k` in `order`); native pages (`PageTable`); the Syntakt SRC pages already take this form [inferred from service-shape 2.2] |
| fx | effect slots (`MAX_FX = 4`) | the stock FX rows used as storage templates (`fxpage/apply.rs:54-58`) [inferred] | module effects |
| lfo | shapes (`MAX_SHAPES`, `services/lfo/src/records.rs:30`); the LFO slots of a track (later) | the firmware's waves; the 3 LFOs per track (2 on Syntakt) [inferred] | module shapes; the extra LFO 4 (A5.9) |
| samples | pool entries (16 per client, `ENTRIES`) | the +Drive pool on the card backing | the store backing (`StorePool`), the peer store on the Syntakt |
| sequencer | tracks | all of them: the count comes from `TracksFacet`; ownership is an overlay on a stock member (`TrackOwners`, `StepMasks`) | none |

**May call:** nothing. It is data and order, pure and host-tested. **Called by:** the root (insert and remove while it orchestrates attach and unload), Registry, Composition (read order). Instance never calls it: it finds its member through the Registry's slot lookup.

### Registry

**Job.** Turn a module's candidate into a member, or refuse it. Four verbs plus settle. Today this job is split between `assign.rs` (sticky type numbers; a static `DKRT_ASSIGN`, `assign.rs:46`), `parking.rs` (a MISSING placeholder holds a number while a module is away), `check.rs` (seven load-check steps) and `registry.rs`.

```rust
// [proposed] machines MachineRegistry; lfo's ShapeRegistry writes the same verbs (fx has slots and routes, no firmware numbers of this kind)
impl MachineRegistry {
    pub fn settle<C: CoreApi>(&mut self, core: &C, s: &SettleCtx);                 // numbers planned once per boot (machines.rs:456)
    pub fn check(&self, cand: &Candidate<'_>) -> Result<(), Refusal>;              // pure: record rules and fit; the host tool runs it too
    pub fn mint(&mut self, rec: &MachineRecord) -> Result<Slot, Refusal>;          // a number and a row; the same `MachineId` returns the same Slot
    pub fn retire(&mut self, slot: Slot);                                           // rows back to reserved; idempotent
    pub fn park(&mut self, slot: Slot);                                             // MISSING placeholder keeps the number (parking.rs)
}
// `Refusal` is a plain enum per service; the root maps it to the codes of sdk/decl/runtime.toml
```

**May call:** Collection; its device adapter for the row write (`RowsFacet`). **Never** Instance. **Across layers:** `CoreApi::settings_get` and `settings_put` for the sticky map (key `machines.types`); the platform tables through `RowTable` (`services/rows/src/row_table.rs:12-178`: `open`, `add`, `add_at`, `hold`, `park`, `release`, `consumer`).

### Instance

**Job.** One loaded member's behaviour: attach, detach, tick, values. Today it has no type: machines passes seven to nine sibling parts into `fill_rows` (`apply.rs:59-69`) and `unload::remove` (`machines.rs:428-441`), and fx keeps "this effect" as column `k` of four statics (`fxpage/state.rs:9-54`).

A `Machine` and an `Effect` are **typed handles over the existing tables**: a `Slot` or a row index (a `Machine` also exposes `id()` and `firmware_id()`: it owns its ID, and the registry gives its number; service-shape 3.2), with the tables the assembly reads at fixed offsets left exactly where they are (the `ASM_OFFSETS` test fixes them, `fxpage/table.rs:65-76`). No array of structs, no layout change.

```rust
// [proposed] fx (F2, F3); machines writes the same shape
pub struct Effect(u8);                                  // row k: MAX_FX = 4; the storage stays the statics
impl Effect {
    pub fn attach<C: CoreApi, F: FxFacets>(&mut self, core: &C, f: &mut F, rec: &EffectRecord, at: &Placement)
        -> Result<(), Refusal>;                         // plan, claim, publish (below); idempotent for the same Placement
    pub fn detach<C: CoreApi, F: FxFacets>(&mut self, core: &C, f: &mut F);   // idempotent; always leaves the row zeroed
    pub fn tick<C: CoreApi, F: FxFacets>(&mut self, core: &C, f: &mut F, phase: u32);   // today fxpage/tick.rs
    pub fn value<F: FxFacets>(&self, f: &F, word: u8) -> i16;
    pub fn set_value<F: FxFacets>(&mut self, f: &mut F, word: u8, raw: i16) -> Result<(), Refusal>;
}
```

**Transactional apply.** An attach has three steps and a refusal anywhere leaves the state as it was:

```rust
// [proposed] M3 (machines fill_rows) and F3 (fx apply)
fn plan(&self, rec: &Record) -> Result<Plan, Refusal>;                        // reads only, writes nothing; the same answer twice
fn claim<C: CoreApi>(&mut self, core: &C, p: &Plan) -> Result<UndoLog, Refusal>;
    // each step takes one resource (a row, a cell, a lease) and pushes its undo into `UndoLog`, a fixed array (N <= 8, no heap);
    // on Err the undos already pushed run in reverse and the state equals the state before `plan`
fn publish<C: CoreApi>(&mut self, core: &C, c: UndoLog);                       // infallible; makes it visible; the owner word is written LAST
```

Today fx does the reverse: `fxpage::apply` sets `s.owner[k] = owner`, then calls `rebuild_list` and `fxsend::apply` (`fxpage/apply.rs:118-120`), so a failure there cannot roll back; the earlier steps undo by hand (`give_back_knob_rows`, `:82`). `fxsend::apply_row` on a refused row sets `s.cell[k] = 0`, `s.route[k] = 0` and leaves the effect on the master with nothing shown (`fxsend/apply.rs:126-133`): a silent downgrade (A5.8, decision 15).

**May call:** the Parameter model, Composition (register a page), the Adapters, Registry lookup for its own slot. **Never** the root, never a sibling Instance. It keeps `ModuleCallback`s for its module's callbacks and fires them from its tick (A3, A5.3). **Across layers:** `CoreApi`; module code only through `ModuleCallback::call`.

### Parameter model

**Job.** Everything about a parameter that is not where its value is stored: kind, range, default, role, the turn rule and the text. Pure and `no_std`. Machines and fx each build it today (the fx map's overlap table has 16 rows: builder collection types, sizing, lowering, record rule, text checks, range, glyph, row lease, parking), and only machines owns a turn (`steps.rs`, rule in `dkcontrols`).

```rust
// [read] services/machines/src/steps.rs:25-67 and packages/dkcontrols/src/lib.rs:10-13
pub struct Steps { ranges: [(i32, i32); PARAM_ROWS], curves: [TurnCurve; PARAM_ROWS], motions: [KnobMotion; PARAM_ROWS] }
impl Steps { pub fn set(&mut self, k: usize, min: i32, max: i32);  pub fn range(&self, k: usize) -> Option<(i32, i32)>;
             pub fn turn(&mut self, k: usize, counts: i32, coarse: bool, value: i32) -> Option<i32>;  pub fn settle(&mut self) -> bool; }
pub use knob_motion::KnobMotion;  pub use turn_curve::TurnCurve;  pub use turn_step::TurnStep;  pub use settle_clock::SettleClock;

// [proposed] M4 and F6: the same, shared by machines and fx; no new crate
pub enum ValueKind { Percent, Bipolar, Level, Time, Choice }                    // fx-host-model s5; raw storage unchanged
pub enum Role { None, Mix, Send }                                               // fx-host-model decision 3
pub struct ParamSpec { pub kind: ValueKind, pub min: i32, pub max: i32, pub default: i32, pub role: Role }
pub struct TurnInput { pub counts: i32, pub coarse: bool }                      // decoded from the firmware event by the adapter
impl ParamModel {
    pub fn declare(&mut self, code: u32, spec: ParamSpec);
    pub fn spec(&self, code: u32) -> Option<&ParamSpec>;
    pub fn turn(&mut self, code: u32, t: TurnInput, now: i32) -> Option<i32>;   // the rule of dkcontrols; None: nothing moves
    pub fn format(&self, code: u32, raw: i32, out: &mut [u8]) -> usize;
}
```

It lives in `packages/dkcontrols` (pure behaviour) and `dkrt_svc_rows::builder` (the declare-side helpers `Gate`, `fail`, `find`, `put_text`, `len_of`): no new crate (decision 12). **May call:** only `dkcontrols`. **Called by:** Instance, Composition, the builder. It cannot reach firmware, so a host test runs it with no core.

### Composition

**Job.** Pages: what a page shows, how it takes an event. App-level code built from UI components over narrow traits, so the firmware is reached only through traits and the draw runs over a fake. `native_page/` is the one well-shaped sub-area today (one file per noun, `fake_firmware.rs`, tests beside the code).

```rust
// [read] services/machines/src/native_page/view.rs, surface.rs, table.rs
pub trait View { fn page_index(&self) -> u32; fn page_count(&self) -> u32; fn native_type(&self) -> i32; fn track(&self) -> u32;
                 fn value(&self, code: u32) -> i32; fn invalidate(&self); }
pub trait Surface: GlyphStock { fn text(&mut self, x: i32, y: i32, text: &[u8]); fn text_large(..); fn box_height(&mut self, font: u32) -> i32;
                                fn text_width(&mut self, font: u32, text: &[u8]) -> i32; fn fill_rect(..); fn invert_rect(..); }
pub trait Content<S: Surface> { fn draw(&mut self, page: &NativePage, state: &State, canvas: &mut Canvas<'_, S>);
                                fn event(&mut self, page: &NativePage, track: u32, control: u32, delta: i32, coarse: bool); }
impl PageTable { pub fn register(..);  pub fn remove(&mut self, ty: u32);  pub fn page_count(&self, ty: u32, ordinary: u32) -> u32;
                 pub fn page(&self, ty: u32, index: u32) -> Option<&NativePage>;  pub fn selected(&self, view: &impl View) -> Option<&NativePage>;
                 pub fn code(&self, view: &impl View, encoder: u32) -> i32; }
```

Composition stays a named part of the machines service in any split (the design-system plan phase 5 has machines own and generate machine pages). For fx it arrives at fx-host step 3 (draw), through the same traits. The waveform is a draw-only UI component plus pure fetch and retry behaviour that lives in the samples domain, with the zoom feel in `dkcontrols` (service-shape 2.9). **May call:** Parameter model (format, glyph), Adapters through `View`, `Surface`, `Stock`. **`CoreApi` only to enter module code** (`call_module`, and the hook-context entry of M5/A5.5); no other `CoreApi` call. Its one route to module code takes `core` (`module_callback.rs:73`).

### Adapters (the device facets)

**Job.** The one place a device difference lives. A facet is the smallest trait that names what differs: not "the device", but "how a source page is laid out and turned". One impl per device, firmware glue only: an anchor call, a table read, a peer message. If two impls repeat a rule, the rule moves up into the service.

The rules are service-shape R1 to R6 (2.5), which is the authoritative text: no device `cfg` in behaviour; no default methods; static dispatch; a capability declared for what a device cannot do and a typed `Unsupported` for it; a contract suite per facet run against every impl. There are two adapter kinds (service-shape 2.3): a **device facet** where the sequence or meaning differs by device, and a **port seam** (`PatternFields`, `PassCounters`, `Fw`, `KeyRoutine`) where a service reads or calls firmware, with one firmware impl under `dks/` and one fake. The only device `cfg` of a service is the `pub use` alias in `dks/src/device.rs` (2.5 R1; 2.11 conflict 2).

```rust
// [read] services/sequencer: the facet that exists, and how the owner is generic over it
pub trait TracksFacet { fn device_id() -> u32; fn count() -> u32; }                         // tracks_facet.rs:16; impls Dt2Tracks, Dn2Tracks, StTracks
pub trait PatternFields { fn read(track: u32) -> Result<TrackFields, Status>; }              // pattern_fields.rs:21
pub trait PassCounters { fn pass(track: u32) -> u32; }                                       // pass_counters.rs:5
pub struct Sequencer<P: PassCounters, T: TracksFacet> { claims: SkipClaims, _device: PhantomData<(P, T)> }   // sequencer.rs:33

// [proposed] the catalogue of service-shape 2.6, one trait per concern
pub trait ParamStoreFacet { fn read(&self, track: u32, code: u32) -> i32;
                            fn write(&mut self, track: u32, code: u32, raw: i32); }      // narrows today's `Fw`; no defaults; `Unsupported` only for a declared capability, and none is declared for this one
pub trait SamplePoolFacet { fn load(..); fn check(..); fn peaks(..); fn peaks_window(..); fn play(..); fn free_frames(..);
                       fn tick(..); fn cancel(..); fn limit(..); fn detach(..); fn release(..); }          // replaces `Backing`
pub trait FxSlotsFacet { /* rows, claim, release, publish_page, retract_page, page_list_rebuild */ }        // fx-host-model s3
pub trait FxParamStoreFacet; pub trait FxRoutesFacet; pub trait FxLinkFacet;                                // `FxFacets` is a pure alias trait that only combines them (service-shape 2.10 decision 2)
```

A declared service import is an adapter too: the caller sees a trait (`ProjectSink`), the `dks` glue implements it over the `[[service_import]]` symbols, the tests implement it over a fake. A **soft** import whose provider is absent returns a typed `Err(NoProvider)` the caller shows; it never skips silently [inferred].

**May call:** `CoreApi` (interface C) and the L1 tables it names (`rows_info`, `RowTable`, the DSP link). **Calls nothing of the service**; it is called. **Selected by:** the build (a `pub use` alias under one cargo feature, `dks/src/device_tracks.rs`; every impl is compiled on every build so one host test runs them all), never at run time. **Cost:** a generic parameter, monomorphised for the one device a `.dks` is built for.

### The call rules inside a service

| Caller \ callee | Collection | Registry | Instance | Parameter model | Composition | Adapters |
| --- | --- | --- | --- | --- | --- | --- |
| **Root** | yes | yes | yes | yes | yes | owns |
| **Collection** | | | | | | |
| **Registry** | yes | | | | | yes (rows) |
| **Instance** | | slot lookup (read only; never `park` or `retire`) | | yes | register a page | yes |
| **Parameter model** | | | | | | |
| **Composition** | read order | | | format | | through `View`, `Surface` |
| **Adapters** | | | | | | |

An empty cell is a call that must not exist. Unload and attach are sequences the **root** runs over the parts (A5.2, A5.7); a part that needs another part's mutator to finish its own verb is a design error. Nothing calls the root. Parts do not hold each other: the root passes them in (`attach(core, &mut registry, &mut params, ...)`), so the borrow checker, not a convention, shows what an operation touches.

| Part | `CoreApi` (C) | L1 tables | Module code (L4) | Another service (A) |
| --- | --- | --- | --- | --- |
| Root | yes | no | no | no |
| Collection, Parameter model | no | no | no | no |
| Registry | settings only | through an adapter | no | no |
| Instance | yes | through an adapter | `ModuleCallback::call` only | through an adapter |
| Composition | only to enter module code (`call_module`; the hook-context entry, M5) | no | `ModuleCallback::call` only | no |
| Adapters | yes | yes | no | the import, as a trait |

### One component diagram per service

Drawing conventions: `[Part]` is a part; `->` is a call; `=>` crosses a layer; `(today)` marks code that exists, `(new)` a part or file the proposal adds.

**machines**

```text
 L4 machine module   init: dk_machine_add / _add_page / _page_add_param      callbacks: click action, page draw/event
        |  A (builder imports, dks/src/builder.rs)                                ^ ModuleCallback: click (M5); draw and event: decision 18
 +------v--------------------------------------------------------------------------+--------------------------------+
 | Machines<D>   root: Provider . Records . DspPart . Ticker . Describe . State     |  called by L2 through B        |
 |    |                                                                             |                                |
 |    +-> [Builder]      declare side: collection, lower, commit            build/   | (today, well shaped)           |
 |    +-> [Registry]     settle . check . mint . retire . park     assign.rs parking.rs check.rs carry.rs (M2)      |
 |    |       '-> [Collection] MachineList (Stock(n) | Digikit(slot)), PageList          list.rs native_page/table.rs  |
 |    +-> [Instances]    Machine(Slot): attach . detach . tick   (new) apply.rs unload.rs slots.rs declared.rs (M2,M3)|
 |    |       '-> plan / claim / publish (M3)                                                                        |
 |    +-> [ParamModel]   declare . spec . turn . format          steps.rs validate.rs + dkcontrols (M4)            |
 |    +-> [Composition]  PageTable . NativePage . Canvas . View . Surface . Content            native_page/ (today)  |
 |    '-> [Adapters D]   ParamStoreFacet . SourcePageFacet . RowsFacet . MachineTypesFacet . VoicesFacet . DrawFacet   dks/src/{fw,native,hooks}.rs|
 +----------------------------------------------------------------------------------------------------------------+
        |  C CoreApi: settings, rows_info, RowTable, DSP link, call_module                                    D = Dt2 | Dn2 | St
 L2 core / L1 tables (machine_types, page_rows) / L0 firmware (machine list getter, page draw, encoder turn)
```

**fx**

```text
 L4 fx module   init: dk_fx_add . dk_fx_set_routes (a Wish) . dk_fx_add_page . dk_fx_page_add_param(kind, role) . dk_fx_set_mix
        |  A
 +------v-----------------------------------------------------------------------------------------------------------+
 | Fx<D>   root: Provider . Records . DspPart . Ticker . Reentry . Describe          fx.rs (today, 115 lines)          |
 |    +-> [Builder]      CFx . CPage . CParam . Gate . lower . commit              builder.rs 695 -> 3 files (F1)     |
 |    +-> [Registry]     claim rows . wants . table check                            wants.rs dsp/mod.rs (F1)          |
 |    |       '-> [Collection] FxSlots (4 rows)                                                                         |
 |    +-> [Effects]      Effect(k): attach . detach . tick . value . set_value      (new, F2) over the 4 statics       |
 |    |       |-> Attachment(Placement) <- dkchain::Planner::place / swap  (static library)  routes: one spelling (F5) |
 |    |       '-> plan / claim / publish, undo in reverse (F3)                                                          |
 |    +-> [ParamModel]   shared with machines (F6)                                                                      |
 |    +-> [Composition]  FX page: stock rows by template today; native draw later (fx-host step 3)                      |
 |    +-> [Routing]      popup + reload wait state                                  routing.rs 504 -> 2 files (F1)     |
 |    '-> [Adapters D]   FxSlotsFacet . FxParamStoreFacet . FxRoutesFacet . FxLinkFacet    Sharc (dt2, dn2) | Peer later |
 +-----------------------------------------------------------------------------------------------------------------+
 L2 core (settings: fx/route/ID, fx/send/ID; dsp-link) / L1 tables (fx_param_rows, send_param_rows) / L0 kit array
```

**lfo, with the mod matrix as the later root**

```text
 L4 lfo-shape module  (one record: 32 samples)                                          L4 module  (a value action as a source, later)
        |  A                                                                                   |  A
 +------v------------------------------------------+       +----------------------------------v------------------------+
 | Lfo   (today, shapes only)                        |       | ModMatrix   (new root, later, A5.9; the one owner)         |
 |  +-> [Registry]   settle . check . mint . retire  |       |  +-> [Collection] LFO slots: Stock(0..2) | Digikit(3)         |
 |  |     '-> FirmwareIdAllocator (with machines): id->wave|       |  +-> [Registry]   Assignments (source -> track, param code) |
 |  +-> [Collection] Shapes (32, install/retire = L2)|       |  +-> [Instances]  Modulator: phase, rate, sync, depth       |
 |  +-> [Composition] tiles.rs (pure raster, L1)     |       |  |     '-> LFO collection is the SOURCE part, owns Modulators|
 |  |      '-> graph store (28x15 tiles, slots)      |       |  '-> [Adapters]  ModClock (tick) . ParamSink (offset) .     |
 |  '-> [Port seam] WaveWords . Waves . Wave (no facet)|      |                  ModStore (project data)                    |
 +---------------------------------------------------+       +-------------------------------------------------------------+
 shape math (interp) stays pure, shared by Shapes and the later Modulator                        [open] reads decide the sink
```

**samples**

```text
 L4 module (shot, ...)   dk_sample_pool_add . open . peaks . window . play ...
        |  A  (answer-at-once calls take the lock-free path; the rest enter the owner)
 +------v-----------------------------------------------------------------------------------------------------------+
 | Samples<D>  root: Provider . DspPart . Ticker                                   samples.rs                          |
 |    +-> [PoolTable]   lock-free cell: entries, status, path, token             table.rs 1-390 (today); exports -> exports.rs (S1)|
 |    +-> [Registry]    open_first . add . check . free                                                                  |
 |    |       '-> [Collection] Entries (16 per client)  (renamed from Tracks, S1)                                        |
 |    +-> [Instances]   Entry: tracks per client . PeakWindows . load phases       tracks.rs peakwin.rs store_pool/      |
 |    '-> [Adapters D]  SamplePoolFacet: Card | Store | Peer      (replaces `Backing` and `match` in 7 methods, S2)            |
 |                      Device (tracks.rs:347 -> own file, S1) . Writes (DSP link table writes)                            |
 +-----------------------------------------------------------------------------------------------------------------------+
 L2 core / L1 sample_pool_info (card adapter table) / L0 stock pool (DT2) | store on the card | peer (Syntakt)
```

**sequencer, with the overlays and the views**

```text
 L4 tool modules (mantra, track-solo)   dk_sequencer_skip_tracks . shape_claim . shape_mask . shape_release . on_pass(ModuleCallback)
        |  A
 +------v----------------------------------------------------------------------------------------------------------------+
 | Sequencer<P, T>   root: Provider . Ticker (pre_tick: PassClock::poll)                              sequencer.rs (today) |
 |   OWNED OVERLAYS (our state, never written into the pattern)                                                              |
 |    +-> SkipClaims -> Silence (Shared static, interrupt reads in a masked section)                                        |
 |    +-> TrackOwners . StepMasks (Shared static) . PassClock -> PassCounters   . ShapeLog                                  |
 |   PRODUCER (runs in the interrupt over statics; never enters the owner)                                                   |
 |    '-> TrigPipeline::run(core, &TrigBuild) -> Verdict:   [1 Silence] -> [2 Change::admit] -> [3 Repeat] -> [4 Create]    |
 |   VIEWS onto stock (no state beyond one snapshot)                                                                         |
 |    +-> TrigBuild  one builder call, decoded from the SiteFrame           (a view of the stock builder call)              |
 |    +-> PatternFields (read once) -> TrackLength      . TracksFacet (count)                                                |
 |    '-> later, as consumers arrive: TrigView (note records, M2) . Locks (a Change edit) . Transport                         |
 |   soft import (bake, 12.10):  ProjectSink -> project service       [open] first consumer of the service-surface rule      |
 +----------------------------------------------------------------------------------------------------------------------------+
 relay site (core) = the audio-track trig builder call, in the per-tick interrupt          L0 stock builder; Verdict::action
```

## A3. Modules and dependencies

### Module kinds and their owning service

A module kind is a **record kind owned by exactly one service** (`docs/plans/extension-model.md:39-40`). A new kind is one record kind plus one owner. Tool modules extend through surfaces (masks, shortcuts, claims), not records.

| Module kind | Records it writes | Owning service | What the owner does with them | Callbacks the module gives |
| --- | --- | --- | --- | --- |
| machine | PARAM, MACHINE, PAGE (native pages) | `machines` | mints a type number and rows, builds the page, assigns a voice row (DSP part) | click action, page draw and event |
| fx | EFFECT | `fx` | claims a page row, a send cell and a DSP row; owns the route | none today |
| lfo-shape | LFO_SHAPE | `lfo` | installs a shape in the wave table, draws its tile | none |
| shortcut or action provider | ACTION and key-binding records | `shortcuts`, the one action registry (shortcuts.md 8.8b; 8.17 [open]: a later plan section, not on this branch) | registers actions; binders map inputs to them | action command (`on`, `off`) |
| tool (mantra, track-solo) | none; builder calls | `sequencer` through its imports | claims tracks, publishes masks | `on_pass` |
| any module with samples | sample-pool calls | `samples` | pool entries, peaks, windows | pool completion fills |
| any module with project data | `.dkp` section | `project` | stores and restores project-scoped settings | none |

An action is not machines-owned. There is ONE action registry owner (in `shortcuts` today, moving out when a second binder arrives): a **binder** owns the bindings of one input kind (key chord now; MIDI CC, NRPN, note, encoder turn later) and maps an input to an action; a module offers actions through its header items and never calls a binder. A binder invokes an action on the UI task through one dispatch path; action ids are stable because user bindings name them. [inferred from the shortcuts session's review notes; the 8.17 section and `header_items` are not in this branch's `docs/plans/shortcuts.md` [open].]

### The three ways code connects

```text
 module -> service     interface A   SDK import (dk_machine_add ...) or a declared service-local import
 service -> service    interface A   declared import, hard or soft; the surface only
 service -> module     ModuleCallback kept by the service; the CORE enters the module
```

**Module to service (A).** A module's `init` calls builder imports resolved by the loader to a service export (`dk_machine_*`, `dk_fx_*`, `dk_sequencer_*`). The builder collects into scratch the loader lends for one load (`Records::scratch_bytes`, `begin`, `commit`, A5.2). A module that needs a service the SDK does not export declares `[[service_import]]` with the provider name, a minimum version and the symbols; the packer records a hard need and the loader links only to the matching provider (`docs/ARCHITECTURE.md:122`). The shipped user is the `local-ping` fixture and its consumer; the roles table also names fx's import of `dk_machine_glyph_set`, which is not in this branch's `services/fx` [open: it is on the design-system lane].

**Service to service (A), the service-surface rule.** Interface A already allows declared imports for cross-service calls (`docs/ARCHITECTURE.md:32`); the roles table says "never another service" (`:221`). The rule that reconciles them: **a service may import another service's declared, versioned surface (`[[service_import]]`, `surface.toml`), never its hooks, statics or anchors.** Two kinds of declared import:

| Kind | Behaviour | Mechanism | First user |
| --- | --- | --- | --- |
| **Hard** | the service refuses to load without the provider, at a minimum version | `[[service_import]]` today; the key-binding needs patchkit writes (shortcuts.md 8.8b) | none today [read]: no service imports another service. The symbol `dk_machine_glyph_set` exists nowhere in `services/`, `sdk/` or a `module.toml`; fx draws glyphs through `dkrt_svc_bitmap` (`services/fx/dks/glyph.rs:5`). The roles-table line that names it as an exception is stale (see the findings to fix, Open items) |
| **Soft** | never refuses; used if loaded; a missing provider is a typed refusal the caller shows | optional imports, **positional**: appended at the end of the import list | the sequencer's bake through the project service (sequencer-change 12.10): the sequencer and mantra work without `project` |

Provided imports bind by name (order free); optional imports are positional. Bake is the first user and is not speculative. In code the import is an **adapter**: the logic crate sees a trait, the `dks` glue implements it over the symbols, tests give a fake (A2).

**Service to module (callbacks).** "Services decide when and which module callback runs; only the runtime core enters module code" (`docs/ARCHITECTURE.md:144-148`). A service keeps a `ModuleCallback` (`runtime/core/abi/src/module_callback.rs:13`) and calls it with `call(core, index)`, which goes through `CoreApi::call_module(owner, generation, f, arg, index)` and nothing else. The core (`ModuleCall`, `runtime/core/src/rs/src/module_call.rs`) makes the module the running source for the call (its logs and builder calls carry its name; a crash is blamed on it) and restores the earlier source afterwards. A callback holds the load generation of its owner's record, so a module that took the slot of the one that gave it never runs the earlier module's code. Callbacks run on a task, never in an interrupt hook (a hook queues, the service's tick fires). A service drops a module's queued calls and state in `detach`, before the module's image goes.

Two services use it (`shortcuts`, `sequencer`: `sequencer/src/pass_clock.rs`, `sequencer.rs:129-137`). **`machines` does not** [read]: a click runs `core::mem::transmute(self.callback as usize)` then `call(arg, track)` (`services/machines/src/slots.rs:48-62`) and a native page calls the module's `draw` and `event` through `transmute(page.draw() as usize)` (`services/machines/dks/src/native.rs:398-433`). Those calls enter module code from the service, not the core, and bypass the running-source and generation checks. The click path (A5.3) fits the existing `ModuleCallback`: it runs on a task. **Draw and event do not**: `ModuleCallback::call(core, index)` goes through `call_module(owner, generation, f, arg, index)` (`core_api.rs:116`) and is task-only ("never from a hook", `module_callback.rs:4,72`), while the module's page draw `(arg, canvas, state)` and event `(arg, event)` run synchronously inside the firmware draw and turn hooks (`native.rs:398-433`). M5 is a drop-in for the click only. For draw and event it is an open design decision (decision 18), with two options: (a) a new synchronous `CoreApi` entry for hook-context module calls, so the core still enters module code, with the owner and generation check, in hook context; (b) a documented, owner-checked exception in the service. **Recommended: (a)**: the rule protects unload safety, and the owner and generation checks are why the core must be the one entering module code. Cost [inferred]: one extra call per page draw and per event, the same checks a task call makes; a small code addition in the core and 0 resident, to be measured against the decision 13 budget. Whether `ModuleCall::run`'s source switch is safe in hook context is [open].

### Shared static libraries

| Library | What it holds | Linked by | Rule |
| --- | --- | --- | --- |
| `packages/dkcontrols` | `TurnCurve`, `TurnStep`, `KnobMotion`, `SettleClock`; later the design system's pure interaction behaviours (`ListCursor`, `DialogResult`, `PagePeek`, `TextField`, `SidePanel`, `ControlEvent`, draft PR #1232) | `machines` now; `fx` at F6; UI callers | no dependencies (`packages/dkcontrols/Cargo.toml:13-14`); knows no canvas or UI type |
| `packages/chain` (`dkchain`) | `Route`, `Wish`, `Placement`, `Planner`, `Chain`, `Slots`, `Refusal`, loader | `fx` from F5 | the only `LEAF_CRATES` entry (`tools/nx/layercheck/leaf-crates.mjs:7`); imports no repo crate |
| `services/rows` (`dkrt-svc-rows`) | `RowTable`, `rows_info`, builder helpers `Gate`, `fail`, `find`, `put_text`, `len_of` | `machines`, `fx`, `lfo` | holds no live state of its own; shared live state (reserved rows) has one named owner per table |
| `services/bitmap` (`dkrt-svc-bitmap`) | glyph table, blit, graph publish | `machines`, `fx`, `lfo` | one drawing implementation |
| `packages/dksample` | WAV, native sample format, hashing | `samples`, host tools | one implementation per format |

A leaf crate is created at the second real use, never before (decision 2). Its home is "compiled into L3"; it has no provider identity and no lifetime.

**Pure-library rule** (service-shape 7.2, 7.3, 7.5). A pure library (`packages/dkcontrols`, `packages/chain`) has no dependency on a repo crate, no `dkrt-abi`, no statics, no device name and no firmware layout; every input is an argument. A shared library (`services/rows`, `services/shared`) may know `dkrt-abi` and `dkrt-sdk` and take `core: &C`, owns rules and not state, and has no provider identity, hooks or `dks/`. `services/bitmap` is a pure library that sits under `services/` (decision 24).

### Registries own identity, the chain owns placement

This is the one statement of the rule; other docs link here.

| Owner | Answers | Changes |
| --- | --- | --- |
| A service's registry (`MachineRegistry`, `ShapeRegistry`) | "What is this, and which firmware number does it have?" Also for a member that is not loaded | as modules load and unload |
| The chain (`dkchain`) | "Where in the audio can it go on this device?" Fixed device data, immutable after `Chain::build` | never at run time |
| The runtime | "Is it loaded, and can it unload?" It is already the one shared registration path: a module file declares records, and the runtime hands each record to the service that owns its kind (the `Records` trait, `runtime/core/abi/src/provider/parts.rs:15`) | at load and unload |

Nothing registers through the chain. Three reasons: LFO shapes, sequencer features and shortcuts are not in the audio path; the chain is constant while registries change as modules load; and one central owner would couple services that are separate today.

**Extension rule.** A kind of module that processes audio may later name the stage it belongs to (a machine at the voice stage, a filter machine at the filter stage) and ask the chain whether the device has it. Add this only when a second kind needs a placement choice; today only fx has one. Likely triggers: filter machines or a per-track insert (decision 27).

### Who may call whom

| Caller \ callee | Module (L4) | Service (L3) | Core (L2) | L1 tables | Firmware (L0) | Static library |
| --- | --- | --- | --- | --- | --- | --- |
| **Module** | no (a module never calls another module; it goes through a service) | A: SDK or declared import | A: core imports of the SDK | no | no (never names an anchor, layercheck rule 3) | linked statically, the SDK |
| **Service** | `ModuleCallback::call` via the core only | A: declared import, hard or soft; never hooks, statics, anchors | C: `CoreApi` only | through an adapter (`RowTable`, `rows_info`) | via `dk_fw_*` imports in the `dks` glue; never in the logic crate | link |
| **Core** | `ModuleCall::run` (the one entry) | B: `ProviderRow` parts, hooks and fills | itself | platform interface | via `platform.rs` and `fw.rs` only | link |
| **L1 platform** | optional `dk_app_*` symbols for apps | none (rule 10: names no service) | exports | itself | hooks, anchors | link |

Layercheck checks the rows it can see (`docs/ARCHITECTURE.md:229-259`: roles, sources, objects, arrows inside the runtime, the boundary, de-naming). The rows it cannot see today, and that this document asks to be checked when the move that creates them lands: a service logic crate imports no `dk_fw_*` symbol; a service crate that links a facet impl for a device it is not built for fails the build (service-shape E1 to E5); a module never enters module code from a service (M5).

### Enforcement: what holds each boundary

service-shape section 8 gives the details (template, service-check, ast-grep rules, contract suites, `check:layers`); the table here says which contract sits at each boundary and what holds it today.

| Boundary | Contract | Enforced today by |
| --- | --- | --- |
| Module → service (A) | sdk/decl TOMLs and generated headers | module:check / service-check equal to sdk/decl; load-time admission; declared imports only |
| Runtime → service (B) | Provider, Records, DspPart, Ticker, Describe (dkrt-abi), versioned part tables | compiler; provider contract suite per service crate |
| Service → runtime (C) | CoreApi | check:layers; FakeCore |
| Layer direction | ARCHITECTURE.md | check:layers, Cargo, oxlint |
| Service → device | *Facet traits, no defaults | ast-grep E1-E5, facet contract suites (only TracksFacet built) |
| Service → service | none today; proposed declared imports | same as A (proposed) |

The gaps are proposed moves, not built: a `no-module-fn-call` rule, which gates on M5 and decision 18 (a service that transmutes and calls a module pointer, `services/machines/src/slots.rs:55-60` and `dks/src/native.rs:409-433`, is the baseline); and the provider contract suite on Syntakt (each service's contract runs the devices in its `[targets]`, not a hand filter such as `services/lfo/tests/contract.rs:216`; service-shape 8). Service → device rows rest on E1 to E5, which do not exist yet (2.10). The proposed lint rules and their steps are decision 25.

## A4. Owned objects and views onto stock

The firmware owns the project, bank, pattern, trig, p-lock, kit and Sound. Our code owns what digikit adds: modules, machine types and rows, effect records, chain placements, LFO shapes, shortcuts, the sample pool, `.dkp` data, the card store and the device facts [read, code study]. Every noun is one of two kinds.

- **Owned by us.** One owner type holds the state, private, with verb methods: a `Registry`, a `Collection` member, an `Instance`, a pool entry.
- **View onto stock.** A facet trait with narrow typed reads, implemented per device over port values. It keeps no state beyond one snapshot and writes only through stock setters.

The pattern already works. `PatternFields::read` takes the pattern pointer once and reads four fields from that one record, so a pattern swap between two reads cannot give a torn answer (`services/sequencer/src/pattern_fields.rs:21`, implemented in `services/sequencer/dks/src/pattern.rs:36-61`), and `TracksFacet` is the same shape (`tracks_facet.rs:16`, #1235). Where the rule is missing, each consumer repeats the kit and Sound address arithmetic: core (`runtime/core/src/rs/src/stock_kit.rs:11-28`), the fx service (generated `kit_ptr` and `array_off`, `services/fx/src/fxpage/tables.rs:7-20`, plus `fxsend/layout.rs:17` with a firmware constant), a regression test (`tests/regression/runtime/fx-track-ui.ts:45-65`) and a Python helper with DT2-only literals (`tools/control/emu_session.py:919-920`).

**Rejected: a full domain model** (Pattern, Trig and Kit types in our code). It would be a second copy of stock state with no consumer, and the DN2 and Syntakt layouts are mostly unread [open]. What would change this: a feature that must hold stock state across a pattern swap, or own a serializer.

### Who owns what

| Noun | Owner type | Crate | Kind | Part |
| --- | --- | --- | --- | --- |
| Module registry, record kinds | registry walker; one owning service per kind | `runtime/core`; services | owned | L2 mechanism, L3 meaning |
| Machine, parameter, page | `Machines`, `RowTable` | `services/machines`, `services/rows` | owned | Registry, Instance, Composition |
| Effect record, attachment | `Fx`; `Effect`, `Attachment` (new) | `services/fx` | owned | Instance |
| Route, placement, wish, planner | `dkchain::{Route, Placement, Wish, Planner}` | `packages/chain` | owned (pure) | static library |
| Knob turn rule, UI interaction behaviours | `TurnCurve`, `KnobMotion`; `ListCursor`, `DialogResult`, `PagePeek`, `TextField`, `SidePanel`, `ControlEvent` (draft PR #1232) | `packages/dkcontrols` | owned (pure) | Parameter model |
| Machine page composition | part of `Machines` (app-level, built from UI components) | `services/machines` | owned | Composition |
| Waveform fetch and retry rule | status classes in, actions out (ask for window, show NO DETAIL, show peaks) | `services/samples` logic, a leaf crate at the second use | owned | Registry/Instance of samples |
| Waveform zoom feel | `KnobMotion` with a device-data curve | `packages/dkcontrols` | owned (pure) | Parameter model |
| LFO shape | `Lfo` (shapes) | `services/lfo` | owned | Collection, Registry |
| Mod matrix (`Modulator`, `Assignment`) | one owner: the mod matrix (shortcuts.md 8.17 [open]); parts new | `services/lfo` or a successor [open] | owned | root of a new service |
| Trig pipeline, step masks, pass clock, track owners | `TrigPipeline`, `StepMasks`, `PassClock`, `TrackOwners` | `services/sequencer` | owned overlays | producer, Registry |
| Shortcut, action | the action registry owner (one) | `services/shortcuts` | owned | Registry |
| Pool entry | `Samples` (`Tracks` renamed `Entries`) | `services/samples` | owned | Collection, Instance |
| `.dkp` data | `ProjectService` | `services/project` | owned | root |
| Card store | store format | `dkrt_sdk::store` | owned | L2 |
| Device facts | data files; one reader per language | `devices/*.toml` | data | data |
| Pattern fields, track record | `PatternFields`, `TracksFacet` | `services/sequencer` | **view** | Adapters |
| Trig, p-lock, condition, play state | views, arriving with a consumer | `services/sequencer` | **view** | Adapters |
| Kit, Sound | `KitView`, `SoundView` over `ParamStoreFacet`, `FxParamStoreFacet` | one generated layout beside `DeviceProfile` in `dkrt-abi` | **view** | Adapters |
| Project, bank, song, tempo | no type; an index type or a port anchor at first use | none | none | none |

### The collections principle

Most of what a service shows is a **list whose members some come from the firmware and some from us**: the machine list, the FX slots, the LFOs of a track, the pages of a machine, the pool entries. The principle: *each such list is a Collection with one interface; each member is backed by stock or owned; changing who owns a member swaps its backing and nothing above the Collection changes.*

| Case | Backing today | Backing after | What callers see |
| --- | --- | --- | --- |
| machines (module machines among stock types) | `Origin::Digikit` members inserted by `order(stock, positions, first, list)` (`list.rs:16`) | the same | the same list |
| Syntakt SRC pages beside the DT2 and DN2 native pages | two code paths (the `source_key` click against the `native_page` hooks, `services/machines/dks/module.toml:105-226`) | one `PageList`, two impls of one facet | one page list |
| FX slot: a stock effect replaced by an owned one | the effect is column `k` of four statics | `Effect(k)` over `Origin::Digikit`; the stock slot is `Origin::Stock(n)` | `slot.attach`, `value`, the same |
| LFO 4 beside the stock 3 | does not exist | `Origin::Digikit(slot)` in the LFO collection | the page asks for "the LFOs of a track" |
| Sample entry: card pool against the store | `Backing::{Card, Store}` with a `match` in 7 methods (`backing.rs:17-148`) | `SamplePoolFacet`, one impl per backing | the module's `dk_sample_pool_*` calls |
| Tracks | all stock | all stock, with owned overlays | unchanged |

This is why the design is **versatile**: adding an owned LFO or moving an effect from stock to owned is a backing change plus the parts that already exist, not a new path through the service. It is also why it is **cohesive**: the interface of a collection is one place a reader learns.

### Producers

An LFO, an envelope, a generator and the trig pipeline have one shape. Each is an **owned producer**:

| Part | Meaning |
| --- | --- |
| Function | a pure rule over a phase or step: shape math, generator pattern, a trig pipeline stage |
| State | owned: phase, depth, pass counters, per-track claims |
| Clock facet | where the tick comes from: the UI loop, the sequencer pass, a DSP block |
| Sink | where the value goes: a parameter view (`ParamStoreFacet`) or a pipeline stage |

The sequencer follows it. `TrigBuild` is a **view** of one stock builder call (`services/sequencer/src/trig_build.rs:28-46`), not a producer; the producer is `TrigPipeline`'s stages. The owned parts are `TrigPipeline` and the overlays `StepMasks`, `TrackOwners` and `PassClock`. "Overlay only" (sequencer-change decision 5: rules never write the pattern) is the owned-versus-view rule. Data reaches resident code the way mantra does it: written from a task, applied by resident code. Trig and lock views have planned consumers (M2 note edits, bake 12.10, the LEDs 12.5), so they arrive as views in `services/sequencer` at that time, still not a domain crate.

Agreed with the sequencer session: the Syntakt track length becomes a declared `[capabilities]` entry at facet step 4, with `E_NOT_FOUND` only as a guard and 16 as the fallback from device data (the values are declared for dt2 and dn2 only, `ports/fw/sequencer.toml:148,211`; plan 12.1 chose `E_NOT_FOUND`, which conflicts with service-shape R3). The Syntakt FX track is `TracksFacet` data. Repeat and Create anchors are dt2-only (`ports/fw/sequencer.toml:74-90`): one capability per Repeat and Create stage.

### Room for what we do not own yet

| Concept | Future slot | Through | Avoid now |
| --- | --- | --- | --- |
| Bank | none (addressing) | an index type in the pattern view | keying our data by pattern RAM address |
| P-lock | sequencer `Locks`, part of Change edits (M2), not its own pipeline stage (overlay; writes via bake) | `PatternWriteFacet`; parameter identity by code | identifying parameters by page position |
| Trig condition | sequencer `Change` rule words | stock state as a read-only view | calling the stock evaluator (sequencer-change 2.3, pass counting) |
| Kit contents | `KitView`, `SoundView` | `ParamStoreFacet`, `FxParamStoreFacet` | new raw `kit_ptr` walkers; undeclared use of kit spare bytes |
| Play state, tempo | sequencer `Transport` view | port anchors (dt2-only today) | "transport" meaning upload in new code |

### One owner for each duplicate

| Duplicate | Owner | Note |
| --- | --- | --- |
| Route (six spellings: `dkchain::Route`; fx flags and constants `fxsend/layout.rs:4-6`, `fxsend/route.rs:11-48`; `sdk/decl/page.toml` `DK_ROUTE_*`; `DkEffectRow` masks `dkupload-core.ts:834-843`; `sharc-rig-kit/src/fx.ts:66-67`; `workbench-core/src/calibration/effects.ts:4`) | `dkchain::Route`; fx links `dkchain` (chain P3); TS constants generated into each consuming package | `sharc-rig-kit` depends only on `@digi/signal`, so it gets a generated file; no `chain.gen.ts` exists yet |
| Kit and Sound layout | one generated layout plus one `locate` beside `DeviceProfile` in `dkrt-abi`; a leaf crate at the first consumer outside the runtime | TS reads through the parameter observer, not memory walks |
| Track count | `[digikit] tracks` only | remove the literals `fx.ts:51` and `fxsend/layout.rs:10` |
| "Track" for a pool entry (`runtime/core/sdk/src/sample_tracks.rs:1`: "the code still says track for an entry") | rename the Rust internals to `Entry`; no SDK symbol changes | S1 |
| Device-facts readers (four, no shared validator, `docs/design/device-data.md:36-49`) | one Rust reader crate (the `dkports` pattern) for patchkit and the emulator; `@digi/devices` the one TS reader; Python RE-only | `workbench-devices.ts:1-3` keeps workbench facts out of `devices/*.toml` on purpose (every device test keys on those files): leave it |
| Parameter model (kinds, range, turn, text) in `machines` and `fx` | `dkcontrols` + `dkrt_svc_rows::builder` | F6 |

The glossary, the per-device difference table and the signal paths are in the Appendix.

## A5. Code paths and lifecycles

Notation: `A -> B: fn()` is a call; indented lines are inside the callee. `[read]` names a function that exists on this branch with its file; `(new)` is a function or part this proposal adds; `(today)` marks the code the new step replaces. The participants are `L1`, `L2`, the service root `S`, its parts (`Registry`, `Instance`, `Param`, `Comp`, `Adapter`), `M` (a module) and `FW` (stock firmware).

### A5.1 Boot and service start

```text
 L1 installer (core/expansion)   at reset: copies patched-in code, installs the platform hooks (boot, UI loop, MIDI)
 FW  ui_loop hook -> L2 boot::run(env)                                   [read] runtime/core/src/rs/src/boot.rs:182
   L2: reads the selection, decides the level (safe mode: no package loads, entries keep their stock fallback)
   L2: stage 1 (system package) -> load_package, start_package           [read] ARCHITECTURE s"Stage 1"
   L2: PackageGraph orders the packages from their header tables: services come up before consumers; a refused package skips its dependents
   for each SERVICE package, in graph order:   place, link, start, claim, install, activate, attach
       L2 -> S: Provider::declare(&mut Declarations)                     resources and entries checked against the header
       L2 -> S: Provider::start_in(core, &mut slot)                      state made IN PLACE, never moves again
           S: (new) builds its parts in the slot: Registry::new, Collection::new, ParamModel::new, ...
           S: Adapter::start(core)  fails loudly on a device without an impl (E_REG_DEVICE, E_NO_REGISTRY, E_NO_DSP)
       L2: installs hooks and slot fills (relay site, direct hook, platform-table rows) for the service
   once every service of the selection is up and no module is loaded:
       L2 -> S: Provider::settle(core, &SettleCtx)                       [read] machines.rs:456  once per boot
           S -> Registry::settle: plan sticky type numbers; read settings key `machines.types`
   for each MODULE of the selection: A5.2
 every UI pass:
   L2 -> S: Ticker::pre_tick(core, phase)      outside the owner (sequencer: PassClock::poll, EARLY)
   L2 -> S: Ticker::tick(core, phase)          inside the owner, phases EARLY .. LATE (fx: LATE polls pages and routing)
```

What this shows: **start is one entry per service, state is made in place, and a device without an impl fails at start with a typed code,** which is service-shape R3 applied: today `Sequencer::start_in` already refuses a core whose device is not the facet's (`sequencer.rs:160-167`).

### A5.2 A module loads and registers

```text
 L2 PackageManager (load of a module) -> Loader                             [read] package/loader/{check,load,commit}.rs
   Loader: check head, imports, body                                      refusals are named; nothing is placed yet
   for each record kind the module writes:  owner = the service of the kind (one)
       L2 -> S: Records::validate(kind, bodies, report)                  [read] pure; also run by `patchkit records --check` with no device
       L2 -> S: Records::scratch_bytes(core, &keys) -> usize             pure over the module's header counts
   Loader lends a scratch block; places the image; links
       L2 -> S: Records::begin(core, module, &keys, scratch)             S lays its collection over the block
   L2 runs the module's init (ModuleCall: the module is the running source)
       M -> S: dk_machine_add / _add_page / _page_add_param ... (A)      builder calls; the Gate keeps the first error, later calls get the placeholder
   L2 -> S: Records::commit(core, module, &ModuleCommitCtx)              PREPARE, WRITE, DECLARE passes: collection lowered to records
   L2 -> S: Records::check(core, step, &CheckCtx)                        validation over the block the services wrote; writes nothing
   L2 -> S: DspPart::check_sections / check_rows / check_types / admit / claim ... loaded      [read] parts.rs:56
   for each provider the module needs, in table order:
       L2 -> S: Provider::attach(core, &Consumer)                        rows are reserved here
   for each record in file order:
       L2 -> S: Records::apply(core, kind, body, &Consumer)
           S: (new) Registry::check(cand)        -> Err(Refusal): the whole module is refused, S undoes via detach
           S: (new) Registry::mint(rec)          -> Slot                  number and row; same key, same Slot
           S: (new) Instance::attach(slot, ..)   plan / claim / publish   (A5.8)
           S: (new) Collection::insert(at, Origin::Digikit(slot))
```

What this shows: the loader and service **already split a load into pure steps (`validate`, `scratch_bytes`, `check`) and effectful steps (`begin`, `commit`, `apply`)**. The proposal puts the same split inside `apply`: `check` and `plan` write nothing, `claim` is undoable, `publish` cannot fail. A refused module leaves the service as it found it, and `detach` for a consumer attached in part is a no-op (contract suite case 3, TESTING "Service contract suite").

### A5.3 Placing a machine on a track: mint, attach, callbacks

Two things happen at two times, and only the first is ours.

```text
 (1) MAKE THE MACHINE AVAILABLE   at module attach, from A5.2
   S: Registry::mint(machine record)    -> Slot       sticky type number from `machines.types` (assign.rs); a MISSING placeholder if parked
   S: Instance::attach(slot, ..)                      writes the machine, page and parameter rows through `RowsFacet`
   S: ModuleCallback::of(core, owner, f, arg)         [read] module_callback.rs  keeps the click action of a row (record applied at load)
   S: Collection: the machine list now holds Origin::Digikit(slot) at its position (list::order, list.rs:16)

 (2) THE USER PLACES IT           stock firmware, on a track
   FW: machine list getter -> hook dks_list_getter(slot)             [read] dks/src/fw.rs:259  builds the list from rows and stock order
   FW: selects type n for track t: writes the Sound's machine byte     STOCK write; we hold no per-track Machine state [inferred]
   FW: page count / descriptor / draw hooks -> dks_native_page_count, dks_native_descriptor, dks_native_draw     (A5.5)
   FW: a click on a module row -> hook -> Slots::queue_click(view, code, track)      [read] fw.rs:150
   L2 UI pass: Ticker::tick -> click_tick -> m.take_click()   then OUTSIDE the owner:
       (today)  Click::run()  transmute(callback) ; call(track)                    [read] slots.rs:48-62   enters module code from the service
       (M5)     ModuleCallback::call(core, index) -> CoreApi::call_module -> L2 ModuleCall::run -> M's action(track)   fits: the click runs on a task
   M: action may call dk_machine_param_get / _set (A): they enter the owner, which is idle again
```

What this shows: **a service never enters module code itself.** The instance decides when (the click was queued by a hook and taken on the UI task); the core calls. Part (2) is firmware behaviour we observe through hooks and tables; saying more about what the firmware does on placement is [open] until a read supports it.

### A5.4 A knob turn on a module page: hook, service, parameter model, storage

Today (`[read]`):

```text
 FW encoder event -> hook dks_page_turn(view, ev)                        [read] services/machines/dks/src/fw.rs:179
   S: DK_SVC_OWNER.with(|m| m.clicks().page_turn_input(view, ev))        ends the click flow (owner)
   Comp: crate::native::turn(view, ev)                                   native page handler, OUTSIDE the owner; consumed => return 1
   row_turn(DkFw::new, view, ev)                                         [read] fw.rs:197
     decode ev: enc = word(ev,0xc)-1 ; counts = word(ev,0x10) ; coarse = byte(ev,0x14)       <- firmware layout in service glue
     step 1  owner: m.has_rows ;  Fw: leaves_turn_to_stock, param_code(view, enc)
     step 2  owner: m.row_range(code)             = Steps::range                              [read] steps.rs:51
             Fw: view_track, object(view, code, track), page_value(view, code)
             owner: m.row_turn(code, counts, coarse, now)  = Steps::turn -> dkcontrols::KnobMotion::turn   [read] steps.rs:56
             Fw: store(obj, code, raw, track)     the stock setter: value, p-lock, LFO and CC routing, save
```

Proposed (M4, facet step 1):

```text
 FW encoder event -> hook (asm)                                           firmware glue only
   Adapter: decode(ev) -> TurnInput { counts, coarse } , enc            the ONLY place that knows ev+0xc, +0x10, +0x14
   S: Machines::on_turn(core, &input, &impl View) -> Turned              (new) host-testable over a fake View and FakeCore
        Instance: code = SourcePageFacet::param_code(view, enc) ; range = ParamModel::spec(code)
        ParamModel::turn(code, input, now) -> Option<raw>                the rule (dkcontrols), no firmware type in sight
   Adapter: ParamStoreFacet::write(track, code, raw)        storage stays stock; the stock path keeps every row we do not own
```

The turn rule is the same arithmetic on every device. The change moves **where each piece of knowledge lives**: the event layout in the adapter, the rule in the parameter model, the storage behind the facet. The fx knob has no turn path of its own today (stock float knobs); fx-host step 4 gives it one through the same `ParamModel::turn` if the encoder anchor is found [open].

### A5.5 A page draw

```text
 FW view draw -> hook dks_native_draw(view, canvas)                     [read] dks/src/native.rs:479
   Adapter: fw_page(view) -> (View, Option<NativePage>)                 read from the firmware BEFORE the owner is entered
   Comp: PageTable::selected(&view) -> &NativePage                      [read] native_page/table.rs:149
   Comp: draw_page(page, v, surface, stock, clipped, content) -> Draw    [read] native_page/paint.rs:67 ; 0 resumes the stock draw, 1 drawn, 2 overlay
       Content::draw(page, state, canvas)                               [read] view of the module's draw callback:
           (today) transmute(page.draw()) ; f(arg, canvas_bytes, state_bytes)       native.rs:398-420   enters module code
           (M5, decision 18)  NOT a drop-in: `ModuleCallback::call` is task-only (`module_callback.rs:4,72`) and this runs in the draw hook.
                      (a) recommended: a new synchronous CoreApi entry for hook-context module calls; the core checks owner and generation and enters; canvas calls come back through dk_canvas imports
                      (b) a documented, owner-checked exception in the service
       Canvas<S>::text / fill_rect / blit  ->  Surface::text, ...        [read] surface.rs ; FwSurface = stock draw routines
   an overlay page: dks_native_overlay(view, canvas) after the stock draw
```

The draw runs in the firmware's UI task with the owner idle; it takes no allocation (`CLIPPED` and `BITMAP`, about 6.8 KiB of statics). A fake `View` and `Surface` run it on the host (`native_page/fake_firmware.rs`).

### A5.6 An FX route switch, insert and send

Today `[read]`: a pick **reloads the module**.

```text
 UI: SETTINGS row FX ROUTING -> Ui callback -> Routing event (Reentry queue)           [read] routing.rs, dks/src/ui.rs
   S: Routing::pick_effect -> the routes the effect may take now (fxsend::effect)
   S: Routing::pick_route(core, ui, index)                                              [read] routing.rs:278
        fxsend::save_route(core, row, route)       settings `fx/route/<module id>` FIRST
        CoreApi::live(LIVE_RELOAD, module_path)    queue the reload of the effect's module        (E_BUSY: write the old value back)
   L2 reload job: CHECK -> QUIESCE -> UNLOAD -> LOAD -> DSP -> DONE                     [read] ARCHITECTURE s"Package lifecycle"
        UNLOAD: DspPart::clear (row's pc to "free": the chain skips it) ; Provider::detach -> fxpage::remove, send cell released
        LOAD:   A5.2 -> fxpage::apply (page row, kit seed, list, fxsend::apply_row: route read from settings, cell leased)
   S: Ticker::tick(LATE) -> routing::poll -> poll_job: the toast when the job ended
```

Proposed (F2 to F5, fx-host steps 1 and 2): the route is a **Placement** the planner decides, and a change is one verb.

```text
 UI -> Routing::pick_route(index)
   Effect::set_route(core, f, Route::Send) -> Result<(), RouteRefusal>
       Planner::swap(&chain, &placement, route)          [read] packages/chain/src/planner.rs:66 -> Placement (effect, row, cost unchanged)
       Attachment::attach(placement)                      idempotent: same Placement is a no-op; different = detach then attach
           plan:    FxRoutesFacet::cells(), routes()      does the device have a send cell? (a refusal is the visible one, A5.8)
           claim:   FxRoutesFacet::attach(row, Route)     one resource; its undo = detach(row)
           publish: FxLinkFacet::push(row, ..) ; settings fx/route/<id> saved LAST
   no module reload                                       [open] the model allows it; the DSP side of the swap is unread
```

The route has six spellings today (A4); the proposal has one, `dkchain::Route`, generated into the TS consumers. **What is [open]:** whether a swap can skip the module reload; if not, the proposal still removes the six spellings and the hand mapping, and the reload stays.

### A5.7 A module unloads: detach, park, carry

```text
 L2 PackageManager (unload of a module)  consumers first, then the target, then orphan services nobody depends on   [read] ARCHITECTURE s"Package lifecycle"
   L2 -> S: DspPart::clear(core, module)        voice or effect row freed first (machines: the row is parked as a placeholder, the number held)
   L2 -> S: Provider::detach(core, consumer)    IDEMPOTENT; also for a consumer never attached or attached in part
       machines (today): unload::remove(core, reg, owner, parking, clicks, glyphs, pages)   &       fx (today):       routing.effect_gone(owner) ; fxpage::remove(core, owner)             [read] fx.rs:74-80
       sequencer:        SkipClaims::release ; PassClock::forget ; TrackOwners::release -> drop_track   [read] sequencer.rs:170-178
       lfo (today):      graph::retract (picture FIRST), shapes::free, wave::sync_range         [read] lfo.rs:145 (order matters; L2 gives it one owner)
       (new, all)        the ROOT orchestrates, in this order: Instance::detach(slot) -> Registry::park(slot) (the number is held) or Registry::retire(slot) -> Collection::remove(member).
                         Instance never calls Registry or Collection mutators; the root passes each part in
   the module's image is freed; ModuleCallbacks the service kept are dropped BEFORE this point (detach drops them)
   a callback the core still holds is refused by generation (E_NOT_FOUND), never run
 service RELOAD (a new .dks version):  old S: State::export(core, out)  ->  runtime holds the bytes  ->  new S: State::import(core, Some(bytes))
       machines: Carry (sticky map)   fx: none, knob values stay in the kit array, route and send in settings   [read] fx.rs:73 comment
```

What this shows: unload is the mirror of attach, and **two places had to agree on an order** (lfo: picture before table on detach, published last on apply). One `Instance::detach` per part gives the order an owner, so a host test can assert it.

### A5.8 A failure mid-apply rolls back

Today (fx, `[read]`): an apply is a walk of seven jobs ending in two calls that cannot fail back.

```text
 Records::apply -> fxpage::apply(core, owner, body, glyphs)             [read] fxpage/apply.rs:14
   decode, lease parameter rows, write the page row, seed the kit, ... s.owner[k] = owner       (:118)  <- owner set BEFORE the last steps
   rebuild_list(core, inf)                                                                      (:119)
   fxsend::apply(core, k, owner, tab) -> apply_row: release, routes_of, claim_cell ...
        the table refuses the row:  s.row[c] = 0 ; s.cell[k] = 0 ; s.route[k] = 0 ; used -= 1 ; release_cell      [read] fxsend/apply.rs:126-133
        => the effect stays on the master; NOTHING is shown, the apply returns OK                  (silent downgrade)
```

Proposed (F3, M3):

```text
 Records::apply -> Instance::attach(core, rec, at)
   plan(rec)    -> Plan                  reads only; Err => nothing was written
   claim(&Plan) step 1: lease parameter rows        undo[0] = give_back_knob_rows
                step 2: claim the page row          undo[1] = release page row
                step 3: claim the send cell         ... FAIL (refused by the table)
                  => run undo[1], undo[0] in reverse ; return Err(Refusal::NoSendCell)      state == state before plan
   the root maps Refusal to a Status ; the module's load is refused ; S::detach is a no-op for it
   publish(UndoLog): list rebuilt, glyphs registered, owner word LAST     cannot fail
```

The visible change is the refusal: where fx silently kept an effect on the master after the table refused a send cell, the load now fails with a named status and the module shows as unavailable (decision 15). It is the one behaviour change in the migration that a user can see; everything else keeps today's outputs.

### A5.9 The extra LFO (future; every step [open] until the reads of Part C)

An LFO of our own is owned by us: the stock slots are fixed per track in the Sound [inferred]. The shape is the producer of A4: function, state, clock facet, sink.

```text
 owner: ModMatrix root (the ONE owner, shortcuts.md 8.17 [open]) ; LFO collection = its source part ; Assignments + sink = its root's
 create:  user or module  -> ModMatrix::assign(source: Modulator, target: (track, param code)) -> Result      Registry::mint
          Modulator state (rate, sync, depth, phase) saved in PROJECT DATA unless spare kit bytes are proven safe [open]  -> ProjectSink (soft import)
 run:     tick source -> ModClock::on_tick(core, phase)                          [open] UI loop, sequencer pass or a DSP block: decided by the read
            for each Modulator: value = Shape::interp(phase) * depth             [read] shapes.rs `interp` stays pure, shared with Shapes
            ParamSink::add_offset(track, code, offset)                           [open] a stock sum point? else the owner keeps the BASE value
 stop:    detach: Registry::retire, Collection::remove(Digikit(3)) ; saved state persists
```

Decided first: **base versus modulated value.** Modulation must not overwrite the user's base value, so either the stock path has a second entry point for an offset or `ModMatrix` keeps the base itself and writes base plus offset. Today the blockers are named: the lfo service owns only shapes (`services/lfo/src/lfo.rs:24-36`), `graph.rs` ties shapes to the MOD page tiles, parameter writes work only inside a click (`services/machines/src/paramapi.rs:1-5`), and the tick never reaches service code (the firmware's tick reads only the `lfo_waves` cells). This is a plan of its own and not part of the migration; decision 16 names the owner now and builds later.

# Part B: why this design

## B1. The problems it solves

Evidence is from the five service maps and the earlier studies, re-read on this branch. "Fixed by" names the move in Part C.

| # | Service | Problem | Evidence | Fixed by |
| --- | --- | --- | --- | --- |
| 1 | machines | One owner holds registry, instance, parameter, page, click and peer state in 13 fields; every part reaches the others through `&mut self.field` lists; attach and detach pass 7 to 9 sibling parts | `services/machines/src/machines.rs:39-63`, `:395-441`; `apply.rs:59-69` | M1, M2 |
| 2 | machines | `fill_rows` does registry, instance, parameter, page and firmware row writes in one walk | `apply.rs:59` | M2, M3 |
| 3 | machines | Six `*_for_test` methods are a second API on the owner, in product code | `machines.rs:140-184` | M2, M3 (tests move to interfaces, D2) |
| 4 | machines | The turn rule is reachable only through firmware types: `row_turn` parses the hook event (`ev+0xc`, `+0x10`, `+0x14`), looks up the code and range, applies the motion and stores | `services/machines/dks/src/fw.rs:197-257` | M4 |
| 5 | machines | A device switch in disguise: `cfg(feature = "peer-audio")` in behaviour code and two `service!` declarations; an anchor of 0 becomes a silent no-op | `machines.rs:61,82,361,365,383,493,517`; `dks/src/lib.rs:21,50`; `dks/src/guard.rs:6` | facets step 1 |
| 6 | machines | The service enters module code itself, so the core's running-source and generation checks do not apply | `slots.rs:48-62`; `dks/src/native.rs:398-433` against `docs/ARCHITECTURE.md:144-148` | M5 (decision 18) |
| 7 | fx | No instance and no registry: "one effect" is column `k` of `FxpState`, `SendState`, `FxRows`, `VIEW`; the owner holds a builder, a guard log and popup state, and no effect state; `remove` clears three statics by hand | `fxpage/state.rs:9-54`, `fxsend/state.rs`, `rows.rs:13`, `fx.rs:15-21` | F2 |
| 8 | fx | Apply is not transactional and ends in a silent downgrade: the owner word is set before `rebuild_list` and `fxsend::apply`, so a failure there cannot roll back; a refused send cell leaves the effect on the master and the apply returns OK | `fxpage/apply.rs:118-120`, `:82`; `fxsend/apply.rs:126-133` | F3 |
| 9 | fx | The route has six spellings and `services/fx` does not link `dkchain` | `fxsend/layout.rs:4-6`, `fxsend/route.rs:11-48`, `sdk/decl/page.toml`, `dkupload-core.ts:834-843`, `sharc-rig-kit/src/fx.ts:66-67`, `services/fx/Cargo.toml:11-16` | F5 |
| 10 | fx | Files hold three to five concepts (`builder.rs` 695 lines, `dsp/mod.rs` 578, `routing.rs` 504), and `fxpage` and `fxsend` call each other (`fxsend::name_hash` and `module_hash` from `fxpage/apply.rs:96,138`, `fxpage::page_owner` from `fxsend/effect.rs:46`) | file lengths; `fxsend/naming.rs`; `fxpage/list.rs` | F1 |
| 11 | fx, machines | The parameter model is built twice: 16 overlapping concerns (collection types, sizing, lowering, record rule, text check, range, glyph, row lease, parking, ...); only machines owns a turn | fx map s4; `services/machines/src/steps.rs` | F6 |
| 12 | fx | Kit and Sound layout is read by four readers; the track count is a literal; the device table is a fixed `[DeviceFacts; 2]` | `fxpage/tables.rs:7-20`, `fxsend/layout.rs:10,15`; `runtime/core/src/rs/src/stock_kit.rs:11-28`; `tests/regression/runtime/fx-track-ui.ts:45-65` | F4 |
| 13 | lfo | One fact (a shape) in three parallel stores (`SHAPES`, `Waves` lease, the graph slot), kept equal by two functions that must agree on an order | `services/lfo/src/records.rs:136-197`, `lfo.rs:145-160` | L2 |
| 14 | lfo | `graph.rs` mixes pure tile raster with the static slot store and the hook entry; `records.rs` is a constants file for the whole crate | `lfo/src/graph.rs:33-95` against `:97-182`; `services/lfo/src/records.rs:27-40` | L1 |
| 15 | samples | `Backing` is a closed enum with a `match` in seven methods, up to ten arguments each | `services/samples/src/backing.rs:17-148` | S2 |
| 16 | samples | A device branch in the owner decides whether "no backing" is an error, against the header that says services never branch on kind | `samples.rs:219-221` | S2, facets step 2 |
| 17 | samples | `table.rs` holds two concepts (entries, 1-390; nine `pool_*` exports, 395-543); the `Device` adapter sits in the file of `Tracks` | `table.rs:395`; `tracks.rs:347-456` | S1 |
| 18 | samples | `E_CHANGED` has four meanings (stale token, overview not ready, file changed, lease changed); a caller cached "not ready" as final | `store_pool.rs:154`, `table.rs:199`, service-shape 2.2 | S2 (service-shape R4) |
| 19 | domain | Same noun modelled several times (route x6, kit and Sound layout x4, track count, device-facts readers x4); words collide (track, machine, kit, project, transport, bank) | Appendix glossary; A4 duplicates | decisions 1 to 6 |

Not domain work: `DkSession` (about 85 methods, `packages/dk-session/src/dkupload-core.ts`, 2395 lines) and `packages/patchkit-module`. They are large and worth splitting, but the split is a pure move on its own schedule (decision 7).

### What the sequencer shows

The sequencer is the evidence that the shape works: a root that holds claims and delegates to named owners (`Silence`, `TrackOwners`, `StepMasks`, `PassClock`), one facet over generics (`Sequencer<P, T>`, `sequencer.rs:33`), views that keep no state (`TrigBuild`, `PatternFields`), a producer of pure stages over statics, and `ModuleCallback` for module callbacks. It was built that way from the start; this proposal moves the older services toward it.

## B2. How each part answers a problem

| Mechanism | Problems | How |
| --- | --- | --- |
| A root with no logic, parts passed in by the root | 1, 2, 3 | the borrow checker shows what an operation touches; a test builds one part over a fake |
| A handle over the existing tables (`Effect`, `Machine`) | 7 | an owner for "this member" with no layout change |
| Plan, claim, publish | 2, 8 | a failure leaves the state as it was; the visible refusal replaces a silent downgrade |
| One parameter model | 4, 11 | the turn rule has no firmware type in its signature; fx and machines share kinds, roles and turn |
| Device facets (static dispatch, no defaults, typed `Unsupported`) | 5, 15, 16, 18 | a missing impl is a compile error; a stock gap is a declared capability |
| The service-surface rule (hard and soft imports) | cross-service reuse | a service uses another's declared, versioned surface without owning its internals |
| `ModuleCallback` through the core | 6 | one place enters module code, with the running source and the generation check |
| One owner per duplicate, a leaf crate at the second use | 9, 12, 19 | `dkchain::Route` has one spelling; kit layout has one owner |
| Pure splits first | 10, 14, 17 | files hold one concept, proved without a device |

## B3. Extensibility: does a plausible next feature fit?

Each scenario names the parts it changes. "Today" is the cost before the moves, "after" the cost once the batch named in the last column has landed.

| Scenario | Parts that change | Today: re-architecture? | After |
| --- | --- | --- | --- |
| FX insert or send, switched without a reload | `Wish`, `Planner`, `Attachment`, `FxRoutesFacet`; `Effect::set_route` | Yes: six spellings, a reload per change (chain P3, fx-host 1) | Additive: F2, F3, F5 |
| Syntakt track FX | `[chain]` site and slots, `fx` capability, Peer impls of the four fx facets | Yes: `DEVICES: [DeviceFacts; 2]` (`fxpage/tables.rs:7`), `TRACKS = 16` (`fxsend/layout.rs:10`) | Data plus facet impls; no service logic: F4, F5, facet step 3 (service-shape 2.9) |
| Module p-lock writes | `Locks` overlay in the sequencer; `PatternWriteFacet` if persisted | Overlay additive; persisting needs the service-surface rule | Additive; bake is the soft import |
| Trig conditions or a builder | `Change` rule words, an event view, port values | Additive; firmware risk [open] | Additive |
| Fourth device | device file, port, facet impls; contract suites decide | Yes until the facet steps land (also the literal `TRACKS = 16` at `services/machines/src/paramapi.rs:15`) | A device file, a port and impls; a missing impl fails the build |
| New module kind | one record kind (`sdk/decl`), one owning service with a `Records` part and a Collection | Additive for one owner; blocked when it needs two | Additive; the recipe is A2 |
| New LFO (LFO 4) | `Origin::Digikit` member in the LFO collection; `ModMatrix` root, `ModClock`, `ParamSink`, `ModStore`; `Shape::interp` unchanged | Yes: shapes only; no tick, no write path, no state (`lfo.rs:24-36`, `paramapi.rs:1-5`) | Plan of its own: the parts exist (L1, L2, M4, F6) |
| A second binder (MIDI CC for actions) | one binder owning its input kind; the action registry is unchanged | Additive in the design; the registry moves out of `shortcuts` then | Additive |
| A new producer (an envelope, a generator) | pure function, owned state, a clock facet, a sink | Not stated anywhere | The producer shape of A4; the sequencer is the reference |
| A new sample backing (a peer store, a network source) | one `SamplePoolFacet` impl and its contract suite | Yes: a third `match` arm in seven methods | One impl, one suite: S2 |
| Ownership swap (a stock slot becomes ours, or the reverse) | the member's `Origin`; the Registry for that kind | Yes: the member is a column of statics | A backing change: F2 |

## B4. Versatile: four directions

**A new module kind.** Add a record kind in `sdk/decl` with one owning service. In the service: a `Records` part that validates and applies; a Registry verb set; a Collection if members have an order; an Instance if members live; the root forwards. The loader and the core change nothing: the core walks generic records and calls the owning row (rule 8, kind-free core). The lfo-shape kind is the smallest worked example today, the machine kind the largest.

**A new device.** The device file (`devices/*.toml`) declares facts and `[capabilities]`; the port supplies anchors; each facet trait gets one impl; each facet's contract suite (service-shape R5) must pass for it. Service logic is untouched. A device that cannot do a thing declares it, and a module that needs it is refused per (module, device) by the packer; if an unsupported path is reached anyway it logs an error event and shows as unavailable. A missing impl fails the build; it never degrades.

**An ownership change.** The Collection's `Origin` swaps from `Stock(n)` to `Digikit(slot)` or back. The callers, the pages, the module API and the saved data stay. This is how a stock effect can be replaced by ours, how the extra LFO sits beside the stock three, and how a sample entry moves from the card pool to the store.

**Producers.** An LFO, an envelope, a generator and a trig stage share the shape function, state, clock facet, sink (A4). One owner of the shape; the clock and the sink are facets, so the same producer runs on the UI loop, in a sequencer pass or in a DSP block.

## B5. What this deliberately does not do

| Not done | Why | What would change it |
| --- | --- | --- |
| A `Collection` trait | the five collections have different members and no consumer iterates across kinds; a trait with one impl each is a second vocabulary | a consumer that iterates over collections of two kinds |
| `dyn` in a service | each `.dks` is built for one device; static dispatch costs nothing and removes dead arms | a tool that lists all devices (host side only) |
| A heap | none of the services has an allocator; the undo log, the collections and the handles are fixed arrays | none foreseen |
| An array of structs for the statics the assembly reads | the DSP and the firmware read `DKRT_FXP`, `DKRT_FXS`, `DKRT_FROWS` at fixed offsets (`ASM_OFFSETS`, `fxpage/table.rs:65-76`); a handle gives the owner without moving a byte | the assembly stops reading them by offset |
| A domain mega-crate (`packages/domain`) | speculative; chain plan s7 already refuses a framework; leaf crates arrive at the second use | a second consumer of one noun |
| Full Pattern, Trig or Kit types | a second copy of stock state with no consumer | a feature that must hold stock state across a pattern swap, or own a serializer |
| LFO seams or a `Modulator` before the reads | the base-versus-modulated question and the sum point are unread | the reads (A5.9) |
| A new vocabulary lint | `layercheck`, `LEAF_CRATES`, service-shape E1 to E5 and the chain P4 second-spelling lint exist | a violation the existing rules cannot see |
| A new layer for facets | facets are impls inside an L3 crate that use interface C | never |
| Moving `DkSession` or `patchkit-module` | not domain work | their own schedule |

## B6. Size and performance

Em's constraint: the change must not move firmware size, in-memory size or performance tangibly. Each form below costs nothing in the steady state, and each step is measured against a budget before the next starts.

| Form | Cost | Why |
| --- | --- | --- |
| Handle (`Effect(u8)`, `Machine(Slot)`) | one byte on the stack; 0 resident | a typed accessor over the statics that exist; no layout change |
| Facet as a generic parameter | 0 per call; code grows only if a large generic is instantiated per facet, so keep the generic parts thin | static dispatch, one impl per device build (`Sequencer<P, T>` is the working instance) |
| Collection convention, `Origin` enum | 0 (no trait object, no vtable); four bytes per member where a list stores a number | a convention over plain data |
| Undo log of plan, claim, publish | a fixed array on the stack during one load; 0 resident; 0 in steady state | no heap; load-time only |
| Root forwarding methods | inlined; may move code size either way, covered by the budget | one-line forwards |
| Pure moves | `patchkit objdiff` identical (by demangled name) plus `moved-lines --strict`; bytes are not compared (docs/PATCHING.md:92-115) | no body changes |
| `ParamModel::turn`, `Ticker::tick` | the same arithmetic; measured as ColdFire instructions per idle second | hot paths |

**The budget (decision 13).**

- A pure move: `patchkit objdiff` identical (by demangled name) plus `moved-lines --strict`; bytes are not compared (docs/PATCHING.md:92-115). The size delta is reported by plan step G2.
- A behaviour or facet step: at most **+256 B** of image and **+64 B** of resident memory per device.
- Cumulative per service: at most **+512 B** of image and **0** resident.
- A tick or turn step (M4, F2, F3): ColdFire instructions per idle second within **0.1 %** (`tools/patchkit/pk_digikit_cost.py`) and one paired A/B (`tools/devtools/coupled_ab.py`: the ceiling first, then the pair; the host instruction ratios decide path length).
- A step that exceeds a bound stops the batch and goes back to Em.

**Baselines on file** [D: read from built `.dks` headers of a main checkout of 14 Dec, not this head; step 0 replaces them]: `fx.dks` 71,924 B (DT2) and 72,596 B (DN2), ColdFire image 52,164 B, bss 5,680 B, DSP section 5,612 B and 6,284 B; `machines.dks` 102.4 KB (DT2), 100.2 KB (DN2), 91.1 KB (Syntakt) in `dist/`; the `out/` copies disagree for DT2 and Syntakt (88.3 KB, 74.3 KB), so which is newest is unknown; `lfo.dks` and `samples.dks` current sizes are unknown (the committed records are stale). Resident statics named in the maps: `CLIPPED` plus `BITMAP` about 6.8 KiB, `Build` about 5 KiB, `Steps` about 2 to 3 KiB, `SHAPES` 32 x 70 B = 2.2 kB, `GRAPHS` at least 14 kB [unmeasured].

# Part C: how we get there, safely

The order, the step detail, the proof classes and the status of every step are held by [the extensible architecture plan](../plans/extensible-architecture.md); this part keeps the reasoning and the summary of the order.

No big-bang. Every step is either a pure move proved without a device, or a step folded into a plan that already exists (service-shape's facet steps, fx-host-model, signal-chain P3 and P4), proved once per batch. Payoff and confidence, as AGENTS.md asks before work that takes more than a day:

- **Payoff.** Silent failure paths end (a refused send cell, a missing anchor, a device `cfg`); a fourth device or a new module kind becomes data plus one impl; the six services read alike; the tests reach behaviour through interfaces.
- **Confidence.** High for batch 1 (pure moves, static proof). Medium for batch 2 and 3: they follow plans Em agreed, and the new work is the handles, the transactional apply and the parameter model, each measured against the budget. Medium-low for F6 and S2, which depend on reads that are not done.
- **Recommendation.** Do step 0 and batch 1 (no behaviour change, no device run; sizes and pace: see the migration plan) now. Then stop and review before batch 2 if the `objdiff` and test-ledger evidence of batch 1 is not clean.

## C0. Step 0: the baseline

One clean build of `main` at the start, kept as the reference for every later compare. For each service (`machines`, `fx`, `lfo`, `samples`, `sequencer`, `shortcuts`, `project`) and each device (DT2, DN2, Syntakt where built):

| Record | Source | Used for |
| --- | --- | --- |
| `.dks` image, bss and DSP bytes | `packages/dkheader` header words | the size budget (B6) |
| `size_of` of the owner and the resident statics | a throwaway host print of `size_of` per owner, not committed | the "resident" bound |
| ColdFire instructions per idle second | `tools/patchkit/pk_digikit_cost.py` | tick and turn steps |
| `mise run test:ledger` (before) | `tools/nx/test-ledger.mjs` | the coverage check (D4) |
| `mise run coverage -- --lang rust --project dkrt-svc-<name>` | `tools/devtools/coverage.mjs` (a report, never a gate) | which files the unit level covers before the splits |
| `DIGI_TRACE=<dir>/` run of one scripted scenario per touched device path | `tools/devtools/trace_compare.mjs` | before and after compare for refactors that touch device paths (M2, M4, F2) |

Step 0 replaces the baselines of B6 that came from an older build. Step 0 is the plan's G1 to G5. Cost: mostly waiting for builds (sizes and pace: see the migration plan); confidence high.

## C1. The moves

"Kind" is the test posture of Part D: **pure** (static proof only), **seam** (a new owner or seam; characterise first), **behaviour** (output or contract changes; host and assembly tests first), **facet** (a device trait with a contract suite). Estimates are the synthesis's and the plans' (sizes and pace: see the migration plan); confidences marked [inferred] are mine from the same evidence.

| Id | Move | Kind | Estimate | Confidence | Folds into | Size risk |
| --- | --- | --- | --- | --- | --- | --- |
| **T0** | the service template and service-check layout rules (root in `src/NAME.rs`, `lib.rs` with no function, facet folders, a `tests/contract.rs` for every target; service-shape 8), the `LEAF_CRATES` and shared-crate lists of `check:layers` (service-shape 7.5), and lint rule `no-static-in-pure-lib`; no product code moves | pure | 0.5 d [inferred] | high [inferred] | alone; before batch 1 | none |
| **F1** | fx: split `builder.rs`, `dsp/mod.rs` and `routing.rs` by concept; drop the duplicate `w` table of `fxsend/layout.rs`; break the `fxpage` and `fxsend` cycle | pure moves plus a table dedup and a cycle break (the plan classes F1 P1; `objdiff` identical on the move-only commits) | 1.5 d | high | alone; fx-host step 1 and chain P3 then edit the split files | none |
| **M1** | machines: split `machines.rs` (546 lines) by part | pure | 0.5 d | high | alone | none |
| **L1** | lfo: `graph.rs` into `tiles.rs` (pure raster) and a slot store; the crate constants out of `records.rs` | pure | 0.5 d | high | alone | none |
| **S1** | samples: the nine `pool_*` exports out of `table.rs`; `Device` out of `tracks.rs`; `Track` to `Entry` (Rust internals, no SDK symbol) | pure moves plus a rename (the plan classes S1 P1; `objdiff` identical on the move-only commits) | 1 d | high | facet step 2 (service-shape 2.9) (the rename) | none |
| **M2** | machines: `Instances` and `MachineRegistry` as owners with verbs, the registry over the shared `FirmwareIdAllocator` with `StableId`/`MachineId`, `FirmwareId`, `Origin` and `Slot` (service-shape 3.2, 3.4 rows 1 and 5; the shared crate is decision 19); the `Machine(Slot)` handle; the sibling-part argument lists go; lint rule `no-for-test-accessor` lands here | seam | 1.5 d | medium | facet step 1 (service-shape 2.9) | resident 0; code size within +256 B |
| **M3** | machines: `fill_rows` as plan, claim, publish over `UndoLog` (service-shape 3.4 row 2; its first user), with a failure-injection helper in test-support (fail at step k for every k, compare state); success output unchanged | behaviour | 1 d | medium | facet step 1 (service-shape 2.9) | within budget |
| **M4** | machines: `ParamTurn` out of `dks/src/fw.rs`; the event decode stays in the adapter, the rule in the parameter model | seam | 1 d | medium | facet step 1 (service-shape 2.9) | turn path: 0.1 % instruction check |
| **Facets 1** | machines facets (service-shape 2.9 step 1; lint rules E1, E2, E4, E5 land here): `SourcePageFacet`, `ParamStoreFacet`, `RowsFacet`, `VoicesFacet`, `MachineTypesFacet`, `DrawFacet` (service-shape 2.6; each bound on its own); delete `call_if_bound` and the `peer-audio` cfgs of `machines.rs` | facet | 3 to 4 d (service-shape 2.9) | medium | facet step 1 (service-shape 2.9) | first monomorphisation measurement |
| **M5** | machines: the click enters module code through `ModuleCallback`; draw and event through a new hook-context `CoreApi` entry (decision 18, option a); lint rule `no-module-fn-call` reaches zero here | behaviour (safety) | 1 to 1.5 d [inferred] | medium [inferred] | after M2; needs decision 18 | draw and event: one extra core call each [open] |
| **S2** | samples: `Backing` into a `SamplePoolFacet` (`SampleLifetime`'s `detach` and `release` stay in it until service-shape 2.6 settles the open question); the Store `peaks_window`; the status classes of service-shape R4 | facet, behaviour | 3 d | medium-low | facet step 2 (service-shape 2.9) | closed enum to generic: measure both ways |
| *stop* | **Review.** Evidence: batch 1 `objdiff` identical and ledger-clean, batch 2 measurements, the batch proof | | | | | |
| **fx-host 0** | the reads: FX encoder anchor, p-lock reach, Ascend RATE on device | read | 1 d | medium | fx-host step 0 | none |
| **F2** | fx: `Effect(k)` handle over the four statics; the owner gains the instance | seam | 1.5 d | medium | fx-host step 1 | resident 0 |
| **F3** | fx: transactional `attach` and `remove`; the send refusal surfaced | behaviour (visible) | 1 d | medium | fx-host step 1 | within budget |
| **F4** | fx: one Kit and Sound layout owner and `locate`; the track-count literals go | seam | +1 d | medium | fx-host step 1; facet step 5 (service-shape 2.9) | small data |
| **F5** | fx: route onto `dkchain` (one spelling), TS route constants generated, one fx MINOR with the routes byte | behaviour-preserving, SDK MINOR | 2 to 3 d | medium-high (chain: 80 %) | chain P3 and P4; fx-host step 2 | one repack wave |
| **F6** | one parameter model for machines and fx: kinds, roles, turn | seam, SDK | inside fx-host steps 2 and 4 | medium-low | fx-host steps 2 and 4 | turn path: 0.1 % check |
| **L2** | lfo: `Shapes` install and retire as one lifecycle (`Shape(Slot)`); adopts `FirmwareIdAllocator` and the `WaveWords` port seam (service-shape 4); the project binding option (a) if approved (decision 21); lint rules `no-target-cfg-in-neutral` empties here | seam | 1 d | medium | facet step 4 (service-shape 2.9) | none |
| *later* | `ModMatrix`, `Modulator`, `Assignment` | plan first | not estimated | open | its own plan | [open] |

New work beyond what the three plans already budget: about 13 days (F1 1.5, M1 0.5, L1 0.5, S1 1, M2 1.5, M3 1, M4 1, M5 1.25, F2 1.5, F3 1, F4 1, L2 1; F5 and F6 are inside chain P3 and P4 and fx-host 2 and 4) [inferred].

## C2. Order, batches and the stop

**Order superseded by the migration plan (LFO pilot first, plan decision D-B), pending Em's yes.** The plan's order is: W0 foundations (tooling and baselines, then the shared crate, with the consolidation of direct memory reads beside them); W1 the LFO pilot; a review with Em; W2 machines M-A and a second review with Em (the machines checkpoint); then the lanes in parallel (machines M-B and M-C, fx, samples, template fit); W3 the visible behaviour changes. The batches below are the earlier reasoning, kept for the why; sizes and pace: see the migration plan.

Earlier order (superseded):

```text
 step 0        baseline (C0)
 batch 0       T0 (template, service-check layout, check:layers lists); no product code moves
 batch 1       F1 || M1 || L1 || S1        four PRs, four lanes, disjoint crates; static proof only; no device run
 batch 2       M2 -> M3 -> M4 -> Facets 1  one lane (same files);  S2 in its own lane (samples is disjoint)
               M5 after M2, gated on decision 18
               ONE device proof for batch 2 on the final head (Part D)
 STOP          review with Em
 batch 3       fx-host 0, then F2 -> F3 -> F4 (with fx-host 1), F5, F6 (with fx-host 2 and 4), one agent in sequence
               L2 with facet step 4 (lfo and shortcuts and project facets)
               ONE device proof for batch 3 on the final head
```

**Facet steps in this order** (service-shape 2.9). The facet steps are not a second sequence; each is a move above:

| Facet step | Scope | Where it sits |
| --- | --- | --- |
| 0 | `TracksFacet` spike | done |
| 1 machines | six facets; `call_if_bound` and the `peer-audio` cfgs go | **Facets 1**, batch 2; first monomorphisation measurement before step 2 starts |
| 2 samples | `SamplePoolFacet`, Store `peaks_window`, the R4 status classes, the waveform component | **S2**, batch 2 (its own lane); **stop for review** after steps 1 and 2 |
| 3 fx | `FxSlotsFacet`, `FxHostFacet`, the st question | batch 3, with fx-host step 1 (F2 to F4) |
| 4 sequencer rest, project, lfo, shortcuts | `PassCounters` returns a `Result` (the blocking item of C3); `PanelKeysFacet`; project statuses | **L2** and the facet work of the sequencer and shortcuts sessions, batch 3 |
| 5 tests and tooling | `ALL_DEVICES` from device data, the 53 test comparisons, `no-device-branch` on tests, the per-device copies merged | after batch 3, with F4's track-count literals and the device-data reader (decision 6) |

**Framework items in this order** (service-shape 3.4, 10): the template and service-check layout now (T0); `FirmwareIdAllocator`, `StableId`, `FirmwareId`, `Origin`, `Slot` at M2; `UndoLog` at M3; lfo adopts `FirmwareIdAllocator` at L2. The lint rules land in W0 with shrinking baselines in the migration plan (decision 25, pending Em's yes).

One open step per lane (`tools/devtools/lane.sh NAME [BASE]`), pruned when merged. The four pure PRs can merge in any order. Each PR is rebased onto main and has its own static proof; a batch proof runs on the last head of the batch, not per PR.

## C3. Conflicts and resolutions

| Conflict | Resolution |
| --- | --- |
| Two fx MINOR repacks: chain decision 2 ties the routes byte to P2; fx-host decision 6 defers P2; fx-host step 2 is also an fx MINOR | one repack at fx-host step 2 (F5 and F6 together) |
| `fx_slots` named twice: fx-host s6 `validate` reads `fx_slots`; chain decision 6 moves it to `[chain.slots]` in P4 | P4 updates the rule |
| fx-host step 1 and chain P3 both rewrite `fxsend/route.rs` and `routing.rs` | F1 splits the files first (pure); F2 to F5 are one agent in sequence |
| Absent port value against service-shape R3: `FirmwarePattern` returns `E_NOT_FOUND` when the port lacks a field (`services/sequencer/dks/src/pattern.rs:28-34`); `PatternFields` lacks the `Facet` suffix E2 keys on | fixed in facet step 4 (service-shape 2.9; the only blocking item) |
| `machines.rs` is edited by M1, M2, M3, facets step 1 and the design-system plan phase 5 (machines generate pages) | M1 first; then one lane for M2 to Facets 1; phase 5 rebases on the result |
| `table.rs` and `tracks.rs` are edited by S1 and by S2 | S1 first; S2 starts from the split files |
| `lfo` files: L1, L2 and facet step 4 (service-shape 2.9) (`LfoWaves`) | L1 now; L2 with step 4 |
| The three track-count literals (`fx.ts:51`, `fxsend/layout.rs:10`, `services/machines/src/paramapi.rs:15`) | F4 and facet step 5 (service-shape 2.9) together |

## C4. Relation to the agreed plans

| Plan | How this document relates |
| --- | --- |
| Device facets | The facet mechanism for views. `PatternFields` lacks the `Facet` suffix E2 keys on, and `FirmwarePattern` returns `E_NOT_FOUND` when the port lacks a field (`services/sequencer/dks/src/pattern.rs:28-34`), against R3: both fixed in step 4. The parts of A2 name the places the steps fill |
| Signal chain (`dkchain`) | The owner of Route and placement; fx adopts it in P3 and P4 (F5). `Attachment` is the Instance's route state |
| FX host model | Roles and value kinds in the fx service; the layout owner joins its step 1 (F4); the parameter model is shared with machines (F6) |
| Sequencer change | Overlay only is the owned-versus-view rule (decision 5). 12.8: the device page is the editor and mantra's per-track settings stay its own keys; 12.9: the generator convention, one producer shape; 12.10: bake needs the service-surface rule, as a soft import |
| Shortcuts (8.8b, step 2b) | Actions are separate from key bindings (8.8b); one action registry owner and binders (8.17 [open], not on this branch); modules offer actions through exported tables (step 2b); default key bindings give a SOFT need on `shortcuts`; the action kind is "command" (glossary) |
| Design system | The UI layer above the domain; no domain type enters components. Machines own and generate machine pages (phase 5): Composition stays a named part |
| Extension model | Record kinds with one owner (A3) |

# Part D: the test strategy for the migration

The aim is that a move is proved at the lowest level that can see what it changes, so the device is asked only about facts the firmware or hardware shows. New seams make this easier, because each new owner is testable over fakes. The rules are the ones already in force (AGENTS.md "Checks"; `docs/TESTING.md` "Test levels", "Rules for tests and the gate", "Service contract suite", "Assembly tests", "Move and rename PRs"). Nothing here adds a gate or changes selection.

## D1. Principles

1. **Lowest level that sees the behaviour.** A unit test per owner owns logic and edges over fakes (`FakeCore`, `FakeFw`, a fake facet). The service contract suite owns "load, unload, reload, refuse" (`runtime/core/test-support/src/contract.rs`). An assembly test owns a seam between separately built real artifacts: per seam one case that fits and one typical refusal (`core/runtime:test-assembly`). A device test owns only what the firmware or hardware shows, and its record names that reason (`firmwareOnly`).
2. **Behaviour through the interface.** A test calls the owner's verbs or the facet's contract and asserts the result. It does not read private state. The `*_for_test` accessors in product code (`services/machines/src/machines.rs:140-184`) go, and the tests that used them are rewritten through the new owners or deleted with the replacement named in the ledger map.
3. **Characterise before you split.** For a new seam the first commit is a test that records today's observable behaviour at that seam on the unchanged code. The split follows. A characterisation test that asserts a behaviour stays; one that only duplicates the contract suite is deleted in the last commit and the ledger diff shows it.
4. **One device proof per batch,** on the final head, with the printed `device proof now` command from `mise run test:changed` (with `--explain` and a minutes estimate sent to Em first). The set is the minimum that covers the facts the batch can change (D3), picked from the facts, not from the gate's selection; if the printout selects more, the project inputs are fixed (AGENTS.md), not the set widened.
5. **Refactors compare before and after.** `DIGI_TRACE=<dir>/` on both sides and `node tools/devtools/trace_compare.mjs BEFORE_DIR AFTER_DIR` for a refactor that touches a device path.
6. **No test of tooling.** Wiring, layout, CLI text, generated-file freshness and constants against themselves are gate commands, not tests (`chain gen --check`, `node tools/nx/test-names.mjs`).

## D2. By kind of move

### Pure moves and renames (F1, M1, L1, S1)

Static proof only. No new test, no device run.

| Check | Command |
| --- | --- |
| Moved lines | `node tools/nx/moved-lines.mjs --strict` |
| Test ledger | `mise run test:ledger` before, `mise run test:ledger -- --after`, `mise run test:ledger -- --diff`: every case unchanged; for a rename, the map file of "Move and rename PRs" |
| Move proof | `patchkit objdiff OLD NEW` exit 0 `identical`; the size delta is reported by plan step G2 |
| Layers and units | `mise run test:changed` (unit, host, lint, types, `check:layers`); its `rig preflight` line shows 0 problems |
| Selection replay | a change to targets or gate rules also replays `mise run test:plans` and diffs |

A rename (S1, `Track` to `Entry`) changes no SDK symbol, so no module test is selected. A renamed test follows the move procedure: never mix a move and an assertion change in one commit.

### New seams (M2, M4, F2, F4, L2, Facets 1, S2)

1. **Characterise first.** On the unchanged code, at the seam: for M2 the rows written for a fixture module (`a`, `b`, `a2` of the contract suite) compared through `FakeCore`'s memory (`mem_rows::Memory`), per profile; for M4 the sequence of raw values a series of counts produces from `Steps::turn`; for F2 the page, cell and route state after load and unload of the fixture effect.
2. **Unit tests on the new owner over fakes.** The owner's verbs are the test surface: `MachineRegistry::mint` twice gives one `Slot`; `retire` twice is one retire; `Instance::detach` on an unattached consumer is a no-op; `ParamModel::turn` for each kind against its curve; the parameter-model table of fx-host-model s8 (the Ascend knob 0.04 to 0.30 as a case). A fake facet gives each outcome (a `Unsupported`, a refusal at the n-th call).
3. **A contract suite per facet,** generic over the trait (`fn suite<F: SamplePoolFacet>(make: impl Fn() -> F)`, service-shape R5), run against every device's impl with firmware and peer fakes, plus a small in-memory second impl so the suite is really generic. Each declared capability works; an absent one returns `Unsupported` and nothing else. A new impl passes the suite or does not merge. It is a unit test, so it runs in `mise run test:changed`.
4. **The existing service contract suite** stays the lifecycle proof for every service (it runs for the DT2 and DN2 profiles in each crate's `tests/contract.rs`); each new owner must leave its cases green: the state after `A` equals the state after `A`, unload `A`, `A`, and a refused commit leaves nothing behind.
5. **Rewrite or delete the old tests that reach inside:** the six `*_for_test` accessors and their callers in `services/machines`; the host test locks that exist because the fx and lfo owners hold statics (`services/fx/src/test_lock.rs`, `services/sequencer/src/lib.rs:20-22`) stay until the owner holds its state, and are listed in the PR as the reason a test is serial.

### Behaviour changes (M3, F3, M5, S2's status classes, F5)

1. **Host tests first.** For plan, claim, publish: inject a failure at each claim step in turn and assert the state equals the state before `plan`, byte for byte (`FakeCore` memory, settings, the link queue). `FakeCore` needs a way to fail the n-th row write or lease: a small test-support addition made in the M3 commit [open: confirm `mem_rows` and `RowTable` can refuse on cue]. The repeat case: `attach` with the same placement twice is a no-op.
2. **Assembly tests at the seam,** real built artifacts and no firmware: one case that fits and one typical refusal per seam, added before any device test (TESTING rule b). M3 and F3: a fixture module whose send cell the table refuses, the load is refused with the named status, and the service state afterwards equals the state before. M5: a fixture machine with a click action and a page; the callback runs with its module as running source; after the module unloads, the kept callback is refused (`E_NOT_FOUND`), never run. F5: the route record fits and the unfit record is refused.
3. **The visible change is a contract, so it is a test:** the refused send cell is a named refusal at the SDK boundary and shows as unavailable (decision 15).
4. **A PCM pin or a change in how a module sounds goes to Em.** None of the moves in Part C changes DSP output; F5 and F6 change records, not audio, and the assembly and rig tests prove it.

### Facets and the device lane (the batch proofs)

- One device test per behaviour, on every device that has the behaviour (service-shape R6): `devicesOf(has)` reads the capability from `devices/*.toml`; `ALL_DEVICES` is derived; per-device copies (`modules/machine/digikit/shot/tests/syntakt/smp-turn.device.test.ts` and `smp-click.device.test.ts` beside the shared one) merge into one test whose per-device observation (glyph against overlay boxes) is a fixture facet. That cuts the number of device runs per batch.
- The device runs of a batch are one nx run on the final head: DN2 first, then DT2 (TESTING "One device test file"), the Syntakt where the capability exists.

## D3. What only the firmware shows, and which moves can change it

A device run is justified only for a fact in this table. The first column is what a host test cannot see; the last is the existing test that asserts it.

| Fact only firmware or hardware shows | Moves that can change it | Existing device test (`*.device.test.ts`) |
| --- | --- | --- |
| Our hook receives the stock call with the layout we decode: turn event, machine list getter, page draw, click | M4, Facets 1, M5 | `services/machines/tests/native-page/native-page`, `modules/machine/digikit/shot/tests/smp-turn`, `services/machines/tests/rows/machine-own-page` |
| The stock row stores and loads our value (p-lock, kit save, LFO and CC routing) | M4, F6 | `services/fx/tests/pages/kit-persistence`, `services/fx/tests/pages/signed-knob`, `smp-turn` |
| The firmware's list and pages consume our rows; a placeholder holds the number | M2, M3, Facets 1 | `services/machines/tests/rows/machine-rows-and-source-page`, `services/machines/tests/lifecycle/lifecycle` |
| The DSP link accepts our words, route and send cell; a refused cell shows | F3, F5 | `services/fx/tests/send/send-bus`, `services/fx/tests/send/second-send-effect`, `services/fx/tests/send/track-send-kit`, `services/fx/tests/routes/route-persistence` |
| A reload or unload leaves stock state intact (kit values, the saved route) | M2, F2, F3, F5 | `services/fx/tests/lifecycle/lifecycle`, `kit-persistence`, `route-persistence`, `route-popup` |
| The pool answers on the card and store backings | S1, S2 | `services/samples/tests/device/samples-live`, `samples-store-live` |
| The wave table the firmware reads holds our shape | L1, L2 | `services/lfo/tests/shapes/lfo-shape-output`, `lfo-shape-project` |
| A relay-site trig reaches the pipeline and a Skip drops it | none in this migration | `services/sequencer/tests/device/sequencer`, `sequencer-audio` |

## D4. The table: move, levels, device runs

| Move | Unit | Contract (service or facet suite) | Integration (assembly) | e2e (device) | Device runs |
| --- | --- | --- | --- | --- | --- |
| F1, M1, L1, S1 | none new; ledger unchanged | existing, green | no | no | **none** (static proof) |
| M2 | characterisation, then `Registry` and `Instances` over `FakeCore` | service contract suite green | existing machines load and unload case | no | batch 2 proof, with `DIGI_TRACE` compare |
| M3 | failure injection at each claim, byte for byte | refused-commit case | one fits and one refusal case | no | batch 2 proof |
| M4 | `ParamModel::turn` per kind; adapter decode of the event | none | no | `smp-turn` (existing) | batch 2 proof; tick and turn instruction check |
| Facets 1 | fake facets; start refusal per device | facet suite for each of `SourcePageFacet`, `ParamStoreFacet`, `RowsFacet`, `VoicesFacet`, `MachineTypesFacet`, `DrawFacet` across Dt2, Dn2, St | per device build: a core without the impl fails `start` | machines device tests move to `devicesOf` | batch 2 proof |
| M5 | click: `Instances` fires through a `FakeCore` `call_module`; stale generation refused; draw and event: the same over the decision 18 entry | service contract suite green | fixture click and page; unloaded callback refused | one click path | batch 2 proof (if approved) |
| S2 | `SamplePoolFacet` contract per impl; status classes (R4) | facet suite across Card, Store | fixtures with a store backing | `samples-live`, `samples-store-live` | batch 2 proof |
| F2 | `Effect` handle: attach, detach, idempotence | contract suite green | existing fx load | no | batch 3 proof |
| F3 | failure injection at each claim | refused-commit case | send-cell refusal fits and refuses | `send-bus`, `second-send-effect` | batch 3 proof |
| F4 | `locate` against each profile | none | no | `track-send-kit` | batch 3 proof |
| F5 | route mapping through `dkchain`; generated TS constants (a gate command) | contract suite green | route record fits, unfit refused | `route-persistence`, `route-popup` | batch 3 proof |
| F6 | kinds against curves and formatters | none | the SDK fx MINOR through the packer | fx knob step and text | batch 3 proof |
| L2 | install and retire order on `Shapes` | contract suite green | existing lfo-shape fixture | `lfo-shape-output` | batch 3 proof |

Reading the table: the moves of batch 1 never reach the device. In batches 2 and 3 each row names the lower levels that carry the weight; the device column lists the files the printed command is expected to contain, as a superset check on the selection.

## D5. Coverage: how each owner is covered and how nothing is lost

- **New owner, new unit file.** Each of `Registry`, `Instances`, `ParamModel`, `Effect`, `Attachment`, `Shapes` has a `tests.rs` beside it (the repo layout rule). The cases named in D2 are its minimum; the contract suite runs over it as a whole.
- **The ledger diff is the loss check.** `mise run test:ledger` at the start of each batch and `--after --diff` at its end. A batch passes when no case disappears without a map entry that names its replacement at the same or a lower level, and when the count of device cases for a feature does not rise.
- **Line coverage as a report, not a gate.** `mise run coverage -- --lang rust --project dkrt-svc-machines` (and `-fx`, `-lfo`, `-samples`, `-sequencer`) at step 0 and after each batch; the files that moved should not show lower line coverage at the `test` level than before. Which of our functions a device test runs is `DIGI_COVERAGE=1 pnpm nx:pilot run <device test target>` then `node tools/devtools/coverage_report.ts dist/coverage` (`docs/DEVELOPMENT.md:347`): a device test whose functions are all covered at the unit level is a candidate to delete or narrow, with the ledger map as the record.
- **What the move does to the pyramid.** Before: the machines and fx behaviours sit mostly in services whose logic is reachable only through the owner and the statics, so tests are contract and device. After: the logic of each part runs at the unit level over a fake, the seams at assembly, and the device tests shrink to the table in D3.

## D6. What can go wrong with this strategy

| Risk | Mitigation |
| --- | --- |
| `objdiff` differs on a move or cannot read `.dks` | plan step G1 confirms it first; the stop rule is in the plan |
| `FakeCore` cannot fail a row write on cue | a small addition in the M3 commit; if it cannot be added cheaply, M3 and F3 fall back to a fake `RowTable` facet that can [open] |
| A characterisation test records a bug as correct | it records today's output, and a test whose expected value is wrong is a finding, written up and fixed in its own commit |
| A batch proof selects a wide device set | `--explain` first; fix the project inputs instead of running wider (AGENTS.md) |
| A device test is flaky | wait on a firmware event or emulated time, never a longer timeout or a retry |

# Part E: decisions for Em

Em's approvals of 2026-12-16: AGREED as recommended: decisions 11 (amended: no `Collection` trait; identity, allocation, backing and transaction are framework), 13 (size budget stop rule), 19 (new shared crate), 20 (Syntakt lfo absent by `[targets]` with an explicit capability), 23, 24, 25 (W0 landing with shrinking baselines), D-A (read through a recorded fixture now, port later), D-B / 14 (LFO pilot first), and the failure-path behaviour changes of plan table 5.3 as a list. Still OPEN: 15 and 21 (needed before W3), 18 (before M5), 22 (after MR1), 4 and FH0 (fx). All other decisions stand as written.

Each has a recommendation. The list merges the earlier ten and the service review's nine, with duplicates dropped, and decisions 19 to 26 from service-shape section 11 (its decision 1, folding device-facets into service-shape, is made and recorded in the header; its decisions 2 and 10 amend 11 and 18 above; its decision 9 is 25): the two import kinds join the service-surface rule (8); the mod-matrix naming, the project-data storage and the reads-first rule join one decision (16).

| # | Decision | Recommendation |
| --- | --- | --- |
| 1 | **Owned versus views.** Every noun is owned (one owner type, private state, verbs) or a view (a facet, narrow typed reads, no state) (A4) | Yes |
| 2 | **No domain mega-crate.** Leaf crates at the second real use; shared crates (`dkcontrols`, `dkchain`, `services/rows`, `dksample`) are static libraries compiled into L3 with no identity or lifetime | Yes |
| 3 | **One glossary.** `Sound` in code; "track" means the sequencer lane only; rename the pool internals `Track` to `Entry`, no SDK symbol | Yes |
| 4 | **One fx MINOR** carrying the routes byte and roles; this changes chain decision 2 | Yes |
| 5 | **Host code never holds stock layouts.** The rule now; the project query (replacing menu scraping) later | Rule now, query later |
| 6 | **Device-data reader.** One Rust reader after facet step 5 (service-shape 2.9); stop if it forces a PGO retrain or moves the daemon build key | Yes |
| 7 | **`DkSession` and `patchkit-module` splits are not domain work** | Defer |
| 8 | **The service-surface rule.** A service may import another service's declared, versioned surface, never its hooks, statics or anchors. Two kinds: **hard** (refuses to load without the provider, at a minimum version; `[[service_import]]`) and **soft** (never refuses, used if loaded, appended at the end of the import list). The roles-table line "Never another service" (`docs/ARCHITECTURE.md:227`) changes; the fx exception goes with design-system s11. Bake (sequencer to project, sequencer-change 12.10) is the first user and is soft, so the sequencer and mantra work without `project` | Yes, both kinds, bake soft |
| 9 | **The anatomy is named.** Each service is a root plus parts (Collection, Registry, Instance, Parameter model, Composition, Adapters), called "parts within a service", never layers. L0 to L4 and A, B, C are unchanged; facets are impls inside L3, not a layer. Only the core enters module code | Yes |
| 10 | **`Effect` and `Machine` are typed handles over the existing tables,** zero layout change; no array of structs for the statics the assembly reads | Yes |
| 11 | **No `Collection` trait; identity, allocation, backing and transaction become framework.** The member storage and the verbs (`len`, `source`, `order`, `insert`, `remove`) stay a convention, because each collection is a different static that the assembly reads at fixed offsets. `StableId`, `FirmwareId`, `FirmwareIdAllocator`, `Origin`/`Slot` and `UndoLog` are shared types and structs (service-shape 3.2, 3.4, 3.5). **No generic `Registry<T>` now:** only the numbering is common (machines have missing-machine placeholders and voice rows; lfo has wave-table rows that fall back to the stock sine; fx has slots and routes), so each service keeps its own registry. Revisit after the LFO pilot and M2 if two registries turn out nearly identical. Revisit the trait when a consumer lists members across collections of two kinds; the concrete candidate is one host query that lists every collection's members in one row format (decision 26) | Yes |
| 12 | **The parameter model lives in `dkcontrols` plus `dkrt_svc_rows::builder`,** no new crate; machines and fx share kinds, roles and the turn | Yes |
| 13 | **The size and performance budget is a stop rule** (B6): pure move: objdiff identical; a step at most +256 B image and +64 B resident per device; per service +512 B image and 0 resident; tick and turn steps within 0.1 % ColdFire instructions per idle second and one paired A/B | Yes |
| 14 | **The order.** *Order superseded by the migration plan (LFO pilot first, plan decision D-B), pending Em's yes.* Earlier text: step 0; T0; F1, M1, L1, S1 in parallel as four pure PRs; then M2, M3, M4, Facets 1 and S2; **stop for review**; then F2 to F6 and L2 (C2) | Yes |
| 15 | **Transactional apply, and the fx send refusal becomes visible.** A refused send cell fails the load with a named status instead of a silent master downgrade (F3). It is the one behaviour change a user can see | Yes; stop and ask applies (public contract) |
| 16 | **The mod matrix is the one owner of the extra LFO.** The extra LFO is an owned LFO 4 (3 on the Syntakt) in the LFO collection; the mod matrix root owns `Assignment`s and the sink, the LFO collection is its source part and owns `Modulator`s. State saves in project data unless spare kit bytes are proven safe. "Base versus modulated value" is decided first; the clock facet, the sum point and the write path outside a click are read before any build. This amends the earlier section 7.2 and decision 9 | Name the owner now, build later |
| 17 | **The test strategy of Part D.** Characterise before splitting; the `*_for_test` accessors and the tests that reach inside go; unit, contract and assembly carry the logic; one device proof per batch picked from D3, with `DIGI_TRACE` before and after for refactors | Yes |
| 18 | **`machines` enters module code only through the core.** (Option (a) is framework and gates the lint rule `no-module-fn-call`, decision 25.) The click uses `ModuleCallback` (task-only), as `shortcuts` and `sequencer` do. Draw and event run in firmware hooks, where `ModuleCallback` cannot: choose (a) a new synchronous `CoreApi` entry for hook-context module calls (recommended: it keeps the owner and generation check in the core, which is the unload-safety rule), or (b) a documented, owner-checked exception in the service. A behaviour change on a safety path; the draw signature `(arg, canvas, state)` differs from `ModuleFn`; one extra call per draw and event, measured | Yes after M2; choice of (a) or (b) is Em's |
| 19 | **Home of the shared pieces** (`FirmwareIdAllocator`, `StableId`, `FirmwareId`, `Origin`, `Slot`, `UndoLog`): more files in `dkrt-svc-rows`, or a new shared crate (`dkrt-svc-shared`) with `builder.rs` moved on static proof (service-shape 3.4 row 9). Zero bytes either way | A new shared crate when `FirmwareIdAllocator` lands at M2 |
| 20 | **lfo on the Syntakt.** Absent by `[targets]` with an explicit `lfo` capability written into `devices/syntakt.toml`, or an st build that refuses with `Unsupported` (service-shape 2.11 conflict 4) | The first, until the extra LFO needs the service there |
| 21 | **A project whose numbers disagree with the card's map.** (a) persist the key bindings in the `.dkp` and warn on a mismatch, (b) the project wins with a live rebind (a new lifecycle path), (c) rewrite stock Sound bytes (service-shape 3.3). It changes a visible warning, so it needs Em's yes | (a) now, (b) later, never (c) |
| 22 | **`DKRT_ASSIGN` layout.** May it change (saving 192 B on machines) once the tool that peeks it is found? If a proof tool depends on it, the static keeps its layout (service-shape 3.2, 10) | Yes, if only our tools read it |
| 23 | **The service template is the one thing to copy, mirroring service-shape section 1.** `docs/ARCHITECTURE.md:114` and `docs/ENGINEERING.md:9` then point at the template, with the sequencer named as the built example of a facet. Those two files are not changed until this is decided | Yes |
| 24 | **`services/bitmap` is a pure library:** list it as a leaf in place, or move it to `packages/` (service-shape 7.3) | List it now; move it with the next change that touches it |
| 25 | **New lint rules:** `no-module-fn-call` (with M5 and decision 18), `no-for-test-accessor` (M2), `no-static-in-pure-lib` (T0), `no-target-cfg-in-neutral` (L2), each with a shrinking baseline; and the facet rules E1, E2, E4, E5 of service-shape 2.10 with Facets 1 | Yes. The migration plan lands the rules in W0 with shrinking baselines (it needs Em's yes); the facet rules E1, E2, E4, E5 land with Facets 1 |
| 26 | **A uniform member listing.** Whether the workbench lists every collection's members in one format (number, key, source, owning module). It is the trigger for a `Collection` trait (decision 11) and a product choice | The amendment now, the listing later |
| 27 | **Registries own identity, the chain owns placement.** Nothing registers through the chain; the runtime stays the one registration path; a module kind names a stage only when a second kind needs a placement choice (A3, "Registries own identity, the chain owns placement") | Yes (agreed by Em, 2026-12-16) |

## Open items

Blocking: the fourth row of C3 (an absent port value against service-shape R3), fixed in facet step 4 (service-shape 2.9).

Can wait: the items of R5, and:

- `docs/plans/shortcuts.md` has no section 8.17 and no `header_items` on this branch; the action-registry and binder text comes from the shortcuts session's review notes. Section 8.8b is on the branch (`:301`). Confirm before the action registry moves.
- Findings to fix: the roles-table line `docs/ARCHITECTURE.md:227` and the design-system plan name an fx import of `machines` (`dk_machine_glyph_set`) as the one exception. No such symbol or import exists in `services/`, `sdk/` or any `module.toml`; fx uses `dkrt_svc_bitmap`. This PR drops the claimed exception from the line (keeping "never another service"); decision 8 rewrites the line when the surface rule is agreed, and the design-system plan's mention is for its lane to correct.
- Whether `patchkit objdiff` reads `.dks` service objects (plan step G1).
- Whether `FakeCore` can fail a row write on cue (M3).
- Decisions 19 to 26 (service-shape section 11): the shared crate, lfo on the Syntakt, the project binding mismatch, the `DKRT_ASSIGN` layout, the template as the one to copy, `services/bitmap`, the new lint rules, the uniform member listing.
- Decision 18: the hook-context core entry for draw and event (shape, whether `ModuleCall::run` is safe in a hook, cost per draw).
- Which sizes the maps could not read: `lfo.dks`, `samples.dks`, and the machines `out/` against `dist/` disagreement; step 0 replaces them.

# Appendix: the domain reference

The nouns, the per-device differences and the signal paths the parts above refer to. Unchanged in substance from the earlier draft.

## R1. Glossary

One word per noun in new code and docs. `Sound` is the code word (DT2 and DN2 manuals say "preset", Syntakt "sound"; firmware says `Sound`, an array of s16, 71 halfwords on DT2 and 101 on DN2) [read, finding 100]. "Track" means the sequencer lane only.

| Noun | What it is | Parent | Count DT2 / DN2 / ST | Lifecycle |
| --- | --- | --- | --- | --- |
| +Drive | eMMC store of projects, library presets, sounds, kits, samples | device | 1 | Fixed-capacity slot tables (projects 128 x 4 MiB, sounds 2048 x 1 KiB) [read, finding 14] |
| Project | whole working state: patterns, songs, settings, pool | +Drive slot | 1 active, 128 stored | Boots to the active project; a working copy is rewritten at every start |
| Bank | addressing: 8 banks A-H x 16 | project | 8 | No object of its own [inferred] |
| Pattern | trigs, p-locks, per-track defaults, length, scale, tempo, swing; DT2 and DN2 add its kit, ST its 12 sounds | project | 128 | Edited live in RAM, saved with the project; temp-save is a RAM restore point |
| Kit | per-pattern set of Sounds plus levels, sends, compressor, master drive | pattern, 1:1 | 1 per pattern / same / not a user object | An imported copy, never linked to the library |
| Sound | one track's complete sound: machine plus SYN, FLTR, AMP, FX, LFO parameters | kit (DT2, DN2) or pattern (ST) | 16 / 16 / 12 | Loaded from the library or pool as an independent copy |
| Pool | the Sounds (and DT2 samples) that can be p-locked | project | 128 | Explicit copy into the pool |
| Sample | mono or stereo 16-bit 48 kHz audio | +Drive bank | DT2 1016 slots; DN2 none; ST 64 fixed slots | DT2 by hash; ST read at restart |
| Track | one sequencer lane (length, scale, micro timing, MIDI channel) | pattern | 16 / 16 / 12 plus the FX track | Audio or MIDI, decided by its machine |
| Machine | engine class of a track | track (a byte in the Sound) | DT2 7 stock, DN2 5, ST 45 ids | Changed at run time through the commit wrapper |
| Voice | rendering engine instance | DSP side | DT2 16 stereo, one per track; DN2 16 slots per note; ST 8 digital (peer) plus 4 analog (hardware) | DN2 allocates at note-on |
| Trig | one step event: note, velocity, length, condition, micro timing | track step | up to 128 steps per track; ST about 64 [open] | Flag word per step plus note records [read, finding 196] |
| P-lock | per-step parameter override | pattern lock lanes | 80 / 80 / 72 distinct parameters per pattern | The lane budget is per pattern, not per trig |
| Preset or sound lock | per-step switch of the Sound to a pool entry | trig | preset lock; ST sound lock | Needs pool membership |
| Condition | PRE, NEI, 1ST, LST, A:B, probability | trig | all | The evaluator keeps per-track pass counters |
| LFO | modulation source: destination, wave, speed, depth, fade | track | 3 per audio track (DT2, DN2), 2 on ST [inferred] | State per track on DT2 [inferred], per voice slot on DN2 |
| Send FX | shared effect with a per-track send amount | kit (DT2, DN2), pattern (ST) | DT2 and DN2: chorus, delay, reverb; ST: delay, reverb | |
| Master FX | mixer, compressor, master overdrive; on ST the Analog FX block | kit; ST pattern and FX track | one chain | |
| FX track | 13th sequencer track driving the Analog FX block | pattern | ST only | Own trigs, p-locks, LFOs |
| Song | arrangement of pattern rows | project | 16 songs x 99 rows | Persisted with the project |

Our own nouns, which the firmware has no word for: **module** (a `.dkm` with records), **record kind** (PARAM, MACHINE, PAGE, ACTION, EFFECT, LFO_SHAPE, with one owning service each), **placement** (where an effect sits in the chain), **wish** (what a module allows and prefers), **shortcut**, **action** (what a module offers; kinds: command, value, choice; "command", never "trigger", which Elektron's trigs also use; shortcuts.md 8.17), **binder** (owns the bindings of one input kind), **pool entry** (a module's sample slot), **`.dkp` data**.

### Collisions

Names collide today: *Track* is a sequencer lane, a sample-pool entry (`runtime/core/sdk/src/sample_tracks.rs:1`: "the code still says track for an entry"), and a signal-chain bus. *Machine* is a voice type and the emulator's board model. *Kit* is an Elektron kit and the `-kit` packages. *Project* is the Elektron project and Nx `project.json`. *Transport* is the USB SysEx upload (`runtime/core/src/rs/src/transport.rs`) and play state. *Bank* is addressing and a hardware bank in `dksharc` [read, code study s5].

## R2. Concept diagram

```text
  device (data: devices/*.toml, ports/fw, capabilities)
    |
    +-- +Drive -- project --+-- song
    |                       +-- pool (Sounds, samples)
    |                       +-- pattern x128 --+-- kit (DT2, DN2) --+-- Sound x tracks -- machine
    |                                          |                    +-- send and master FX values
    |                                          +-- track --+-- trig -- p-lock, condition
    |                                                       +-- LFO x3
    |
    +-- DSP side: voice, send FX bus, mixer, master

  digikit adds, owned (not in the firmware):
    module --> records: machine, parameter rows, page, effect (wish -> placement), lfo shape, shortcut
    sample pool entry, .dkp data, card store
```

## R3. What differs by device (as data or facets)

| Difference | DT2 | DN2 | Syntakt | Carried as |
| --- | --- | --- | --- | --- |
| Tracks | 16 | 16 | 12 plus FX track (13 tick passes) | `[digikit] tracks`; the FX track in `TracksFacet` as data |
| Track class | any machine on any track | same | fixed voice type per track (8 digital, 3 analog drum, 1 cymbal) | machine permit table; facet |
| Kit | user object | user object | not user-visible (firmware has a `KitActive`) | capability |
| Voices | one per track | allocated per note (steal, reuse, unison) | 8 on a peer ColdFire, 4 analog on hardware | `dsp` capability, facet |
| Samples | pool of 1016, hash, sample lock | none | 64 fixed slots, restart to apply | `[storage]`, capability |
| Machine family | sample playback | FM, wavetable | digital and analog drums | module data |
| FX chain | SHARC: chorus, delay, reverb, compressor | same | delay, reverb and the Analog FX block with per-source pre or post | `[chain]` tables |
| Card | path filesystem | slots | slots, no HMAC seal | `[card]` |
| MIDI track | 4-note chord, 16 CC | 16 notes, 16 CC | 4-note chord, 8 CC | data |
| P-lock lanes | 80 | 80 | 72 | data |
| Extras | perform kit, preset and sample lock | arpeggiator, voice setup | trig modifiers, track relations | capability |

Per-device rules follow service-shape section 2: a number is data, a behaviour is a facet trait with one impl per device, an impossible feature is a declared capability, and a missing impl fails the build.

## R4. Signal paths

```text
DT2:  sample -> SRC machine -> BR/ODRV/SRR -> base-width -> FLTR machine(+env) -> SRR post -> AMP(+env) -> PAN -> TRK LEV --\
                                  per-voice sends -> CHORUS -> DELAY -> REVERB (returns) --------------------------------------+-> MIXER -> COMP -> MASTER OD -> OUT
DN2:  SYN machine -> BIT RED -> [OD|SRR|BW] -> FLTR machine(+env) -> [OD|SRR|BW] -> AMP(+env) -> PAN -> MIXER -> COMP -> MASTER OD -> OUT, PHONES
                                  sends: CHORUS -> {DELAY, REVERB}; DELAY -> REVERB; returns -> MIXER
ST:   digital (peer CPU): DSG -> ODRV -> BASE-WIDTH -> MM FILTER -> AMP -> PAN --+
      analog (hardware, driven by MAIN): ASG + NOISE -> ODRV -> MM FILTER -> AMP -> PAN --+-> sends DELAY -> REVERB -> returns
      voices, EXT IN, returns -(per-source pre or post)-> [ANALOG FX: DRIVE -> FILTER -> AMP] -> MAIN MIX -> OUTPUTS
```

On DT2 and DN2 the voices, sends and master run on the SHARC (`dsp = "sharc"`); on the Syntakt MAIN mixes the peer's voices itself, and the location of delay and reverb is **[open]** (chain plan, P5).

## R5. Open questions carried over

Blocking: only the fourth row of C3 (an absent port value against R3). Whether the Syntakt has track-length values decides between a Syntakt impl and a capability [open].

Can wait:

- Syntakt mixer, delay and reverb location (chain P5).
- Syntakt kit semantics: does the firmware serialize a kit on the Syntakt at all?
- DN2 pattern, kit and Sound layouts beyond the offsets already read.
- DT2 LFO state: per track or per voice.
- The FX p-lock path (fx-host step 0).
- Whether a stock modulation sum point exists (A5.9).
- Whether an fx route swap can skip the reload (A5.6).

