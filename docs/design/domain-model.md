# Domain model: what we own, what we view, and where each noun lives

Status: proposed, for Em's review (2026-12-16). Nothing is built. Marks: **[read]** read in the tree at 38d450911 (this branch), **[inferred]** concluded from what was read, **[open]** undecided or unmeasured.

Sources read: AGENTS.md, docs/ARCHITECTURE.md (service roles table), `docs/design/device-facets.md`, `docs/design/fx-host-model.md`, `docs/design/device-data.md`, `docs/plans/signal-chain-model.md`, `docs/plans/sequencer-change.md`, `docs/plans/extension-model.md`, and four working notes: two device and code studies, and two architect passes (pass 2 corrects pass 1 where they differ). The device facts come from the manuals and findings; the DT2 manual in the tree is OS 1.03A, the device is analysed on 1.17. Every `file:line` below was re-read on this branch.

The architect's decisions are written up here as settled content. The decisions for Em are in section 11.

## 1. Problem

digikit patches a running Elektron firmware. The firmware owns the project, bank, pattern, trig, p-lock, kit and Sound; our code owns what digikit adds: modules, machine types and rows, effect records, chain placements, LFO shapes, shortcuts, the sample pool, `.dkp` data, the card store and the device facts [read, code study s0]. But our code is organised by firmware seam (hook, anchor, record kind), not by noun. Three results:

1. **Hotspots mix responsibilities.** `services/machines` holds the registry, parameter rows, DSP voice rows, the turn rule, held keys, native page composition and drawing, and firmware glue in one owner (`services/machines/src/machines.rs:39`) [read]. `services/fx` mixes the route decision with the settings key `fx/route/<id>` and a UI list (`services/fx/src/fxsend/route.rs:11-48`, `services/fx/src/routing.rs:1-7`) [read]. `DkSession` carries about 85 methods from framing to calibration (`packages/dk-session/src/dkupload-core.ts`, 2395 lines) [read, code study]. Others: `services/project` engine, `services/samples`, `services/lfo/src/graph.rs`, `packages/patchkit-module`.
2. **The same noun is modelled several times.**
   - *Route* has six spellings: `dkchain::Route`, the fx flags and constants (`fxsend/layout.rs:4-6`, `fxsend/route.rs:11-48`), `sdk/decl/page.toml` `DK_ROUTE_*`, `DkEffectRow` masks (`dkupload-core.ts:834-843`), `packages/sharc-rig-kit/src/fx.ts:66-67`, and `workbench-core/src/calibration/effects.ts:4`. `services/fx` does not link `dkchain` (`services/fx/Cargo.toml:11-16`; adopting it is chain P3).
   - *Kit and Sound layout*: read by core (`runtime/core/src/rs/src/stock_kit.rs:11-28`), the fx service (generated `kit_ptr`, `array_off`, `services/fx/src/fxpage/tables.rs:7-20`), a regression test (`tests/regression/runtime/fx-track-ui.ts:45-65`) and a Python helper with DT2-only literals (`tools/control/emu_session.py:919-920`).
   - *Track count*: `[digikit] tracks` is the data (`devices/syntakt.toml:211`), yet `TRACKS = 16` sits in `packages/sharc-rig-kit/src/fx.ts:51` and the send layout in `fxsend/layout.rs:10`.
   - *Device facts* have four readers that share no validator (`docs/design/device-data.md:36-49`).
3. **Names collide.** *Track* is a sequencer lane, a sample-pool entry (`runtime/core/sdk/src/sample_tracks.rs:1`: "the code still says track for an entry"), and a signal-chain bus. *Machine* is a voice type and the emulator's board model. *Kit* is an Elektron kit and the `-kit` packages. *Project* is the Elektron project and Nx `project.json`. *Transport* is the USB SysEx upload (`runtime/core/src/rs/src/transport.rs`) and play state. *Bank* is addressing and a hardware bank in `dksharc` [read, code study s5].

The question is how much of the Elektron domain we should model. The answer of this document: model what we own, view what we do not, and name the owner of each duplicate.

## 2. The domain

### 2.1 Glossary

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

### 2.2 Concept diagram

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

### 2.3 What differs by device (as data or facets)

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

Per-device rules follow device-facets: a number is data, a behaviour is a facet trait with one impl per device, an impossible feature is a declared capability, and a missing impl fails the build.

### 2.4 Signal paths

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

## 3. Two kinds of owner

The central decision: every noun is either **owned** or a **view**.

- **Owned by us:** module registry, machine types and rows, our parameters and pages, effect records, chain placements, LFO shapes, shortcuts, pool entries, `.dkp` data, card store, device facts. One owner type holds the state, private, with verb methods.
- **View onto stock:** project, bank, pattern, track record, trig, p-lock, condition, kit, Sound, song, tempo and play state. A view is a facet trait with narrow typed reads, implemented per device over port values. It keeps no state beyond one snapshot and writes only through stock setters.

The pattern already works: `PatternFields::read` takes the pattern pointer once and reads four fields from that record (`services/sequencer/src/pattern_fields.rs:21-25`, `services/sequencer/dks/src/pattern.rs:36-61`), and `TracksFacet` landed in #1235 (`services/sequencer/src/tracks_facet.rs:16-21`) [read]. Where the rule is missing, each consumer repeats the kit and Sound address arithmetic (section 1, point 2).

Rejected: a full domain model (Pattern, Trig and Kit types in our code). It would be a second copy of stock state with no consumer, and the DN2 and Syntakt layouts are mostly unread [open]. Would change it: a feature that must hold stock state across a pattern swap, or own a serializer.

| Noun | Owner type | Crate | Layer |
| --- | --- | --- | --- |
| Module registry, record kinds | registry walker; one owning service per kind | `runtime/core`; services | L2, L3 |
| Machine, parameter, page | `Machines`, `RowTable` | `services/machines`, `services/rows` | L3 |
| Effect record, attachment | `Fx` (and `Attachment`, new) | `services/fx` | L3 |
| Route, placement, wish, planner | `dkchain::{Route, Placement, Wish, Planner}` | `packages/chain` | domain leaf |
| Knob turn rule, UI interaction behaviours | `TurnCurve`, `KnobMotion`; `ListCursor`, `DialogResult`, `PagePeek`, `TextField`, `SidePanel`, `ControlEvent` (draft PR #1232) | `packages/dkcontrols` | domain leaf |
| Machine page composition | part of `Machines` (app-level, built from UI components) | `services/machines` | L3 |
| Waveform fetch/retry rule | status classes in, actions out (ask for window, show NO DETAIL, show peaks) | `services/samples` logic, or a leaf crate at the second use | L3 |
| Waveform zoom feel | `KnobMotion` with a device-data curve | `packages/dkcontrols` | domain leaf |
| LFO shape | `Lfo` (shapes) | `services/lfo` | L3 |
| Mod matrix (parts: `Modulator`, `Assignment`) | one owner, the mod matrix (shortcuts.md 8.17); parts new | `services/lfo` or a successor, [open] | L3 |
| Trig pipeline (stages), step masks, pass clock, track owners | `TrigPipeline`, `StepMasks`, `PassClock`, `TrackOwners` | `services/sequencer` | L3 |
| Shortcut | shortcuts owner | `services/shortcuts` | L3 |
| Pool entry | `Samples` (renamed from `Tracks`) | `services/samples` | L3 |
| `.dkp` data | `ProjectService` | `services/project` | L3 |
| Card store | store format | `dkrt_sdk::store` | L2 |
| Device facts | data files; one reader per language | `devices/*.toml` | data |
| Pattern fields, track record | `PatternFields`, `TracksFacet` | `services/sequencer` | facet (view) |
| Trig, p-lock, condition, play state | views, arriving with a consumer | `services/sequencer` | facet (view) |
| Kit, Sound | `KitView`, `SoundView` over `ParamStore`, `FxParamStoreFacet` | one generated layout beside `DeviceProfile` in `dkrt-abi` | facet (view) |
| Project, bank, song, tempo | no type; index types or port anchors at first use | none | none |

## 4. Boundaries

### 4.1 Layer rules

```text
data (devices/*.toml, ports/fw, sdk/decl)
  <- glue (services/*/dks, runtime/platform, ports/bindings)
  <- facets (*Facet traits, one impl per device)
  <- domain (leaf crates, services/*/src logic, host-tested)
  <- UI (design-system components)
  <- app
```

- Domain leaf crates import no repo crate. Service logic names no anchor and no device. Host code (TS, Python) holds no stock layout; it asks the device-side view. TS gets generated data, never a ported planner (chain plan s4).
- No domain mega-crate. The domain is small leaf crates per side, each created at the second real use: `dkchain` on the sound side (the only entry of `LEAF_CRATES`, `tools/nx/layercheck/leaf-crates.mjs:7`), `dkcontrols` on the control side (no dependencies, `packages/dkcontrols/Cargo.toml:14-15`). `dkcontrols` is the control-behaviour leaf used by UI callers: besides `KnobMotion` and `TurnCurve` it holds the design system's pure interaction behaviours (`ListCursor`, `DialogResult`, `PagePeek`, `TextField`, `SidePanel`, `ControlEvent`, draft PR #1232). It knows no canvas or UI type, so no UI type moves into it. Sequencing views stay as facets in `services/sequencer`, the only consumer. Rejected: a `packages/domain` holding every noun (speculative; the chain plan s7 already refuses a framework).
- A service's page composition is app-level code built from UI components, with domain logic kept in its own files or leaf crates. The machines service owning and generating machine pages (design-system plan phase 5) is therefore not a layer violation, and page composition stays a named part of the machines service in any split.
- The waveform is a draw-only `waveform` UI component plus pure behaviour, decided once here (component constraints: `docs/design/device-facets.md` section 6.1). The fetch/retry rule lives in the samples domain (`services/samples` logic, or a leaf crate at the second use). The zoom feel lives in `dkcontrols` (`KnobMotion` with a device-data curve).
- Enforcement uses what exists: `layercheck` with `LEAF_CRATES` gaining each new leaf, device-facets E1-E5, the chain plan P4 second-spelling lint. No new vocabulary lint.

### 4.2 The service-surface rule

Em's fear is that the product is homogeneous modules plus services that only hook the runtime and firmware. It is partly true. The ARCHITECTURE roles table says a service depends on the core and platform adapters, "never another service" (`docs/ARCHITECTURE.md:221`), so shared nouns (track, parameter, kit) are copied per service [read]. Pure rules can already live in leaf crates that any service links. Stock access goes through one view per noun. What is missing is a way for one service to use another's behaviour.

The rule proposed: **a service may import another service's declared, versioned surface, never its hooks, statics or anchors.** The mechanism exists: `[[service_import]]` with provider name, minimum version and symbols, linked by the loader to the matching provider, and each service's `surface.toml` (`docs/ARCHITECTURE.md:122`, `services/fx/dks/surface.toml`) [read]. The rule changes the text of the roles table (decision 8).

The rule names two kinds of declared import:

- **Hard:** refuses to load without the provider, at a minimum version. `[[service_import]]` is a hard need today, and so are the key-binding needs patchkit writes (shortcuts.md 8.8b: a soft need loads no provider).
- **Soft:** never refuses, used if loaded. This is today's meaning of optional imports; they are positional, so a soft import is appended at the end of the import list.

Bake (the sequencer writing generated trigs through the project service, sequencer-change 12.10) is the first user and uses a **soft** import: the sequencer and mantra must work without the project service (decision 10). It is not speculative.

### 4.3 Module kinds

Module kinds are record kinds owned by exactly one service (`docs/plans/extension-model.md:39-40`): machines owns PARAM, MACHINE, PAGE and the native pages; fx owns EFFECT; lfo owns LFO_SHAPE [read]. A new kind is one record kind plus one owner. Tool modules (mantra, track-solo) extend through surfaces (masks, shortcuts), not records. Actions are not machines-owned: there is ONE action registry owner (shortcuts.md 8.17), in the shortcuts service today, moving out when a second binder arrives. The ACTION record kind and its table belong to that owner.

### 4.4 Dependency graph

```text
machine    fx      lfo-shape   tool (mantra, track-solo)
   |        |         |          |           \
machines    fx       lfo     sequencer ----> project      shortcuts
   | \      | \       |          |
dkcontrols  dkchain   |     TracksFacet, PatternFields
      \       |       |          |
   ParamStore / KitView (shared views) -> per-device facets -> ports, devices/*.toml
```

The arrow `sequencer -> project` is the service-surface rule (bake, a soft import). Everything else is a leaf-crate link or a facet.

Actions and binders (shortcuts.md 8.17): a **binder** owns the bindings of one input kind (key chord, MIDI CC, NRPN, note, encoder turn) and maps an input to an action; the one **action registry** owns what modules offer; a **module** offers actions through its header items (`header_items`, step 2b) and never calls a binder.

```text
module (header items: actions, key bindings)
   -> action registry (one owner; in shortcuts today)
        <- binder (key chord now; MIDI, NRPN, encoder later), layers: module default, user, project
```

A binder invokes an action on the UI task, through one dispatch path. Action ids are stable, since user bindings name them.

### 4.5 One owner for each duplicate

| Duplicate | Owner | Note |
| --- | --- | --- |
| Route (six spellings) | `dkchain::Route`; fx links `dkchain` (chain P3); TS constants generated into each consuming package | `sharc-rig-kit` depends only on `@digi/signal`, so it gets a generated file; no `chain.gen.ts` exists yet |
| Kit and Sound layout | one generated layout plus one `locate` beside `DeviceProfile` in `dkrt-abi`; a leaf crate at the first consumer outside the runtime | TS reads through the parameter observer, not memory walks |
| Track count | `[digikit] tracks` only | remove the literals in `fx.ts:51` and `fxsend/layout.rs:10` |
| "Track" for a pool entry | rename the Rust internals to `Entry`; no SDK symbol changes | |
| Device-facts readers | one Rust reader crate (the `dkports` pattern) for patchkit and the emulator; `@digi/devices` the one TS reader; Python RE-only | `workbench-devices.ts:1-3` keeps workbench facts out of `devices/*.toml` on purpose (every device test keys on those files): leave it |

## 5. Producers

An LFO, an envelope, a generator and the trig pipeline have one shape. Each is an **owned producer**:

| Part | Meaning |
| --- | --- |
| Function | a pure rule over a phase or step: shape math, generator pattern, a trig pipeline stage |
| State | owned: phase, depth, pass counters, per-track claims |
| Clock facet | where the tick comes from: the UI loop, the sequencer pass, a DSP block |
| Sink | where the value goes: a parameter view (`ParamStore`) or a pipeline stage |

The sequencer already follows it. `TrigBuild` is a view of one stock builder call (`services/sequencer/src/trig_build.rs:28-46`), not a producer; the producer is `TrigPipeline`'s stages. The owned parts are `TrigPipeline` and the overlays: `StepMasks`, `TrackOwners` and `PassClock`. "Overlay only" (sequencer-change decision 5, rules never write the pattern) is the owned-versus-view rule [read]. Data reaches resident code the way mantra does it: written from a task, applied by resident code.

Corrections to pass 1: trig and lock views have planned consumers (M2 note edits, bake 12.10, the LEDs 12.5), so they arrive as views in `services/sequencer`, still not a domain crate. The Syntakt track-length values are declared for dt2 and dn2 only (`ports/fw/sequencer.toml:148,211`); plan 12.1 chose `E_NOT_FOUND`, which conflicts with device-facets R3 and R4. **Agreed with the sequencer session:** the Syntakt track length becomes a declared `[capabilities]` entry at facet step 4, with `E_NOT_FOUND` only as a guard and 16 as the fallback from device data. The sequencer session adopts device-facets R3 as the port rule. The Syntakt FX track is `TracksFacet` data. Repeat and Create anchors are dt2-only (`ports/fw/sequencer.toml:74-90`); **agreed:** one capability per Repeat and Create stage.

## 6. Room for what we do not own yet

| Concept | Future slot | Through | Avoid now |
| --- | --- | --- | --- |
| Bank | none (addressing) | an index type in the pattern view | keying our data by pattern RAM address |
| P-lock | sequencer `Locks`, part of Change edits (M2), not its own pipeline stage (overlay; writes via bake) | `PatternWriteFacet`; parameter identity by code | identifying parameters by page position |
| Trig condition | sequencer `Change` rule words | stock state as a read-only view | calling the stock evaluator (sequencer-change 2.3, pass counting) |
| Kit contents | `KitView`, `SoundView` | `ParamStore`, `FxParamStoreFacet` | new raw `kit_ptr` walkers; undeclared use of kit spare bytes |
| Play state, tempo | sequencer `Transport` view | port anchors (dt2-only today) | "transport" meaning upload in new code |

## 7. Extensibility test

Does a plausible next feature fit without re-architecture?

| Scenario | What changes | Re-architecture today? |
| --- | --- | --- |
| FX insert or send | `Wish`, `Planner`, `Attachment`, `FxRoutesFacet` | Yes: several spellings, a reload per change (chain P3, fx-host step 1) |
| Syntakt track FX | `[chain]` site and slots, `fx` capability, peer impls | Yes: `DEVICES: [DeviceFacts; 2]` (`fxpage/tables.rs:7`), `TRACKS = 16` (`fxsend/layout.rs:10`) |
| Module p-lock writes | `Locks` overlay; `PatternWriteFacet` if persisted | Overlay additive; persisting needs the service-surface rule |
| Trig conditions or builder | `Change` rules, an event view, port values | Additive; firmware risk [open] |
| Fourth device | device file, port, facet impls | Yes until the facet steps land (also `services/machines/src/paramapi.rs`) |
| New module kind | a record kind plus one owner | Additive for one owner; blocked when it needs two |
| New LFO | below | Yes |

### 7.1 FX routing

Today the route is spelled as record flags, a setting byte and SDK bits, hand-mapped in `fxsend/route.rs:11-48` with constants from `dkheader` (`fxsend/layout.rs:4-6`). A pick saves `fx/route/<id>` and reloads the module (`services/fx/src/routing.rs:5-7`) [read].

The model: the module declares only a **Wish** (an allowed mask and a default). `dkchain::Planner::place` and `swap` decide (`packages/chain/src/planner.rs:26-76`). An `Attachment` in the fx service owns the current `Placement`, and a change is one idempotent `attach`. An `FxRoutesFacet` applies it per device (Sharc now, Peer later). `Wish`, `Planner` and `Placement` exist in `dkchain`; `Attachment` and `FxRoutesFacet` are new [read]. **[open]** Whether a swap can skip the module reload: the model allows it, the DSP side is unread.

### 7.2 A new LFO

An LFO of our own is owned by us: the stock LFO slots are fixed per track in the Sound [inferred].

- **Owners:** `Shape` (exists) and ONE new owner, the mod matrix planned in shortcuts.md 8.17 (sources to value actions, with a depth). Its parts are a `Modulator` (rate, sync, depth; its state saved through the project) and an `Assignment` (modulator to track and parameter code). They overlap 8.17, so they are not separate owners.
- **Facets:** a tick source, and a destination write that adds a modulation offset. **[open]** Whether a stock sum point exists; writing base values would alter saved kits. "Base versus modulated value" is decided first and is open in 8.17: modulation must not overwrite the user's base value, so either there are two entry points or the modulation owner keeps the base.
- **Blockers today:** the lfo service owns only shapes (`services/lfo/src/lfo.rs:24-36`); `graph.rs` ties shapes to the MOD page tiles; parameter writes work only inside a click (`services/machines/src/paramapi.rs:1-5`); the tick never reaches service code [read].

So the LFO fits section 5 (function, state, clock facet, sink), but needs the owners named above, a clock facet and a write path outside a click. That is a plan of its own, not part of this migration.

## 8. Relation to agreed plans, conflicts and order

| Plan | How this document relates |
| --- | --- |
| Device facets | The facet mechanism for views. `PatternFields` lacks the `Facet` suffix E2 keys on, and `FirmwarePattern` returns `E_NOT_FOUND` when the port lacks a field (`services/sequencer/dks/src/pattern.rs:5,28-34`), against R3 (a declared capability or a required anchor): both fixed in device-facets step 4 |
| Signal chain (`dkchain`) | The owner of Route and placement; fx adopts it in P3 and P4 |
| FX host model | Roles and value kinds in the fx service; adds the layout owner in its step 1 |
| Sequencer change | Overlay only is the owned-versus-view rule (decision 5). 12.8: the device page is the editor and mantra's per-track settings stay its own keys; 12.9: the generator convention (a pure `generate` per folder, declared parameters), one producer shape; 12.10: bake needs the service-surface rule, as a soft import |
| Shortcuts (8.8b, 8.17, step 2b) | Actions are separate from key bindings (8.8b); one action registry owner and binders (8.17, section 4.4); modules offer actions through `header_items` (step 2b); default key bindings give a hard need on `shortcuts`; the action kind is "command" (glossary) |
| Design system | The UI layer above the domain; no domain type enters components |
| Extension model | Record kinds with one owner (section 4.3) |

Four conflicts, with resolutions:

1. **Two fx MINOR repacks.** Chain decision 2 ties the routes byte to P2; fx-host decision 6 defers P2; fx-host step 2 is also an fx MINOR. Resolution: one repack at fx-host step 2.
2. **`fx_slots` named twice.** fx-host section 6 `validate` reads `fx_slots`; chain decision 6 moves it to `[chain.slots]` in P4. P4 updates the rule.
3. **Same files.** fx-host step 1 and chain P3 both rewrite `fxsend/route.rs` and `routing.rs`: one agent, in sequence.
4. **Absent port value against R3.** The `PatternFields` case above; fixed in device-facets step 4. The only blocking item.

Order: machines batch, then samples (with the rename), then a stop for review. Then fx-host 0; fx-host 1 with the layout owner; chain P3; fx-host 2 with the routes byte. Then the sequencer, tests, and the device-data reader.

## 9. Migration

No big-bang; each step is folded into a step that already exists.

| Step | Fold into | Estimate | Confidence |
| --- | --- | --- | --- |
| Pool `Track` to `Entry` rename (static proof) | device-facets step 2 | 0.5 d | high |
| Kit and Sound layout owner | fx-host step 1 | +1 d | medium |
| fx onto `dkchain`, TS route generation | chain P3 and P4 | +0.5 d | medium-high |
| Track-count literals | fx step, device-facets step 5 | 0.25 d | high |
| One Rust device-data reader | after device-facets step 5 | 2-3 d | medium-low (may move the daemon build key and PGO) |
| Project query replacing menu scraping (optional) | new | 3-4 d | low-medium |
| `DkSession` split by concern, pure move (optional) | after target-layer phase 3 | 1.5-2 d | medium |
| `Modulator` and `Assignment` for a new LFO | not estimated | | plan first, **[open]** |

**What not to model** until a consumer exists: bank, pattern body, lock lanes, condition evaluator, song, kit serializer, DN2 voice allocation, tempo, the Syntakt FX track or kit. The `DkSession` and `patchkit-module` splits are not domain work.

## 10. Open questions

Blocking: only item 4 of section 8 (absent port value against R3). Whether the Syntakt has track-length values decides between a Syntakt impl and a capability [open].

Can wait:

- Syntakt mixer, delay and reverb location (chain P5).
- Syntakt kit semantics: does the firmware serialize a kit on the Syntakt at all?
- DN2 pattern, kit and Sound layouts beyond the offsets already read.
- DT2 LFO state: per track or per voice.
- The FX p-lock path (fx-host step 0).
- Whether a stock modulation sum point exists (section 7.2).
- Whether an fx route swap can skip the reload (section 7.1).

## 11. Decisions for Em

Each has a recommendation; the architect's.

1. **Owned versus views.** Adopt the rule (section 3). Recommend: yes.
2. **No domain crate.** Leaf crates at the second use. Recommend: yes.
3. **One glossary.** `Sound` in code; "track" means the sequencer lane only; rename pool internals, not SDK symbols. Recommend: yes.
4. **One fx MINOR** carrying the routes byte and roles; this changes chain decision 2. Recommend: yes.
5. **Host code never holds stock layouts.** The rule now, the project query later. Recommend: rule now, query later.
6. **Device-data reader** after facet step 5, stopping if it forces a PGO retrain. Recommend: yes.
7. **`DkSession` and `patchkit-module` splits are not domain work.** Recommend: defer.
8. **The service-surface rule.** A service may import another's declared, versioned surface; the roles table's "never another service" changes (and the one fx-to-machines exception goes with design system s11). Recommend: yes, with bake as the first user (see 10 for the import kinds).
9. **Mod matrix as the one owner for a new LFO.** Name the mod matrix (shortcuts.md 8.17) as the owner, with `Modulator` and `Assignment` as its parts, in `services/lfo` or a successor. Decide base versus modulated value first, then plan the clock facet and the write path outside a click before any build. Recommend: name the owner now, build later.
10. **Two kinds of declared import.** Hard (refuse to load without the provider, at a minimum version; today's `[[service_import]]`) and soft (never refuse, used if loaded; appended at the end of the import list). Bake uses a soft import to the project service, so the sequencer and mantra work without it. Recommend: both kinds, bake soft.
