# digikit service shape: services, device facets and components

Status: replaced by [the extensible architecture plan](../plans/extensible-architecture.md) (Em, 2026-12-17), whose Phase 0 deletes this file once the rules worth keeping have moved. Do not reshape a service to it. Nothing here is built unless marked **[today]**.

How this relates. This document is the normative reference for what every service looks like: its crate and file layout, its device facets and port seams (the rules for one path on every device), its framework pieces, the pattern catalogue, the other component kinds, and how each is enforced. [domain-model.md](domain-model.md) stays the why: the problems, the layers, the parts of a service, the order of moves (Part C), the test strategy and the decisions. It cites the sections here for what a service looks like; this document cites its Part C moves (M1, M2, L2, S2 and so on). It absorbs and replaces the former `device-facets.md`, whose rules, enforcement rules and decisions now live in section 2. Section 10 lists the changes this document asked of domain-model.md; they are applied there.

Marks: **[today]** read in the code on main, with `file:line` (the citations were read on main at `078bace84` and spot-checked again on the tree after the merge of main into this branch; moved ones are marked); **[proposed]** a sketch drawn from the real code beside it; **[future]** named but not to be built now; **[inferred]** concluded, not read; **[open]** undecided or unmeasured.

Basis. No test, build or firmware query was run; this is a reading. Every byte figure is arithmetic from struct definitions, unmeasured. Section 2.2 keeps the line numbers of the retired document as it read them at `108eab88a` unless marked re-read.

Not read, so cited only through domain-model.md or marked: `docs/design/fx-host-model.md`, `docs/TESTING.md`, `docs/design/digikit-project.md`, `services/project/src/project.rs` and `engine/env.rs`, the internals of `fxpage/` and `fxsend/`, `services/samples/src/{table,tracks,pool,peakwin}.rs`, `services/lfo/dks/src/hooks-ui.s`, `tools/patchkit/pk_modcheck.py`.

Em's constraints as refined: no speculative features or abstractions (an owned LFO 4 now, a trait for one hypothetical user); framework architecture is in scope before a second user when the long-term payoff is clear; no dyn, no heap, static dispatch; assembly-read statics keep their layout; one path on every device with loud absence; L0 to L4 unchanged; only the core enters module code.

Sections: Names; 1 the standard crate; 2 adapters (device facets and port seams: the rules R1 to R6, the enforcement rules E1 to E6, the decisions); 3 the service framework; 4 the LFO worked example; 5 mapping table; 6 pattern catalogue; 7 other component kinds; 8 enforcement; 9 what is not standardised; 10 conflicts, order, what would change a decision; 11 decisions for Em.

---

## Names

Read these first; the sketches use them without repeating the meaning.

| Name | Meaning |
| --- | --- |
| `StableId` | The shared ID type: the hash of a module's ID and its member's ID, shifted left by 8 (hash 0 is a pinned number). It never changes for a member. |
| `MachineId`, `ShapeId` | The `StableId` of a machine, and of an lfo shape, each a newtype in its own service so one cannot be passed for the other. |
| `FirmwareId` | The number the firmware sees for a member (a machine type, a WAVE value); it is given out at boot and may differ between cards. |
| `FirmwareIdAllocator` | The shared piece inside the registries. It answers "which firmware number does this ID get": it gives out free numbers, remembers them across restarts, and keeps them unique per boot. |
| `MachineRegistry`, `ShapeRegistry` | A service's own registry of its members, named after what it registers. It knows every registered member and which firmware number each has, including a member that is not loaded this time. Its verbs are in the next table. |
| settle | Once per boot, before any module loads: choose a firmware number for each ID in this card's selection and save the map. Example: `settle` gives a new machine ID the next free type number. |
| check | Ask whether a module's record may become a member, changing nothing. Example: `check` refuses a machine when no number or row is free. |
| mint | Make the member real: bind its ID to a number and a row and return its `Slot`. Example: `mint` for the same ID twice returns the same `Slot`. |
| retire | Give the member's number and row back; repeating it does nothing. Example: `retire` when a module is unloaded. |
| park | Keep a number reserved for a member that is not loaded (machines only: a MISSING placeholder holds its number so a saved project still plays it). |
| `Machine` | A machine: it owns its `MachineId` (from its module, unchanged) and its `FirmwareId` (from the registry). |
| `Origin` | Who backs a member: `Stock` (the firmware's own) or `Digikit` (ours, in a `Slot`). |
| `Slot` | A small handle of one owner's table; an index, not a pointer. |
| `UndoLog` | The record of undo steps of one plan, claim, publish: the claim pushes into it, and `publish` consumes it by value. |
| pinned number | A firmware number written into the ID itself (hash 0, number in the low byte), so the member always gets that number. |
| seam | A place where one part meets another (a trait, a table, a call) and a test can put a fake in. A port seam is the seam to firmware names for code that must not name them. |
| facet | A trait for what differs per device, with one implementation per device (section 2). |
| characterisation test | A test that records what today's code does, written before the code is changed, so a change in behaviour shows. |
| loud absence | A missing device implementation, table or value fails at compile time or with a logged error, never silently. |
| direct memory read | A test or tool that decodes a service's private table from raw memory (for example `DKRT_ASSIGN`) instead of asking the service, so a change of layout breaks it without any warning in the service's code. |
| shared crate | `services/shared` (`dkrt-svc-shared`): `StableId`, `FirmwareIdAllocator`, `Origin`, `Slot`, `UndoLog` and the builder plumbing. |

---

## 1. The standard service crate

One service is two crates: a neutral crate that holds all behaviour and is host-tested, and a thin per-device service-file crate that holds firmware names, assembler and the C-ABI edge. The sequencer has this shape today; the tree generalises it.

Key: **M** mandatory, **K** when the service owns record kinds, **O** optional (the condition is in brackets), **G** generated.

```text
services/NAME/                       crate dkrt-svc-NAME: #![no_std], no assembler, no firmware name
  Cargo.toml                    M    dependencies only from the allowed set (7)
  src/
    lib.rs                      M    module doc, `mod` lines, `pub use`: the crate's whole public surface, nothing else
    NAME.rs                     M    ROOT: `pub struct Name<..seams and facets..>`, typed verbs, `impl Provider`;
                                     small provider parts (Ticker, Reentry, Describe) sit here
    NAME/tests.rs               M    unit tests of the root's verbs
    records.rs                  K    `impl Records for Name` and the free, pure `validate` (the packer runs the same rule)
    query.rs                    O    `impl Query`                                   [it answers a host query]
    <members>.rs                O    COLLECTION (shapes.rs): members, order, who backs each   [it lists or mints members]
    registry.rs                 O    REGISTRY: settle / check / mint / retire / park over `FirmwareIdAllocator` (3)   [it mints]
    <member>.rs                 O    INSTANCE handle (`Shape(Slot)`, `Effect(u8)`): install, retire, tick, values
                                                                                    [a member has behaviour while loaded]
    <noun>.rs                   O    any other owner, one per file (skip_claims.rs, pass_clock.rs)
    <x>_facet.rs                O    DEVICE FACET trait, `mod dt2; mod dn2; mod st;`, `pub use`   [behaviour differs by device]
    <x>_facet/{dt2,dn2,st}.rs   O    one impl per device in the service's `[targets]`
    <x>_facet/tests.rs          O    the facet contract `contract<T: XFacet>()` and one test that names every impl
    <seam>.rs                   O    PORT SEAM trait and `#[cfg(test)] mod fake`    [it reads or calls firmware]
    <page>/                     O    COMPOSITION: pure layout and raster, draw over Surface/View traits   [it draws]
    dsp/mod.rs                  O    `impl DspPart`                                 [it owns DSP rows]
  tests/
    contract.rs                 M    provider contract suite over `FakeCore` for every device in `[targets]`;
                                     compiles `../dks/src/lib.rs` by `#[path]`
    support/mod.rs              O    shared fixtures of the test files
    <area>/*.device.test.ts     O    device tests (TypeScript)
  dks/                               crate dkrt-svc-NAME-dks: one object per device
    Cargo.toml                  M    staticlib; features dt2 | dn2 | st, exactly one per object
    module.toml                 M    id, role, callback_order, [targets], [[hook]], [[export]], one [[object]] per device
    surface.toml                G    the service surface: version, records, provided imports
    src/lib.rs                  M    `mod` lines, `pub use .. as Owner`, the one `service!(..)` call
    src/device.rs               O    the only device cfg in the service: a `pub use` alias per feature   [it has a facet]
    src/hooks.rs (+ .s)         O    hook entries: decode the event, enter the owner (`with`, `step`, `post`); the only assembler
    src/builder.rs              O    C-ABI exports of the provided imports: `*_call(owner, core, ..)` into root verbs
    src/gen_exports.rs          G    the export list
    src/<seam impl>.rs          O    the firmware impl of each port seam, over `[object.externs]`
```

Evidence that this is today's best practice, not an invention:

| Line of the tree | [today] |
| --- | --- |
| Root in `NAME.rs`, generic over seams and facets | `services/sequencer/src/sequencer.rs:33-36`; `services/shortcuts/src/shortcuts.rs:38` (`Shortcuts<R: KeyRoutine>`); `services/lfo/src/lfo.rs:24`; fixture `tests/fixtures/services/local-count/src/local_count.rs:16` |
| `lib.rs` is mods and `pub use` | `services/shortcuts/src/lib.rs:21-28` [moved by #1222] |
| Facet folder with every impl compiled and a contract beside it | `services/sequencer/src/tracks_facet.rs:8-24`, `tracks_facet/tests.rs:7,23-27` |
| Port seam with a fake beside the trait | `services/sequencer/src/pass_counters.rs:5-37`, `pattern_fields.rs:21-114` |
| `tests/contract.rs` includes the dks source | `services/sequencer/tests/contract.rs:26-29` |
| One object per device, one feature each | `services/sequencer/dks/Cargo.toml:17-21`, `dks/module.toml:32-38,52-58,70-76` |
| The one device cfg is an alias | `services/sequencer/dks/src/device_tracks.rs:2-7` |
| `dks/src/lib.rs` is the `service!` call | `services/sequencer/dks/src/lib.rs:15-26`; enforced by `packages/patchkit/src/svccheck.rs:312,636-639` |
| C-ABI glue enters the owner once and maps "busy" to a status | `services/sequencer/dks/src/builder.rs:197-203`; signature pins `:266-273` |
| Firmware names only under `dks/` | enforced: `svccheck.rs:413-422`; `tools/nx/layercheck/service-crates.mjs:109` |

Where the tooling disagrees with this tree:

- The template puts the owner in `src/records.rs` (`sdk/templates/service/src/records.rs:9`), and service-check requires `src/records.rs` for a service with kinds but no file named after the service (`svccheck.rs:1088-1101`).
- Every real service puts the root in `NAME.rs`.
- `docs/ARCHITECTURE.md:114` and `docs/ENGINEERING.md:9` name `services/shortcuts` as the service to copy, while domain-model A2 names the sequencer.

Decision: the template is the one thing to copy and it mirrors this tree. Both documents then point at the template, with the sequencer named as the built example of a facet.

Rejected alternatives:

- **One crate per service** (no `dks/` split): firmware names and assembler would enter host-tested code; `svccheck.rs:413-422` exists to stop that.
- **A folder per part** (`registry/`, `collection/`): most parts are one file; the layout rule already says split past about 400 lines.
- **Part files mandatory for every service**: the sequencer has no collection and shortcuts has no facet; empty files would be speculative.

---

## 2. Adapters: device facets and port seams

This section is the authoritative text. It replaces the former `docs/design/device-facets.md` (merged #1224, agreed 2026-12-15; removed in the PR that adds this document) and domain-model A2 "Adapters". It carries over everything in that document that is still true. Where the built code or this part's shape differs, 2.11 says which and recommends.

### 2.1 The principle

Device-specific behaviour sits behind traits, so the code above them follows one path on every device. When a device lacks an implementation, the build fails; where the check can only happen at run time, the call returns a typed error and logs. It never degrades silently. This applies to every service and to content modules.

### 2.2 Why (evidence carried over)

The first hardware look at the Syntakt (#1220) found four faults of one shape: a second path for st that nobody compared with the first. Line numbers in this subsection are as that document read them at `108eab88a` unless marked re-read.

- A wrong SRC layout from a parallel layout path: `services/machines/dks/module.toml:105-226`.
- A flat waveform: `E_CHANGED` meant "overview not ready" on the store backing (`services/samples/src/store_pool.rs:154`) and "stale token" elsewhere (`table.rs:199`); a caller cached it as final. `Backing::Store` had no `peaks_window` (`peakwin.rs:471`).
- A dead ZOOM: the encoder path sits under `#[cfg(not(feature = "peer-audio"))]` (`services/machines/dks/src/lib.rs:21`, re-read; the st `service!` is at `:50`).
- Per-device test copies that encoded the wrong output: `modules/machine/digikit/shot/tests/syntakt/smp-turn.device.test.ts` beside `shot/tests/smp-turn.device.test.ts`.

The audit's counts:

| Category | Count | Silent |
| --- | --- | --- |
| A. `cfg`/`#if` selecting device behaviour | 14 Rust sites (11 decisions) + 6 C/asm flags | mostly no; one yes (parking skipped on st) |
| B. Branches on a device name or id | 8 name branches in 6 baseline files, 14 profile-lookup defaults, 1 hard-coded track count, 53 test comparisons | yes |
| C. "Unsupported" defaults, `Option` providers, NULL table entries | about 37 (19 `call_if_bound` sites) | yes |
| D. Parallel implementations of one behaviour | 31 (14 runtime, 9 service, 4 module, 4 patchkit) | by nature |
| E. Status codes with mixed transient/final meaning | 8 codes, about 30 return sites | yes |
| F. Device tests | 117 acceptance records, 0 with `everyDevice`, 6 per-device test families | yes |

Top instances and their state on main:

| Instance | State on main |
| --- | --- |
| `call_if_bound` (`services/machines/dks/src/guard.rs:6-12`), 19 call sites | still there [today] |
| `peer-audio` cfgs in `services/machines/src/machines.rs` (`:361,365,383,493`) | still there [today] |
| `DspKind::of(core.device_id())` in samples | still there, now `samples.rs:219-222` [today] |
| `const TRACKS: u32 = 16` in `services/sequencer/dks/src/pattern.rs` | **fixed**: the bound is `DeviceTracks::count()` (`pattern.rs:43`) |
| Unknown device gives 0 tracks (`sequencer.rs:164`) | **fixed**: `start_in` refuses with `E_REG_DEVICE` (`sequencer.rs:160-167`) |
| Unknown device defaults in `samples/src/files.rs:8-24`, `shortcuts` (the fallback moved with #1222, not re-read) | not re-read |
| `E_CONTRACT`, `E_CHANGED`, `E_NOT_FOUND` with several meanings | not re-read |
| `ALL_DEVICES = ['dt2','dn2']` (`packages/test-support/src/emulator/devices.ts:11`) | not re-read |

Why it keeps happening: a device difference is cheapest to add as a `cfg`, an `else` arm, an `Option` that returns nothing, or an existing status code, and each of those degrades without a signal. The rules below move the failure to the earliest point that can see it: the compiler, the packer, the loader, then the run.

### 2.3 The model: two kinds of adapter

```text
  module (C SDK)             the same calls on every device
      |
  service logic              one path per behaviour; generic over its adapters; no device cfg, name or Option
      |
  DEVICE FACET  (*Facet)     only where the SEQUENCE or MEANING differs by device: one impl per device, in the
      |                      neutral crate, compiled on every build, host-tested by one contract suite
  PORT SEAM                  where the service reads or calls firmware: a trait of raw operations for one concern,
      |                      one firmware impl in dks/ over port externs, one fake beside the trait
  ports + device data        anchors by name (ports/<dev>-<ver>), devices/*.toml, the generated DeviceProfile
```

The retired document drew one adapter kind. The code has two, and naming both is what makes its rule R5 achievable (2.11, conflict 5).

| | Device facet | Port seam |
| --- | --- | --- |
| Answers | "How is it done on this device?" | "Where is this firmware value or call?" |
| Differs by device in | behaviour, order, meaning | addresses and offsets only (port data) |
| Impls | one per device in `[targets]` | exactly two: firmware and fake |
| Lives | trait and impls in the neutral crate (`<x>_facet/`) | trait in the neutral crate, firmware impl under `dks/src/` |
| Chosen | at build, by a `pub use` alias under one cargo feature | by the dks crate's type alias for the owner |
| Proved by | a facet contract suite on the host, every impl | assembly and device tests (the firmware impl is glue only) |
| [today] | `TracksFacet` (`tracks_facet.rs:16`) | `PassCounters` (`pass_counters.rs:5`), `PatternFields` (`pattern_fields.rs:21`), `KeyRoutine` (`shortcuts.rs:38`), `dkrt_abi::fw::Fw` with `FakeFw` (`runtime/core/test-support/src/lib.rs:983-1061`), the `View`/`Surface` traits of `native_page/` |

Rules of the model:

- A **module** sees the SDK contract and never the device. What a device cannot do is declared (R3), not hidden.
- **Service logic** holds each behaviour once and reads device facts from `DeviceProfile`, generated from `devices/*.toml` (`runtime/core/abi/src/profiles.rs:11-140`).
- A **facet** is the smallest trait that names what differs: not "the device" but "how a source page is laid out and turned". Each method's doc says what the service may assume, and returns a typed result for what cannot be done.
- A **per-device impl** holds no decision two devices would share. If two impls repeat a rule, the rule moves up into service logic. A facet impl that needs firmware takes a port seam as a type parameter; it does not name an anchor.
- When the only difference between devices is a number or an address, there is **no facet**: it is device data or port data behind a port seam.
- **Facets are not a layer.** Both adapter kinds live inside L3 and reach firmware only through `CoreApi` and L1 tables.

### 2.4 The built example: `TracksFacet`

```rust
// [today] services/sequencer/src/tracks_facet.rs:8-21: every impl is compiled on every build
mod dn2; mod dt2; mod st;
pub use dn2::Dn2Tracks; pub use dt2::Dt2Tracks; pub use st::StTracks;
pub trait TracksFacet {
    fn device_id() -> u32;   // the owner refuses to start on any other device
    fn count() -> u32;       // a claim names a track below this
}
// tracks_facet/st.rs: `impl TracksFacet for StTracks`, both values from dkrt_abi::profiles::ST (12 tracks, profiles.rs:117)

// [today] sequencer.rs:33-36: the owner is generic; the facet costs no resident byte
pub struct Sequencer<P: PassCounters, T: TracksFacet> { claims: SkipClaims, _device: PhantomData<(P, T)> }

// [today] dks/src/device_tracks.rs:2-7: the one device cfg of the service
#[cfg(feature = "dn2")] pub use dkrt_svc_sequencer::Dn2Tracks as DeviceTracks;
#[cfg(feature = "dt2")] pub use dkrt_svc_sequencer::Dt2Tracks as DeviceTracks;
#[cfg(feature = "st")]  pub use dkrt_svc_sequencer::StTracks  as DeviceTracks;
// dks/src/passes.rs:9
pub type Owner = dkrt_svc_sequencer::Sequencer<FirmwarePasses, DeviceTracks>;

// [today] tracks_facet/tests.rs:7,23-27: the facet contract, run over every impl in one host test
pub(crate) fn contract<T: TracksFacet>() { .. }
#[test] fn every_device_impl_meets_the_contract() { contract::<Dt2Tracks>(); contract::<Dn2Tracks>(); contract::<StTracks>(); }
```

What it proves:

- A facet with no `self` and a zero-sized impl type is free at run time.
- A build with no feature, or two, fails to compile (`device_tracks.rs` doc).
- The provider contract runs the generic owner over each device type (`services/sequencer/tests/contract.rs:42-50`).

What it leaves open: `PassCounters::pass` returns 0 when the port lacks the value (`pass_counters.rs:6`, `dks/src/passes.rs:23-24`). That is a silent absence and breaks R3. It is the blocking open item domain-model already lists (C3, fourth row).

### 2.5 The rules R1 to R6

**R1. One path.**

- No device `cfg` or `#if` inside behaviour code. The only device `cfg` a service has is the alias in `dks/src/device.rs` (amended, 2.11 conflict 2).
- No device-name branches. `tools/lint/rules/no-device-branch.yml` fails a comparison with a device id or name in TS, TSX, JS and Rust under `apps`, `packages`, `runtime`, `services`, `sdk` and `modules`. Its Rust `ignores` is a baseline of 6 files that only shrinks (`no-device-branch.yml:113-119`). Tests, `tools/`, test-support and sharc-rig-kit are outside it today (`:106-112`).
- A device fact that is a number or a flag is data in `devices/*.toml`, not a constant in code.
- The per-device build selection in `module.toml` (`devices = [...]`) is the build-level twin of the alias and stays. It says which object a device gets; it is not behaviour.
- C and assembler flags (`DL_CHAIN_SP`, `DV_ACTIVE_ONE_BIT`, `PA_KNOB_GROUP`) stay (decision 6 below).

**R2. Facet traits have no default methods; static dispatch.**

- A facet trait declares every method without a body. A missing method is a compile error for the impl (`error[E0046]`). No `unimplemented!()`, no neutral-value default. The same holds for port seams.
- Services are generic and monomorphised per device build. Each `.dks` object holds one impl; nothing is chosen at run time.
- `dyn` only where a choice is truly made at run time: a tool that lists all devices, or the emulator host. A service on the card is always static.
- Cost: calls are direct and inlinable. Keep generic parts thin so monomorphisation does not grow code. Measure as 2.8 says.

**R3. A genuinely impossible feature is declared, and its use is loud.**

- "The device cannot do this" is a capability in device data (`[capabilities]`), not an absent function. `devdata.rs` `validate` cross-checks capabilities with tables already (`dsp = "peer"` needs `[container] cf2`).
- The facet returns a typed `Unsupported` for it: `Err(Unsupported::Feature(Cap))` in Rust, one documented SDK status at the C boundary (R4). Never a neutral value, never an `Option` that means nothing.
- A module that needs a capability is checked per (module, device) at build. One checker takes the module's declared needs (capabilities and imports) and each device's profile and port, and refuses the pair with a message naming both. It generalises `needs_device`, `needed_when`, a service's `[targets]`, and "a module id in a patch set that the library lacks is an error". A `[[fx]]` content module on st fails only at load today; under this rule the packer refuses it.
- If an unsupported path is reached at run time anyway (an old module on a new image), it logs an error-level event naming the facet and capability (a `sdk/proto/dk/log` kind) and shows a visible indication. It never succeeds silently.
- **`call_if_bound` goes.** An anchor a facet or seam needs is required for that device's build: a port that lacks it fails `patchkit gen` or the service bind, naming anchor and device. Optional anchors stay only for features that are themselves optional and declared in the module, as `cf.lfo.hook.wave_name3` is (`services/lfo/dks/src/lib.rs:13-24`).
- Unknown device ids: the profile lookup returns a `Result` and the caller fails at start.

**R4. Pinned status semantics.**

- Every SDK status code carries one documented class, **transient** (retry is meaningful) or **final**, and one meaning. The class is a field in `sdk/decl/runtime.toml` `[load.status]`, generated into `dk/core/status.h` and the TS tables; each call's `returns` text names the codes that can occur.
- Fix the mixed codes:
  - `E_CHANGED` becomes "the token you hold is stale" (final for that token).
  - "Overview not ready" gets its own transient code or a documented `E_BUSY`.
  - `E_CONTRACT` returns to "needs another runtime version"; "bad argument" and "feature absent on this device" get their own codes (`E_UNSUPPORTED` for the second).
  - `E_NOT_FOUND` loses its "not yet known" use on the peer host.
  - `E_PEER_NOT_READY` joins the `returns` of every call that can return it.
- A host test per code checks each return site against the declared class. **[open]** how far a generated check can see return sites; start with samples and project.
- A caller then needs no device knowledge: it retries a transient code, caches nothing on it, and treats a final one as final.

**R5. A contract suite per facet.**

- One host suite per facet trait, generic over the trait, run against every device's impl with a fake port seam below it. The suite states what the service relies on.
- It is a unit test (no firmware, no emulator), so it runs in `mise run test:changed`. It replaces the assertions that sit in per-device device tests today.
- It also tests capability: for each declared capability the facet works; for each absent one it returns `Unsupported` and nothing else.
- A new impl passes the suite or does not merge.

**R6. One device test per behaviour on every device.**

- A device test asserts one behaviour and runs on every device that has it. Device facts (a menu position, a key) come from device data, not from a ternary in the test.
- `ALL_DEVICES` is derived from `devices/*.toml` (`devicesOf(has)` reads capabilities). `everyDevice: true` is the default; a record that restricts devices names the capability that restricts them.
- Unknown device ids fail in tests too: the `profiles::DT2` default of `runtime/core/src/rs/src/platform.rs:187` becomes a required argument.
- Per-device copy tests merge into one test per behaviour; the observation that differs (glyph against overlay boxes) is a facet of the test fixture.
- Selection is unchanged: a test that names no device runs on the primary device at merge and on all devices at the milestone proof.

### 2.6 The facet catalogue

Names are proposals. A facet is added when its first migration lands; this list is the order of work, not a spec.

| Service | Adapter | What it holds | State |
| --- | --- | --- | --- |
| sequencer | `TracksFacet` | device id and track count | **built** (2.4) |
| sequencer | `PatternFields`, `PassCounters` (port seams) | pattern offsets, pass counter | built; `PassCounters` must return a `Result` (R3) |
| machines | `SourcePageFacet` | page count, knob codes per page, the draw site, how a turn or click reaches the machine; replaces the SHARC hooks against the st click pair | **[open]** whether dn2's `group`, `type_reader`, `owner_type_load`, `frametype` hooks belong here or in `MachineTypesFacet` |
| machines | `ParamStoreFacet` | read and write a machine parameter by code | proposed |
| machines | `RowsFacet` | the row length as a fact; fails if a recipe is longer (`services/rows/src/lib.rs:87` takes "only the words its row has" today) | proposed |
| machines | `MachineTypesFacet` | assign, evict, load a type; admission (`E_NO_REGISTRY` on SHARC, `E_NO_DSP` on peer) as one `start()` | proposed |
| machines | `VoicesFacet` | install and retire a voice; parking of an absent machine as a method both impls give | proposed |
| machines | `DrawFacet` | text, string, view: the 14 `native.rs` calls | **[open]** whether st gets an impl or the ui-page facet covers it |
| samples | `SamplePoolFacet` | `load`, `check`, `peaks`, `peaks_window`, `play`, `free_frames`, `tick`, `cancel`, `limit`; replaces `enum Backing { Card, Store }` (`services/samples/src/backing.rs:17-20`) and the optional hooks that may be 0 | proposed; the Store impl implements `peaks_window` or declares it `Unsupported` and the picker hides ZOOM |
| samples | `SampleLifetimeFacet` | `detach` and `release` | **[open]** one trait or part of `SamplePoolFacet` |
| samples | `SamplesRootFacet` | the route decision (`runtime/core/src/rs/src/storage/route.rs:30-57`) as a capability plus a typed refusal | proposed |
| fx | `FxSlotsFacet`, `FxHostFacet` | the effect page table per device; install and route | coupled to the FX host model; **[open]** how st offers effects at all |
| project | none | no device code paths found; only the status class of the counter mismatch (R4) | **[open]** confirm on hardware |
| lfo | none today | see 2.11 conflict 4 | changed from the retired document's `LfoWaves` |
| shortcuts | `PanelKeysFacet` | key codes of the device; an unknown device is an error; a key the device lacks is a typed `Unsupported` shown in settings | proposed |
| ui pages | `Page`/`Canvas` | `dk_canvas` is shared already; per-device facts are data | **[open]** whether any facet is needed beyond data |

Content modules stay one path per module. A module with two implementations (`shot`: a SHARC voice and a peer voice) declares them with `requires = { dsp = ... }`; the R3 checker refuses a device no variant covers. Hand-set numbers (`[uses.dt2]`, `[uses.dn2]`, `[uses.st]`) are derived from device data where they come from a device fact **[open]**.

Out of scope: assembler and C platform pairs (`dsp-voice`, `dyndsp`, `dynfx`, `dsp-link` per device). They are one object per device chosen by `module.toml`; they implement the adapters from below and do not call up.

### 2.7 Where an impl lives

- A facet impl that needs only device data and `CoreApi` lives in the neutral crate (`<x>_facet/<dev>.rs`), as `StTracks` does.
- A facet impl that needs firmware is generic over a port seam (`impl<F: Fw> SourcePageFacet for Dt2SourcePage<F>`) and still lives in the neutral crate. The seam's firmware impl lives under `dks/src/` and is one line per anchor.
- A facet impl type is zero-sized and held as `PhantomData<D>` (`sequencer.rs:35`). A value field appears only for a handle taken at start, never for a decision.
- A service with several facets has one device type per device that implements all of them, and one alias in `dks/src/device.rs`. The retired document's decision 2 (many small traits combined in one bound) stands.

### 2.8 Performance and memory

- Static dispatch is zero-cost calls. The expected size change is a reduction (dead arms, guard branches and duplicated `cfg` paths go) with a risk of growth from monomorphisation.
- Measure on the first machines migration, before the second starts:
  1. `.dks` byte sizes for dt2, dn2 and st, before and after.
  2. Stack and static memory. The machines peer voices need 66 KiB of payload buffers on st; do not change that.
  3. One paired A/B on the hot path with `tools/devtools/coupled_ab.py` for dt2 and dn2: ceiling first, then the pair; judge path length with host instruction ratios.
- Stop rule: a regression above A/B noise, or growth past domain-model decision 13's budget, ends the migration and goes back to Em.

### 2.9 Migration and the waveform component

One PR per step. Each PR carries: the trait, the impl per device, the contract suite (R5), the device tests on every device that has the behaviour (R6), the removed forks, and the lint updates. Device proof once per PR at the end.

| Step | Scope | Estimate | Confidence |
| --- | --- | --- | --- |
| 0 | `TracksFacet` spike | **done** | |
| 1. machines | six facets; remove `call_if_bound` and the `peer-audio` cfgs in `machines.rs` | 3 to 4 days | medium |
| 2. samples | `SamplePoolFacet` with `peaks_window` on the Store impl; R4 fixes with the SDK declaration and chooser changes; the sample view leaves shot | 3 days | medium |
| 3. fx with the FX host model | `FxSlotsFacet`, `FxHostFacet`, the st question | 3 days **[open]** | low until the host model is designed |
| 4. sequencer rest, project, lfo, shortcuts | `PassCounters` to a `Result`; `PanelKeysFacet`; project statuses | 2 days | medium |
| 5. tests and tooling | `ALL_DEVICES` from device data, 53 test comparisons, `no-device-branch` on tests, merge of the per-device copies | 2 to 3 days | medium |

Recommendation carried over: do steps 1 and 2, then stop for a review. They hold the #1220 faults and measure the cost of R2.

**The waveform component (step 2).** The sample view leaves shot and becomes part of the design system's SDK. The design-system session owns its API (agreed 2026-12-16); the samples step owns the service calls and status classes. Constraints:

1. **Two parts.** A draw-only component `waveform` (`sdk/include/dk/ui/components/waveform.h`) draws a state value into the canvas box it is given, with no screen coordinates, and takes a trailing `const dk_waveform_style *` (NULL is the stock look, `dk_waveform_style_stock()`). A pure behaviour owns the fetch, retry and zoom rules: the caller owns the state; answers, status classes and ticks go in; actions come out ("ask for window W", "show NO DETAIL", "show peaks"). The module or a thin helper makes the service calls, so the rules are unit-tested with no device.
2. **Classes, not codes.** The behaviour reads the R4 status classes. A transient answer never lands in the peak data, and NO DETAIL clears when a window answers. Both #1220 bugs (`sample_view.c` at `72395b752`) become unit tests.
3. **No allocation in draw.** Peak data is caller-owned; the zoom window is part of the state; zoom and scroll turns go through dkcontrols' `KnobMotion` with a device-data curve, like the other knobs.
4. **Stories and recorded results.** A showcase, the edge cases (loading, transient retry pending, NO DETAIL, deep zoom, clipped peaks, empty sample) and one contract story, with recorded results per device and the clip guard.
5. **Order.** The design system's box-based components and styles merge first. The stock sample editor's waveform geometry is measured from firmware (as finding 203 did) and checked by a second agent before the API is fixed. The change is additive under the `sdk/decl` versioning rules, with Doxygen on every symbol.

### 2.10 Enforcement: E1 to E6

**One tool: ast-grep, not GritQL.** ast-grep is in the repo, the pre-commit hook and CI both run it, rules are YAML, and it parses Rust, C, TypeScript and TSX. Reconsider only if a rule needs a cross-file query a script beside it cannot answer.

**The baseline mechanism.** ast-grep keeps no baseline itself. Two mechanisms sit on top:

- A per-rule `ignores` list of files that broke the rule before it existed. A file leaves when fixed; none joins.
- A JSON ratchet, `config/test-contract-baseline.json`, written by `node tools/lint/test-contract.mjs --write` through `tools/lint/ratchet.mjs`. `--write` only removes entries. CI (`test-contract`, a dependency of `lint`) and the staged hook (`tools/nx/staged-check.mjs ast-grep`) judge findings the same way.

New rules use the ratchet: each adds a key with `{ file: count }` from the scan on the day it lands, and counts only shrink. The hook's `glob` gains `c,h` for the C rules. The sketches below are in the syntax of `no-device-branch.yml`; node kinds are confirmed with `ast-grep --debug-query` in the step that adds each. **None of E1, E2, E4, E5 exists in `tools/lint/rules/` today**; that directory holds `no-device-branch.yml` and three unrelated rules.

**E1. `no-device-cfg` (R1).** Rust and C; paths `services`, `runtime`, `packages` (not the emulator hosts), `modules`, `sdk/src`. Added in step 1.

```yaml
id: no-device-cfg-rust
language: Rust
rule:
  kind: attribute_item
  regex: 'cfg(_attr)?\(.*feature *= *"(peer-audio|dt2|dn2|st)"'
  not:
    precedes: { kind: use_declaration }     # amended: the alias of dks/src/device.rs (2.11 conflict 2)
# plus `files:` limiting the allowed form to `**/dks/src/device*.rs`; a second arm matches `cfg!(feature = "...")`, never allowed
---
id: no-device-cfg-c
language: C
rule:
  any: [{ kind: preproc_if }, { kind: preproc_ifdef }]
  has: { field: condition, regex: 'DL_CHAIN_SP|DV_ACTIVE_ONE_BIT|PA_KNOB_GROUP|DK_DEVICE_\w+' }
  inside: { kind: function_definition, stopBy: end }
```

Baseline: 14 Rust sites and the C sites inside functions. The runtime platform flags at file level do not match (decision 6).

**E2. `no-facet-default-method` (R2).** Rust, added in step 1. A facet is marked by name: a trait whose name ends in `Facet`. A name is a plain `type_identifier` that ast-grep matches reliably; a doc tag or attribute is not.

```yaml
id: no-facet-default-method
language: Rust
rule:
  kind: function_item
  inside:
    kind: declaration_list
    inside: { kind: trait_item, has: { field: name, regex: 'Facet$' } }
```

A method without a body is a `function_signature_item` and passes. A `where Self: Sized` helper is not allowed either. `TracksFacet` passes today, so the rule starts at zero.

**E3. `no-device-branch` extended (R1, R6).** The existing file gains `no-device-branch-c` (C: `strcmp(.., "dt2")`, comparisons of a device id constant) and a `ternary_expression` arm for `device === 'dt2' ? a : b`. The test and helper paths leave `ignores` in step 5. Baseline: the 6 Rust files, and 53 comparisons in 31 test files in the ratchet, driven to zero in step 5.

**E4. `no-call-if-bound` (R3).** Rust, added in step 1 with a baseline of 19 call sites plus the definition.

```yaml
id: no-call-if-bound
language: Rust
rule:
  any:
    - pattern: call_if_bound($$$)
    - kind: function_item
      has: { field: name, regex: '^call_if_bound$' }
```

Allows nothing. When the last site goes, the definition goes and the rule stays at zero.

**E5. `no-default-device-fallback` (R3, R6).** Rust, plus a TypeScript sibling for `?? 'dt2'` and `|| 'dt2'`.

```yaml
id: no-default-device-fallback-rust
language: Rust
rule:
  any:
    - pattern: $X.unwrap_or($D)
    - pattern: $X.unwrap_or_else($$$)
    - pattern: $X.unwrap_or_default()
  has: { regex: 'DT2|DN2|ST\b|profiles::\w+|"dt2"|"dn2"|"st"', stopBy: end }
```

The set of callee names is closed in the first scan so only device and profile fallbacks match. Baseline: the 14 profile-lookup defaults and `platform.rs:187`.

**E6. Status classes (R4): in the SDK generator, not ast-grep.** The generator that writes `dk/core/status.h` and the TS tables fails when a status lacks a `class`, and when a `returns` list names a code that does not exist. This is a schema rule with one owner (`packages/dkdecl`). The per-site check stays a host test. Added in step 2.

| Rule | Language | Baseline at start | Step | Exists today |
| --- | --- | --- | --- | --- |
| `no-device-cfg` | Rust, C | 14 Rust sites, in-function C sites | 1 | no |
| `no-facet-default-method` | Rust | 0 | 1 | no |
| `no-device-branch` | TS, Rust (+ C, tests) | 6 Rust files + 53 test comparisons | exists; C at 1, tests at 5 | yes, unextended |
| `no-call-if-bound` | Rust | 19 sites | 1 | no |
| `no-default-device-fallback` | Rust, TS | 14 defaults + `platform.rs:187` | with each lookup | no |
| status class | generator | n/a | 2 | no |

**The ten decisions Em agreed on 2026-12-15**, kept unless 2.11 amends them:

1. R1 to R3, R5 and R6 are adopted now; R4 comes with step 2.
2. Many small traits, one per concern, combined in a per-device bound.
3. ZOOM is implemented for st; fx is declared unsupported on st until the FX host model exists; each choice is written into `devices/syntakt.toml`.
4. Add `E_UNSUPPORTED` and a transient "not ready" code and re-class `E_CONTRACT` and `E_CHANGED` in one clean break, with the modules in the tree updated in the same PR.
5. `no-device-branch` extends to tests and helpers with a shrinking baseline.
6. C and assembler device flags stay; revisit when a runtime platform object moves to Rust.
7. A missing required anchor is a build failure for the device; the first migration lists what st's `Draw` needs and drops the rest.
8. Run-time `dyn` only in tools and the emulator host.
9. `Tracks` first as a spike (done), then machines.
10. Unknown device ids fail at start in services and in tests.

**Findings to fix separately (carried over, not re-read):** stale references to the removed `tools/nx/device-literals.mjs` in `runtime/core/module.toml:13` and `docs/plans/rc3-briefs.md:226,314`; `sdk/decl/imports/runtime.toml:103` ("DT2 or DN2") and `sdk/decl/runtime.toml:54` (`DSP_H_DEVICE` "1 dt2, 2 dn2") omit st.

### 2.11 Where the retired document conflicts with the code or this shape

| # | The retired document says | The code or this shape says | Recommendation |
| --- | --- | --- | --- |
| 1 | "Nothing is built." | `TracksFacet` is built with three impls, an alias and a contract. Two audit items are fixed (2.2). | Update the status; step 0 is done. |
| 2 | R1: a `cfg` may select which impl **file is compiled** (`#[cfg(feature = ..)] mod st;`). E1 allows a cfg before a `mod` or an `impl .. Facet`. | Every impl is compiled on every build (`tracks_facet.rs:8-10`); the cfg sits on a `pub use` alias in dks (`device_tracks.rs:2-7`). E1 as sketched would flag the built example. | Adopt the built form: it is what lets one host test run every impl (R5). E1's allow-list becomes "before a `use_declaration` in `dks/src/device*.rs`". |
| 3 | Catalogue: `Tracks` holds the count **and** the pattern offsets. | The count is the facet; the offsets are a port seam (`PatternFields`) with one firmware impl over port externs (`dks/src/pattern.rs:19-26`). | Name the two adapter kinds (2.3). Offsets that differ only in value are port data, not a facet. |
| 4 | Catalogue: `LfoWaves` facet; "makes st an explicit `Unsupported` with the capability `lfo` false". | No lfo behaviour differs by device today. The dt2/dn2 difference is an optional hook, declared as data (`services/lfo/dks/src/lib.rs:13-24`). `devices/syntakt.toml` has no `lfo` capability (`:46-52`); it has `[limits] lfo_waves = 0` (`:243`). `lfo.dks` has no st target (`services/lfo/dks/module.toml:16-18`). | No LFO facet now. A device outside a service's `[targets]` has no impl and no object, and the packer refuses its modules. An `St` impl that returns `Unsupported` is needed only when a service is built for st and one concern is absent. Whether to write an explicit `lfo` capability into device data is Em's call (11.4). |
| 5 | R5: the suite runs "against every device's impl with fakes of firmware". Section 2 calls `Fw` plus `DkFw` an existing facet. | An impl that names an anchor must live under `dks/` (`svccheck.rs:413-422`), and the dks firmware paths are not host-run: `dks/src/pattern.rs:70-74` returns `E_NOT_FOUND` on a host build. | The impl-placement rule of 2.7. `Fw` is a port seam, not a facet. |
| 6 | E2 marks facets by the `Facet` suffix. | Port seams carry no suffix, so E2 does not hold them to "no default methods". | A service-check rule: a trait of the neutral crate implemented under `dks/src/` has no method with a body. No renames. |
| 7 | R3: never a neutral value. | `PassCounters::pass` returns 0 for an absent anchor. | Already the blocking open item; fix in step 4. |
| 8 | Sketches take the facet as a value (`device: D`, `make: impl Fn() -> F`). | The built facet has no `self`; the owner holds `PhantomData`. | Zero-sized by default (2.7); domain-model's `device: D` field becomes `PhantomData<D>`. |

One more finding. The lfo contract test picks devices with `ALL.iter().filter(|p| p.dyn_types > 0)` (`services/lfo/tests/contract.rs:216`). `profiles::ST.dyn_types` is 8 (`profiles.rs:116`), so the filter no longer excludes any device **[inferred from the two lines; not run]**. The test's name still says "with a dsp". A proxy fact stands in for the service's own `[targets]`; 8 proposes the contract take its device list from `[targets]`.

What would change these decisions: a facet whose impls cannot be written over a fakeable seam (then that one impl moves to dks and its contract becomes an assembly test); a measured size growth from generic impls (2.8).

### 2.12 Further detail carried over from the retired document

Items of the retired document that no other subsection holds. They are still true unless 2.11 says otherwise.

**Evidence, as that document listed it** (line numbers as read at `108eab88a`):

- `call_if_bound` turns a firmware function whose port anchor is 0 into a no-op with a neutral answer: 19 call sites (`fw.rs` 5, `native.rs` 14). A missing text, draw or view call draws nothing and returns 0 or -1. 196 of dt2's 489 anchor names are absent from st-1.42 (audit).
- The `peer-audio` feature in `services/machines/src/machines.rs:61,82,361,365,383,493` gives two start-up preconditions (`E_NO_REGISTRY` against `E_NO_DSP`), a field that exists on one device only, and at `:493` a tick that skips `parking.park_absent` when peer voices are present, with no marker on the peer path.
- `DspKind::of(device_id)` in the samples service decides whether "no backing" is an error, while `sdk/include/dk/host/dsp_host.h` says "Services never branch on kind".
- Name branches that survive in the `no-device-branch` baseline (the 6 Rust files of R1): `packages/emulator/sharc-peer/src/dsp_core.rs:23` (`if device == "dt2" { "_2" }`), `packages/patchkit-module/src/dkmsynth.rs:175`, `packages/emulator/engine/src/cards.rs:122,193`, `default_card.rs:36`, `plusdrive.rs:83`, `apps/desktop/src-tauri/src/audio_inputs.rs:31`.
- Mixed status codes: `E_CONTRACT` is "bad argument", "feature absent on this device" and "version mismatch" in one code (`sdk/decl/runtime.toml:150` documents only the version meaning); `E_CHANGED` has three meanings (stale token, entry not ready, project counter mismatch; domain-model's problem list counts a fourth, file changed); `E_NOT_FOUND` has three.
- A device test file that names no device never runs on st (the cost of `ALL_DEVICES` being a hand-kept list).

**What the model extends** (read in the retired document): `dkrt_abi::fw::Fw` has 8 required methods and no defaults and the service file's `DkFw` implements it; `Platform` forwards facts to `DeviceProfile`; `Backing` in the samples service dispatches in one place; `dsp_host` parts follow capability. The change is to make that the rule for every concern and to retire the places that do otherwise.

**Detail of the agreed decisions (2.10):**

- Decision 2: many small traits, one per concern, combined in a per-device bound (`Machines<D: MachineFacets>`, where `MachineFacets` only combines the small ones), so a suite tests one concern.
- Decision 3: ZOOM is implemented for st (the hardware look needs it); fx is declared unsupported on st until the FX host model exists; each choice is written into `devices/syntakt.toml`.
- Decision 4: the status-code change is one clean break, with the modules in the tree updated in the same PR (clean breaks are accepted while modules are few).
- Decision 6: C and assembler device flags select one object per device; revisit when a runtime platform object moves to Rust. E1 covers only `#if` inside C function bodies.
- Decision 7: the first migration lists what st's `Draw` needs and drops the rest from that facet, so no anchor is invented for st.

**Detail of the enforcement rules (2.10):**

- E2 marks a facet by name because a name is a plain `type_identifier` that ast-grep matches by `regex`, with no proc macro and no comment parsing; a doc tag is a `line_comment` sibling whose attachment ast-grep does not model reliably, and an attribute needs a derive-like macro. The catalogue names in 2.6 are shorthand; the traits carry the suffix. A trait that is a facet but lacks the suffix is caught in review of the first PR and by the contract suite of R5, which is generic over `*Facet` traits.
- E1 for C: an `#if`, `#ifdef` or `#ifndef` of a device flag inside a function body fails; a guard around whole definitions at file level is a file selector and passes. Runtime platform files under `runtime/core` that use the flags at file level do not match; any that match inside functions are baselined, not fixed now (decision 6).
- E3 removes from its `ignores`, in step 5 when test-support moves: `**/tests/**`, `**/*.test.*`, `packages/test-support/**`, `packages/sharc-rig-kit/**`. A test that must name one device gets it from `devicesOf(has)`; a device id as the value of a table, a record or a fixture parameter, and a device named in prose, are allowed.
- E5 allows a `match` that returns an error for an unknown id, and `unwrap_or` on values that are not device ids. Its callee set (`profile_of`, `DeviceProfile::for_id`) is closed in the first scan.
- Where the rules run: the staged pre-commit hook (`ast-grep` in `lefthook.yml`) and the CI `lint` job through `test-contract`, with the same command and baseline, so a commit that passes the hook passes CI. Whether new rules share `config/test-contract-baseline.json` or a sibling `config/service-shape-baseline.json` [proposed] read by the same `findingProblems` is decided in the first step that adds a rule; one file is preferred.

**Cost and payoff of the migration** (2.9): about 13 to 16 days of agent work spread over the steps, plus the R2 measurement. By AGENTS.md ("before work likely to take more than a day, state payoff and confidence"): the payoff is the removal of the class of fault in 2.2 (silent degrade on a third device) and a cheaper fourth device; confidence in the payoff is medium to high for steps 1, 2 and 4, low for step 3. Steps 1 and 2 are the first stop for review because they hold the #1220 faults and measure the cost of R2; step 3 waits on the FX host model, whose document says the same ([fx-host-model.md](fx-host-model.md)).

**Where each item of the retired document lives now**

| Retired document | Here |
| --- | --- |
| Status, marks, sources | the header; 2.2 |
| 1.1 the four faults; 1.2 audit counts; 1.3 why | 2.2, with the instances above |
| 2 the model and its layers | 2.3 (two adapter kinds; "facets are not a layer"), 2.12 |
| R1 to R6 | 2.5 (R1 amended by 2.11 conflict 2) |
| 4 catalogue (machines, samples, fx, sequencer, project, lfo, shortcuts, ui pages, content modules, out of scope) | 2.6 (sequencer by 2.4; lfo by 2.11 conflict 4) |
| 5 performance and memory | 2.8 |
| 6 migration, 6.1 the waveform component | 2.9 |
| 7 enforcement, E1 to E6, summary table | 2.10, 2.12 |
| 8 decisions 1 to 10 | 2.10, 2.12 |
| 9 findings to fix separately | 2.10 |

---

## 3. The service framework

A framework already exists. It was built one piece at a time and nobody has named it. This section names it, says what it should grow into, and judges each candidate by long-term payoff against cost. Zero dyn and zero heap hold for every candidate.

### 3.1 What exists [today]

| Piece | Where | What it fixes for every service |
| --- | --- | --- |
| `service!` | `runtime/core/svc-rt/src/service.rs:26` | the part tables, the `ProviderRow`, the cell `DK_SVC_OWNER` (`:97`), `dk_module`, the declarations (`dk_svc_declare`, `:117`), the panic handler; hook, fill and patch filters by capability (`:9-12`) |
| `Owner<T>` | `runtime/core/svc-rt/src/owner.rs`, `owner/step.rs:20` | one entry at a time; `with`, `step(input, decide, act)` (a firmware call never runs inside the owner), `post` for queued events |
| `ImportCore` | `runtime/core/svc-rt/src/import_core.rs` | the zero-sized `CoreApi` over the `dkc_*` imports |
| Provider part traits | `runtime/core/abi/src/provider/contract.rs:9`, `parts.rs:15,56,108,136,147,153,170,188,199` | interface B as traits: `Provider`, `Records`, `DspPart`, `Payloads`, `Ticker`, `Query`, `Describe`, `State`, `Reentry`, `ProcessorPart` |
| `ModuleCallback` | `runtime/core/abi/src/module_callback.rs:13,26,39,73` | the one way a service keeps and fires a module's callback (task only) |
| Contract suite | `runtime/core/test-support/src/contract.rs:1-16`; `lib.rs:33-36,43` | the reload property over `FakeCore` (`lib.rs:165`): load, unload, load again leaves the same state; `provider_contract`, `Recipe`, `RowBuilder`, `subject`, `hook_context` |
| `FakeCore`, `FakeFw` | `test-support/src/lib.rs:165,983` | interface C and the firmware page as fakes |
| Builder plumbing | `services/rows/src/builder.rs:10,24,51,59` | `find`, `put_text`, `fail` (first error kept), `Gate` (whose `init` is open; the placeholder handle) |
| `RowTable` | `services/rows/src/row_table.rs` | a lease on a platform table |
| `dkrt_sdk::sticky` | `runtime/core/sdk/src/sticky.rs:13,33,85,144` | the pure number-assignment rule: `Range`, `clean`, `assign` |
| Template and service-check | `sdk/templates/service/`, `packages/patchkit/src/svccheck.rs` | the layout, the `service!` call alone in `dks/src/lib.rs`, hooks equal to the manifest, firmware names only in dks |

### 3.2 The strongest candidate: `FirmwareIdAllocator`

**The concept.** A stable ID is bound to a scarce firmware number; the binding is sticky across boots, persisted, and unique per boot. Two services implement it today.

**Who owns what.**

- A machine owns its ID. The ID comes from its module and never changes. An lfo shape owns its ID the same way.
- Each service has its own registry, named after what it registers: `MachineRegistry` (machines), `ShapeRegistry` (lfo). The verbs are the same by convention: settle, check, mint, retire; park only where needed. A registry knows every registered member and which firmware number each has. The fx service has slots and routes and no firmware numbers of this kind, so it has no such registry.
- The shared piece inside the registries is `FirmwareIdAllocator`. It answers one question, "which firmware number does this ID get": it gives out free numbers, remembers them across restarts, and keeps them unique per boot.
- The number lives in the registry and not only on the machine because numbers are given out at boot before any module loads, and the number of a machine that is not loaded this time must stay reserved.

**Why numbers are scarce and must not move [today].**

- A machine's stable ID is `hash24(<module id>:<machine id>) << 8`; an ID with hash 0 is a pinned firmware number (`services/machines/src/assign.rs:3-5`).
- The service gives each ID a type number in a run-time range. The range is at most 32 numbers, since a number is a bit of a `u32` mask (`sticky.rs:11-16,22-28`).
- A stock project stores the **number**, not the ID: "a project that names the number keeps playing that machine" (`assign.rs:6`).
- IDs are unique per boot: the boot planner refuses a repeat with `E_PLAN_KEY` (`assign.rs:19`, `sticky.rs:6`).
- The limits per device:

| | DT2 | DN2 | Syntakt | Where |
| --- | --- | --- | --- | --- |
| run-time machine types (`dyn_type_first`, `dyn_types`) | 16, 8 | 16, 8 | 64, 8 | `runtime/core/abi/src/profiles.rs:72-73,29-30,115-116` |
| `machine_rows` (types with voice rows) | 8 | 8 | 0 (reservation 8) | `devices/digitakt-ii.toml:205`, `digitone-ii.toml:199`, `syntakt.toml:233,251` |
| `machine_type_rows` | 16 | 24 | 16 | `digitakt-ii.toml:215`, `digitone-ii.toml:209`, `syntakt.toml:242` |
| `lfo_waves` (numbers from 7) | 16 | 32 | 0 | `digitakt-ii.toml:213`, `digitone-ii.toml:207`, `syntakt.toml:243` |
| sticky map entries | 8 (`MAP_N`, `runtime/core/sdk/src/sel.rs:45`) | 8 | 8 | settings key `machines.types` |

**Two copies today, with drift.**

| | machines (`services/machines/src/assign.rs`) | lfo (`services/lfo/src/lfo.rs`) |
| --- | --- | --- |
| This boot's bindings | static `DKRT_ASSIGN`: `magic, n, dirty, map[MAP_N], idx[u32; 64], key, ty` (`:32-54`) | fields of `Lfo`: `n, at[u8; 64], key, num` (`:24-36`) |
| Collect the selection's keys | `sel.keys_of(k, SERVICE_MACHINE, KIND_MACHINE)` (`:172`) | `dkrt_abi::keys::keys_of(core, k, .., &mut keys)` (`:176-183`) |
| Range | the profile's; no profile gives an empty range (`:61-69`) | `waves.range(core).unwrap_or(RANGE)` (`:167`): a silent widest-range fallback |
| Stored map | `machines.types`; legacy bytes while the key is absent (`:132-138`) | `lfo.shapes`; a shorter map accepted, anything else is no map (`:106-117`) |
| Assign | `sticky::assign` with a log closure (`:184-195`) | `sticky::assign` with an **empty** log closure (`:195-203`): an eviction is silent |
| Save | when dirty, legacy or carried; a refused write keeps `dirty` (`:199-206`) | when dirty; the result is dropped (`:205-207`) |
| Reload carry | `carried: Option<[u32; MAP_N]>` (`:158`) | none |
| Resolve | `resolve(core, key)`, pinned numbers handled (`:214-228`) | `number_of(at, key)` (`:52-61`); no pinned case |
| Reverse lookup | `holds(t)`, `hash_of(t)` (`:86,99`) | none |
| Test hook in product code | `seed_for_test` (`:231`) | none |

Both call the same pure rule; each wraps it in about 90 lines of its own, and four behaviours have drifted (log, save result, carry, pinned keys). A third user is in the agreed plan: the extra LFO's slot.

**The types [proposed].** The pure rule stays in `dkrt_sdk::sticky`; the framework adds the owner of one boot's bindings. `StableId` is the one shared ID type; each service wraps it in its own newtype so a shape ID cannot be passed where a machine ID is wanted (newtypes, not aliases: an alias would not stop that).

```rust
// [proposed] shared crate (home: 3.4 row 9)
#[repr(transparent)] pub struct StableId(u32);     // hash24 << 8; hash 0: a pinned number in the low byte
impl StableId { pub fn hash(self) -> u32; pub fn pinned(self) -> Option<FirmwareId>; }
#[repr(transparent)] pub struct FirmwareId(u32);   // the number the firmware sees (a bit of the u32 mask)
// in the services: `pub struct MachineId(StableId);` (machines), `pub struct ShapeId(StableId);` (lfo)

pub struct Numbers { pub service: u32, pub kind: u32, pub setting: &'static [u8] }   // which IDs, where the map is kept

pub struct FirmwareIdAllocator { n: usize, at: [u8; STICKY_KEYS], id: [u32; STICKY_KEYS], num: [u32; STICKY_KEYS] }
impl FirmwareIdAllocator {
    pub const fn new() -> Self;                    // all zero: no ID settled
    /// Once per boot, no module loaded: clean the stored (or carried) map, collect the selection's IDs, assign,
    /// log every assignment and eviction, save when the map changed. `map` is the caller's storage for the sticky map.
    pub fn settle<C: CoreApi>(&mut self, core: &C, sel: &SettleCtx, of: &Numbers, range: Range,
                              map: &mut [u32], carried: Option<&[u32]>) -> Settled;   // { dirty, saved }
    pub fn firmware_id_of(&self, at: u32, id: StableId) -> Option<FirmwareId>;   // this boot's binding; a pinned ID resolves in `range`
    pub fn provides(&self, at: u32, id: StableId) -> bool;
    pub fn bindings(&self) -> impl Iterator<Item = (StableId, FirmwareId)> + '_; // what a project persists (3.3)
}
```

How the two services use it:

```rust
// [proposed] machines: MachineRegistry keeps its map and its parking policy; the numbers come from the shared allocator
pub struct MachineRegistry { allocator: FirmwareIdAllocator, map: [u32; MAP_N], parking: Parking, carry: Carry, .. }
impl MachineRegistry {
    pub fn settle<C: CoreApi>(&mut self, core: &C, s: &SettleCtx)   // allocator.settle(core, s, &MACHINE_NUMBERS, range, &mut self.map, carried)
    pub fn holds(&self, number: FirmwareId) -> bool                  // machines-only: a MISSING placeholder keeps a held number
}
// [proposed] lfo: the map is a local of settle, as today (lfo.rs:169); nothing else changes hands
pub struct ShapeRegistry { allocator: FirmwareIdAllocator, waves: Waves }
```

A machine is the owner of its ID:

```rust
// [proposed] machines
pub struct Machine { id: MachineId, firmware_id: FirmwareId }   // id from the module, never changes; firmware_id from MachineRegistry
```

Where the code keeps a typed handle over asm-read tables (`Machine(Slot)`, decision 10), the storage rule stays: the handle exposes `id()` and `firmware_id()` and the tables keep their layout, so nothing changes in memory.

- **Payoff.** One implementation of a rule whose failure makes a project play the wrong machine. lfo gains the eviction log and the save check it lacks. The reload carry and pinned keys are written once. `seed_for_test` goes, because the type is constructed directly in a test. The project binding of 3.3 has one place to ask.
- **Cost.**
  - Not generic over any type but `C`, so one instantiation per `.dks`, replacing the hand copy.
  - Image: about equal for machines; lfo grows by the log and the save check, tens of bytes **[unmeasured]**.
  - Resident: lfo 0 (the same four fields). machines shrinks by 192 B if `idx[u32; 64]` becomes `at[u8; 64]`.
  - That changes the layout of `DKRT_ASSIGN`, which proof tools peek by its magic (`assign.rs:31`). **[open]** which tool reads it; if one does, the static keeps its layout and holds the registry's words in the same order.
  - Decision 13's budget applies.
- **Rejected alternatives.**
  - Keep two copies: the drift is already real.
  - A `Registry` trait or a generic `Registry<T>` now: only the numbering is common. Machines have missing-machine placeholders and voice rows; lfo has wave-table rows that fall back to the stock sine; fx has slots and routes. Revisit after the LFO pilot and M2, if two registries turn out nearly identical (decision 11).
  - `FirmwareIdAllocator<const MAP: usize>` holding the map: lfo would hold 128 B of map it never reads.
- **Recommendation: yes.** It lands with M2 (`MachineRegistry`), then lfo adopts it in L2 (`ShapeRegistry`).

### 3.3 The project side of identity

What exists [today]:

- The stock project stores numbers: the machine type per track (a byte in the Sound) and the WAVE value of each LFO.
- The key-to-number map is card-global, in the settings record: `machines.types` (`assign.rs:3-8,28`) and `lfo.shapes` (`services/lfo/src/records.rs:38`).
- The `.dkp` of a project holds a module list (tag 1: id and store hash) and per-owner key/value data (tag 2: keys `<owner>/<key>`) (`services/project/src/dkp.rs:4-18`).
- A project load restores the listed modules live, and only adds (`services/project/src/engine/restore.rs:3-10`). Its warnings are `Missing`, `NoFit`, `Refused`, `NotKept` (`restore/module_warning.rs:5-14`).
- Nothing in the `.dkp` records which key a number meant when the project was saved. **[inferred from the format; `project.rs` and the design doc were not read]**

What breaks if a number moves:

1. **Eviction.** When no number is free, `assign` drops the lowest map entry whose key is not in this boot and reuses its number (`sticky.rs:188-207`). A project saved with machine A on number N then plays machine B on N. machines logs this as an error (`assign.rs:191-194`); lfo logs nothing (`lfo.rs:202`).
2. **Another card, or a lost settings record.** The same project and the same modules get numbers by load order (`assign` rule 2). They match the project only by luck.
3. **A module list of a different order** on a card with an empty map: the same.

The rule that follows:

- **Identity is the stable ID.** The firmware number is a cached binding, held by the registry of the service that owns the kind.
- Nothing outside that registry stores a number without its ID.
- **The project persists IDs alongside numbers.** At a stock save, each registry writes `FirmwareIdAllocator::bindings()` into its owner section of the `.dkp` (tag 2), through the project's declared surface. That is the soft service import of domain-model decision 8, whose first user is the sequencer bake; this would be its second.
- At a project load, before the module restore, each registry compares the project's bindings with the card's map. A mismatch is never silent.

What a mismatch does is a behaviour choice for Em (11.5):

| Option | What it does | Cost |
| --- | --- | --- |
| (a) persist and warn | save bindings; on load, a mismatch is a new `ModuleWarning` and one log line | small; no change to what plays |
| (b) project wins | rebind the registry to the project's numbers where the number is free or held by an ID the project does not name; reload the affected modules | settle runs once per boot with no module loaded (`contract.rs:37`), so a rebind means a live unload and reload: a new lifecycle path |
| (c) rewrite the project's numbers | patch the stock Sound bytes | writes stock project data; rejected |

Recommendation: (a) now. It is the smallest step that makes the fault loud. (b) is a later step, once (a) shows how often it happens.

### 3.4 The other candidates

| # | Candidate | Users (today or in the agreed plan) | Long-term payoff | Cost | Recommendation |
| --- | --- | --- | --- | --- | --- |
| 1 | `FirmwareIdAllocator`, `StableId`, `FirmwareId` (`MachineId`, `ShapeId` in the services) | machines, lfo; extra LFO later | 3.2 | 3.2 | **Yes, at M2** |
| 2 | `UndoLog<U: Copy, const N: usize>`: the undo log of plan/claim/publish. `push(undo)`, `unwind(self, f)` in reverse; `publish` takes it by value | M3 (machines), F3 (fx), L2 (lfo): all in the agreed order (decision 14, 15) | "A failure leaves the state as it was" is written and tested once; a claim cannot be published twice or dropped unnoticed (`#[must_use]`, moved by value) | about 30 lines; one instantiation per (U, N), each a push and a reverse loop that inline; expected within decision 13 **[unmeasured]**; `U` is a small per-service enum, so no closure, no dyn | **Yes, at M3** (the first user), with a failure-injection helper in test-support: fail at step k for every k, compare state |
| 3 | Parts layout generated by the template and checked by service-check | every service | a reader who knows one service can open any other; the template stops contradicting the code (1) | zero bytes; one template edit, one service-check edit | **Yes, now** (no code moves) |
| 4 | Facet contract harness | `tracks_facet/tests.rs` today; six machines facets next | a missing impl for a device is loud before a device run | test-only | **Convention plus a layout check**, no macro: `contract<T: XFacet>()` and one test naming every impl (as built); service-check requires one impl file per device in `[targets]` and a `tests.rs` (8) |
| 5 | `Origin { Stock(u16), Digikit(Slot) }` and `Slot(u8)` as shared types | M2 (machine list), L2 (shapes); samples and fx later | one vocabulary for "who backs this member" across services and in host listings | zero code; two type definitions | **Yes, with M2**: a type, not a trait |
| 6 | `Collection` trait | none generic over two collections | none that static dispatch can use today | an associated member type in every signature; generic code that nobody calls | **No** (3.5) |
| 7 | `Registry` trait or a generic `Registry<T>`, `Instance` trait | none | none | as 6; only the numbering is common (3.2) | **No**; each service has its own registry (`MachineRegistry`, `ShapeRegistry`), the verbs stay a convention, the shared part is the struct of row 1 |
| 8 | Shared `Refusal` enum | none: each service refuses for its own reasons | none | a union enum every service would half-use | **No**; the rule is one `From<Refusal> for Status` at the root |
| 9 | A home for rows 1, 2 and 5 (the shared crate) | `services/rows` already holds non-row plumbing (`builder.rs`) | the name says what it is | a new crate `dkrt-svc-shared`, or more non-row files in `dkrt-svc-rows`; zero bytes either way (static libraries) | **Em's call (11.3)**; recommended: a new shared crate when row 1 lands, with `builder.rs` moved on static proof |
| 10 | Hook-context module entry in the core | machines draw and event (`services/machines/dks/src/native.rs:409-416,428-433`) | the unload-safety check stays in the core for every service that draws | one extra call per draw and event, measured | Already domain-model decision 18; recommended (a). It is framework, and it gates rule `no-module-fn-call` (8) |
| 11 | Wrong-device guard in `service!` | sequencer (`sequencer.rs:160-167`); every facetted service next | three lines not repeated | a macro argument | **Wait**: the loader already picks the object by device; hoist when a third service repeats it |
| 12 | One lock for tests over shared statics | `contract::locked` exists (imported at `services/sequencer/tests/contract.rs:14`); hand copies at `services/lfo/tests/contract.rs:62`, `services/sequencer/src/lib.rs:21-22`, `services/fx/src/lib.rs:22-23` | tests stop inventing locks | none | **Convention**: use `locked`; better, move state the assembly does not read out of statics, and the lock goes |

What stays convention, on purpose: the verbs of a Collection, Registry and Instance; the names of part files; the `Refusal` enum; "hook decodes, owner decides" (the framework piece is `Owner::step`, which exists).

### 3.5 Decision 11 revisited

Decision 11 says: no `Collection` trait; a convention of members with `Origin::{Stock, Digikit}` and the same verbs; revisit when a consumer iterates across collections of two kinds.

**Recommendation: keep "no Collection trait", and amend the decision.** Em's point about machine IDs and firmware limits is right, and it is about identity and allocation, not about iteration. So:

- **Becomes framework:** identity (`StableId`, `FirmwareId`), allocation (`FirmwareIdAllocator`), the backing vocabulary (`Origin`, `Slot`), and the transaction (`UndoLog`). Two services already share the first two in copies.
- **Stays convention:** the member storage and the verbs `len`, `source`, `order`, `insert`, `remove`. Each collection's storage is a different static the assembly reads at fixed offsets (`SHAPES`, the fx rows), so a trait could only abstract accessors nobody calls generically.
- **The trigger to revisit stays** and gets a concrete candidate: a host query that lists the members of any collection in one row format (number, ID, origin, owning module). lfo and shortcuts each answer `Q_LIST` with their own payload today (`services/lfo/src/query.rs:12`; `services/shortcuts/src/query.rs:22`). If the workbench is to show "what is registered where" uniformly, that query is the second consumer and the trait is then worth it. That is a product choice (11.2).

**Record beside decision 11: no generic `Registry<T>` now.** Only the numbering is common (`FirmwareIdAllocator`). Machines have missing-machine placeholders and voice rows; lfo has wave-table rows that fall back to the stock sine; fx has slots and routes. Each service keeps its own registry (`MachineRegistry`, `ShapeRegistry`). Revisit after the LFO pilot and M2: if two registries turn out nearly identical, a generic one is then worth drawing.

A registry answers identity only; where a member may sit in the audio is the chain's job and nothing registers through it: see [registries own identity, the chain owns placement](domain-model.md#registries-own-identity-the-chain-owns-placement).

Rejected: a `Collection<Member>` trait now. It has no generic caller, so it would be exactly the abstraction for a hypothetical user that the constraint forbids.

### 3.6 The module framework (C SDK)

What exists [today]:

- One entry: `const dk_module_def dk_module` with `init`, `fini`, `tick`, `menu`, all optional (`sdk/include/dk/core/module.h:47-56`).
- Three ways to declare content:
  - **Builder calls** in `init`: `dk_machine_add`, `dk_machine_add_page`, `dk_machine_page_add_param` (`sdk/templates/machine/src/module.c:9-11`). A refused call returns a placeholder and the first error is kept (`services/rows/src/builder.rs:51,59-78`).
  - **Typed records**: `dk_lfo_shape_add(ctx, bytes, len)`, a generated inline over `dk_record_add` (`sdk/include/dk/shared/records.h:35-38`).
  - **Const tables** read through the module's exports: `dk_module_actions[]`, `dk_module_key_bindings[]` (`modules/tool/digikit/track-solo/src/c/track_solo.c:28-43`).
- One callback shape: `void (*)(void *arg, uint32_t index)` (`runtime/core/abi/src/core_api.rs:19`), fired by the core only.
- Imports carry a context (`context="init"`) and a `since` version (`sdk/decl/imports/sequencer.toml`).
- Templates per kind: `sdk/templates/{machine,fx,lfo-shape,tool}`.

What it should grow into is a rule for choosing among the three declaration styles and a standard file split (7.1). No new mechanism, and no C macros.

| Content is | Use | Why |
| --- | --- | --- |
| static data known at pack time (actions, bindings, shapes) | a const table or a typed record | the packer checks it; no init code; nothing to undo |
| something the module writes to or is called back on later (a parameter handle, a page, a callback) | builder calls | the handle outlives `init` |
| never | a hand-assembled raw record | the typed inline is the contract |

### 3.7 The pure-library convention

The framework for pure code is the absence of framework: no `dkrt-abi`, no statics, no device names, `#![no_std]`, one noun per file, tests beside the code. `dkcontrols` and `dkchain` already follow it (7.2). The only growth proposed is enforcement: both in `LEAF_CRATES`, and a rule against statics (8).

---

## 4. Worked example: the LFO service in this shape

### 4.1 What it is today [today]

- Root `Lfo` (`services/lfo/src/lfo.rs:24-36`); `Provider` at `:130` (`start_in` `:133-141`, `detach` `:145-160`, `settle` `:163-208`).
- `Records` in `records.rs:50` (`check` `:55-134`, `apply` `:136-197`); free `validate` at `:44`. `Query` in `query.rs:12`.
- No `Ticker`, no instance type, no parameter path, no page of its own, no provided import.
- State in four statics: `SHAPES` (`shapes.rs:30`), `GRAPHS` and `MASK` (`graph.rs:98-99`), `WAVE` (`wave.rs:23`).
- One fact, "this shape is installed", lives in three stores (the table row, `SHAPES`, the graph slot), kept equal by hand in `records.rs:136-197` and `lfo.rs:145-160`.
- The neutral crate reads a firmware symbol under a target cfg (`lfo.rs:16-21,81-94`); on a host build "nothing is set, and the service writes no row" (`:79-80`).
- `lib.rs` makes all nine modules `pub` (`lib.rs:9-17`).
- Built for dt2 and dn2 only (`dks/module.toml:16-18`).

### 4.2 The tree [proposed]

```text
services/lfo/src/
  lib.rs              mods and `pub use` (4.6 d)
  lfo.rs              ROOT `Lfo<W: WaveWords>`: Provider; one call per method
  records.rs          `impl Records` and the free `validate`
  query.rs            `impl Query` (unchanged)
  registry.rs         REGISTRY `ShapeRegistry`: FirmwareIdAllocator + the lease on `lfo_waves`   <- lfo.rs:24-76,96-128,163-208; records.rs:55-134
  shapes.rs           COLLECTION `Shapes` over the static SHAPES (layout unchanged: the name hook reads it)
  shape.rs            INSTANCE handle `Shape(Slot)`: install, retire: the one order of the three stores (move L2)
                                                                             <- records.rs:136-197; lfo.rs:145-160
  tiles.rs            COMPOSITION, pure raster (move L1)                     <- graph.rs:32-95
  graph.rs            the picture store and the hook's lookup                <- graph.rs:97-182
  waves.rs            `Waves`: the lease on the platform table (unchanged)
  wave_words.rs       PORT SEAM `WaveWords` + fake                           <- wave.rs `set_firmware`, lfo.rs:16-21,81-94
  wave.rs             the WAVE rows' stock range (over `WaveWords`)
services/lfo/dks/src/
  lib.rs              `pub type Owner = Lfo<FirmwareWaveWords>;` and the `service!` call (unchanged otherwise)
  hooks.rs, hooks-ui.s  unchanged
  wave_words.rs       `FirmwareWaveWords`: reads the four words the assembler holds
```

The constants file goes (`records.rs:27-40` is domain-model problem 14): each constant moves beside its owner.

### 4.3 Signatures

```rust
// ---- ROOT ---------------------------------------------------------------------------------------------------
// [today] lfo.rs:24-36
pub struct Lfo { n: usize, at: [u8; STICKY_KEYS], key: [u32; STICKY_KEYS], num: [u32; STICKY_KEYS], modules: usize, waves: Waves }

// [proposed] lfo.rs
pub struct Lfo<W: WaveWords> { registry: ShapeRegistry, shapes: Shapes, _fw: PhantomData<W> }

impl<C: CoreApi, W: WaveWords> Provider<C> for Lfo<W> {
    fn start_in(core: &C, slot: &mut MaybeUninit<Self>) -> Result<(), Status>;
        // zero fill, then registry.open(core): refuses to start without the table, so no shape is accepted that no LFO could play
    fn settle(&mut self, core: &C, sel: &SettleCtx);
        // registry.settle(core, sel): this boot's wave numbers (46 lines today, one call here)
    fn detach(&mut self, core: &C, consumer: ConsumerId);
        // every Shape the consumer owns: shape.retire(..); idempotent, also for a module that attached in part
}
impl<C: CoreApi, W: WaveWords> Records<C> for Lfo<W> {       // records.rs; parts.rs:15
    fn validate(..);    // the free `validate` (records.rs:44): the 80-byte record rule, pure
    fn check(..);       // registry.check(&candidate): reads only
    fn apply(..);       // let slot = registry.mint(core, &candidate)?;  Shape(slot).install(..)
}
impl<C: CoreApi, W: WaveWords> Query<C> for Lfo<W> { .. }    // Q_LIST of kept shapes (query.rs:12)

// ---- REGISTRY -----------------------------------------------------------------------------------------------
// [proposed] registry.rs
pub(crate) enum Refusal { NotProvided, NoNumber, TableFull, NoWaveRows, Rule }   // the root maps: E_TABLE_FULL, E_NO_REGISTRY, ..
pub(crate) struct ShapeRegistry { allocator: FirmwareIdAllocator, waves: Waves }
impl ShapeRegistry {
    pub(crate) fn open<C: CoreApi>(&mut self, core: &C) -> Result<(), Status>;          // Waves::open (waves.rs:24)
    pub(crate) fn settle<C: CoreApi>(&mut self, core: &C, sel: &SettleCtx);             // FirmwareIdAllocator::settle; an unbound table is an error, not RANGE
    pub(crate) fn check<C: CoreApi>(&self, core: &C, c: &Candidate<'_>) -> Result<(), Refusal>;
        // key provided by this module? number bound? row free or ours? WAVE rows bound?   (records.rs:55-134)
    pub(crate) fn mint<C: CoreApi>(&mut self, core: &C, c: &Candidate<'_>) -> Result<Slot, Refusal>;
        // the key's number becomes a leased row holding the samples (Waves::put, waves.rs:65); the same key gives the same Slot
    pub(crate) fn retire<C: CoreApi>(&mut self, core: &C, slot: Slot);                  // Waves::release (waves.rs:87); idempotent
    pub(crate) fn owner_of<C: CoreApi>(&self, core: &C, slot: Slot) -> u8;              // Waves::consumer (waves.rs:95)
}
// No `park`: a vacated row plays the stock sine (tests/support/mod.rs:10-11), so there is nothing to hold.

// ---- COLLECTION ---------------------------------------------------------------------------------------------
// [today] shapes.rs:10-30: the storage, unchanged (the UI hook reaches it by symbol, lfo.rs:4)
#[repr(C)] pub(crate) struct Shape { kept, unipolar, name: [u8; 4], samples: [i16; 32] }   // renamed ShapeData below
pub(crate) static mut SHAPES: [Shape; MAX_SHAPES];

// [proposed] shapes.rs
pub(crate) struct Shapes;                                        // zero-sized: a view of the static
impl Shapes {
    pub(crate) fn len(&self) -> usize;                           // the stock waves plus the kept owned ones
    pub(crate) fn source(&self, wave: u32) -> Option<Origin>;    // below 7: Stock(wave); from 7: Digikit(slot) when kept (route.rs:8)
    pub(crate) fn insert(&mut self, slot: Slot, d: &ShapeData);  // today `put` (shapes.rs:137)
    pub(crate) fn remove(&mut self, slot: Slot);                 // today `free` (shapes.rs:146); idempotent
    pub(crate) fn highest(&self) -> Option<Slot>;                // today shapes.rs:59: drives the WAVE maximum
}
pub fn interp(s: &[i16; SAMPLES], phase: u32) -> i32;            // [today] shapes.rs:127: pure

// ---- INSTANCE -----------------------------------------------------------------------------------------------
// [proposed] shape.rs
pub(crate) struct Shape(Slot);
impl Shape {
    pub(crate) fn install<C: CoreApi, W: WaveWords>(self, core: &C, reg: &mut ShapeRegistry, shapes: &mut Shapes, d: &ShapeData)
        -> Result<(), Refusal>;
        // plan     reads only
        // claim    the table row with the samples (the one fallible step; its undo puts the replaced row back, as records.rs:181-183 does)
        // publish  infallible, in this order: Shapes::insert, graph::publish (the picture LAST), wave::sync_range (the WAVE maximum)
    pub(crate) fn retire<C: CoreApi, W: WaveWords>(self, core: &C, reg: &mut ShapeRegistry, shapes: &mut Shapes);
        // the reverse: graph::retract (the picture FIRST), Shapes::remove, wave::sync_range; the lifecycle then vacates the row
}

// ---- PORT SEAM (no device facet: 2.11 conflict 4) ----------------------------------------------------------
// [proposed] wave_words.rs
pub trait WaveWords {
    fn table() -> Result<u32, Unbound>;        // cf.param.data.descriptor_table
    fn rows() -> Result<[u32; 3], Unbound>;    // cf.lfo.data.wave_row.1..3 (dks/module.toml:63-71)
}
// dks/src/wave_words.rs: `impl WaveWords for FirmwareWaveWords` reads DKRT_LFO_FW; the fake sits beside the trait.
```

Two [open] points: whether the assembler reads the static `WAVE` (if not, it moves into the root); and the exact `Records` signatures, which are abridged as domain-model A2 abridges them.

### 4.4 dkcontrols and pages

- **dkcontrols: not used, and not needed.** The LFO page's knobs are stock rows; the service only raises the WAVE parameter's maximum (`wave.rs:62`). Inventing a knob path here would be speculative.
- **Pages: none of its own.** The composition is one picture per shape in the stock LFO page: `tiles.rs` builds it (pure), `graph.rs` stores it, and the hook `lfo_ui_graph` reads it through `graph::lookup(wave, vtable, flag)` (`graph.rs:143`; `dks/src/hooks.rs:45`).

### 4.5 One code path: a module registers a shape

```text
boot, no module loaded     core -> Provider::settle -> ShapeRegistry::settle -> FirmwareIdAllocator::settle
                             the keys of the selection get wave numbers; the map is saved when it changed
module load, init          module.c: dk_lfo_shape_add(ctx, body, 80)  (modules/lfo-shape/digikit/lfo_shapes_1/src/module.c:82-105)
                             the core's collector keeps the record; the service has not been called
commit, check              core -> Records::check -> validate (pure) -> ShapeRegistry::check
                             a refusal here loads nothing and changes nothing
commit, apply              core -> Records::apply -> ShapeRegistry::mint -> Slot
                             Shape(slot).install:  claim    Waves::put  (the row holds the samples)
                                                   publish  Shapes::insert -> graph::publish -> wave::sync_range
the user turns WAVE        stock firmware; our number is now within the maximum
  the page asks the name   hook -> dks/src/hooks.rs dk_lfo_name (:35) -> shapes::name_into (a static read)
  the page asks the picture hook -> dk_lfo_graph (:45) -> graph::lookup (a static read)
                             neither hook enters the owner (the test at tests/contract.rs:237 holds this)
module unload              core -> Provider::detach -> Shape::retire for each slot of the consumer (picture first)
                             the lifecycle vacates the rows: the wave plays the stock sine again
```

### 4.6 The public surface

**(a) What the runtime sees (interface B).** `service!(Owner, "lfo", &KINDS_LFO, parts = [Records, Query], hooks = [..3], fills = [])` (`services/lfo/dks/src/lib.rs:13-24`): the lifecycle table, the `Records` table, the `Query` table and the export `dk_service_query_v1` (`dks/module.toml:53-54`). Three hooks, one optional (`wave_name3`). Unchanged by the proposal.

**(b) What modules see (interface A).**

- In `module.toml`: `type = "lfo-shape"` and `[[record]] kind = "lfo_shape"`.
- In C: `dk_lfo_shape_add(ctx, bytes, len)` and `DK_RECORD_SERVICE_LFO_SHAPE`, `DK_RECORD_KIND_LFO_SHAPE`, `DK_RECORD_LEN_LFO_SHAPE` (`sdk/include/dk/shared/records.h:12-14,35-38`).
- No handle, no callback, no provided import: there is no `sdk/decl/imports/lfo.toml`.

**(c) What other services may see (the service surface, decision 8).** `services/lfo/dks/surface.toml`: `service = "lfo"`, `version = "0.9.0"`, one record, no function. Nothing imports it. It grows only when a real consumer needs a function.

**(d) Everything else is private.** Today every module is `pub` (`lib.rs:9-17`), `Lfo::waves()` is `pub` for tests (`lfo.rs:40`) and `wave::set_firmware` is `pub` for tests (`wave.rs:32`). Proposed `lib.rs`:

```rust
pub use lfo::Lfo;                         // the dks crate names the owner
pub use records::validate;                // the packer and host tools run the rule
pub use wave_words::WaveWords;            // the dks crate implements the seam
pub use shapes::{interp, name_into};      // the name hook's entry; the pure interpolation
pub use graph::lookup;                    // the picture hook's entry
```

Everything else is `pub(crate)`. The rule: `lib.rs`'s `pub use` list is the whole Rust surface of a service, and each line names who needs it.

### 4.7 The extra LFO [future, not built]

Shown only so the shape has room for it. Every step stays [open] until the firmware reads of domain-model A5.9 are done, and "base versus modulated value" is decided first (decision 16).

```rust
// [future] the second collection of this service: the LFO slots of a track
pub trait LfoSlotsFacet { fn device_id() -> u32; fn stock() -> u32; }     // DT2 3, DN2 3, Syntakt 2 [inferred]
//   impls Dt2LfoSlots, Dn2LfoSlots, StLfoSlots; picked in dks/src/device.rs by feature, as DeviceTracks is
pub struct LfoSlots<D: LfoSlotsFacet>;    // source(i): Stock(i) below D::stock(), Digikit(Slot(0)) for the extra one
pub struct Modulator(Slot);               // the owned LFO: phase, rate, depth; reads a shape with `interp`
pub struct ModMatrix { .. }               // the one owner of Assignments and the sink (decision 16)
// seams to read before any build: ModClock, ParamSink, ModStore
```

This is where a device facet first becomes real for lfo (the stock count differs by device and the service would be built for st), and where dkcontrols first applies: the owned LFO's rate and depth knobs turn through `KnobMotion::turn(&curve, counts, coarse, value, min, max)` (`packages/dkcontrols/src/knob_motion.rs:51-67`).

---

## 5. Mapping table: what each service has today and where it goes

Move names (M1, F2, S2, ..) are domain-model Part C's. "Stays" means the file already holds one part.

### machines

| Part | Today | Becomes |
| --- | --- | --- |
| Root | `machines.rs`: `Machines`, 13 fields (`:39-63`); six `*_for_test` (`:140-186`); `peer-audio` cfgs (`:361,365,383,493`) | `machines.rs`, fields grouped by part; accessors go (decision 17); cfgs go behind facets (M1, Facets 1) |
| Collection | `list.rs` (`order`, `:16`); `native_page/table.rs` (`PageTable`) | `machine_list.rs` with `Origin`; `PageTable` stays (M2) |
| Registry | `assign.rs` (static `DKRT_ASSIGN`, `:46`), `parking.rs`, `check.rs`, `registry.rs`, `carry.rs` | `registry.rs` holds `MachineRegistry` over `FirmwareIdAllocator`; a folder by verb past 400 lines (M2) |
| Instance | `apply.rs` (`fill_rows` takes nine siblings, called at `machines.rs:412-422`), `unload.rs` (seven, `machines.rs:428-442`), `declared.rs`, `slots.rs` | `machine.rs`: `Machine(Slot)` with install and retire over `UndoLog` (M2, M3); the click through `ModuleCallback` (M5) |
| Parameter model | `steps.rs` (`:25-67`), `validate.rs`, `build/`, `paramapi.rs` | `params.rs` over `dkcontrols`; the event decode leaves `dks/src/fw.rs:197-253` (M4) |
| Composition | `native_page/`, `build/` pages, `selection_view.rs` | stays |
| Adapters | `dkrt_abi::fw::Fw` with `DkFw` (`dks/src/fw.rs`); `FwView`, `FwSurface`, `FwStock` (`dks/src/native.rs`); `guard.rs` (`call_if_bound`); `peer_voices/` | six `*_facet/` folders in the neutral crate over the existing seams; `guard.rs` deleted (Facets 1) |
| dks glue | two `service!` calls under a cfg (`dks/src/lib.rs:21,50`); `builder`, `clock`, `fw`, `glyph`, `guard`, `hooks`, `native` | one `service!` call; `device.rs` |

### fx

Cites inside `fxpage/` and `fxsend/` are domain-model's, not re-read.

| Part | Today | Becomes |
| --- | --- | --- |
| Root | `fx.rs`: `Fx`, 4 fields (`:15-21`); `Ticker` `:83-92`; `Reentry` `:94-103` | stays |
| Collection | none: `MAX_FX` rows | `fx_slots.rs` (F2) |
| Registry | `wants.rs` (`RowWants`), `dsp/mod.rs` (row claims) | `registry.rs`; no `FirmwareIdAllocator`: fx has slots and routes, no firmware numbers of this kind, unless effects get sticky numbers **[inferred: not read]** |
| Instance | column `k` of `fxpage/state.rs`, `fxsend/state.rs`, `rows.rs` | `effect.rs`: `Effect(u8)` over the same statics (F2); attach over `UndoLog` (F3) |
| Parameter model | spread over six files | the shared `ParamSpec` (F6) |
| Composition | `fxpage/{layout,glyphs,list,symbols}.rs`, `fxsend/{layout,naming,choices}.rs` | stays; routes move onto `dkchain` (F5) |
| Adapters | `fxpage/{facts,tables,kit}.rs`, `routing.rs` (`Ui`) | `FxSlotsFacet`, `FxHostFacet` (facets step 3) |
| dks glue | `dks/src/{builder,gen_exports,glyph,hooks,lib,ui}.rs`, `dks/dsp/*.s` | stays |

### samples

| Part | Today | Becomes |
| --- | --- | --- |
| Root | `samples.rs`: `Samples` (`:22-31`); an 11-argument forward (`:105-134`); a `DspKind` branch (`:219-222`) | forwards a value object; the branch becomes the facet's `start` (S1, S2) |
| Collection | `table.rs` (`PoolTable` entries) | `entries.rs`; "track" renamed "entry" (decision 3) (S1) |
| Registry | `PoolTable` slot, status, token | stays the registry of entries **[inferred]** |
| Instance | `tracks.rs` (per client), `peakwin.rs`, `store_pool.rs` | one handle per client **[inferred]** |
| Parameter model | none | none |
| Composition | none | none: the waveform is an SDK component (2.9) |
| Adapters | `backing.rs`: `enum Backing { Card, Store }` (`:17-20`), a `match` in every method (`:37-47`); `pool.rs`; `files.rs` | `SamplePoolFacet` with a card impl and a store impl; the test backing leaves product code (S2) |
| dks glue | `dks/src/glue.rs`: two ways in, `owner(f)` (`:29-31`) and `pool(f)` (`:35-41`); `dk_sample_pool_add` skips the owner (`:57-59`) | one way in, through the owner |

### sequencer

| Part | Today | Becomes |
| --- | --- | --- |
| Root | `sequencer.rs` (`:33-36`) | stays: the reference |
| Collection | none (the count is a facet fact) | none |
| Registry | `skip_claims.rs`, `track_owners.rs` | stays |
| Instance | `pass_clock.rs` | stays |
| Composition | `trig_pipeline.rs`, `trig_build.rs`, `verdict.rs` (pure stages) | stays |
| Adapters | `tracks_facet.rs` and folder; `pass_counters.rs`; `pattern_fields.rs`; `dks/src/{passes,pattern,device_tracks}.rs` | `PassCounters::pass` returns a `Result` (2.4); `device_tracks.rs` is the model for `device.rs` |
| dks glue | `dks/src/{builder,hooks,gen_exports}.rs` | stays |

---

## 6. Pattern catalogue

Each pattern has the rule, where it applies, what holds it, a **today** example (real code with `file:line`: an anti-pattern it replaces, or a place that already uses it well) and a **payoff** (immediate: the migration step that uses it and the bug or duplication it removes; or future: a named use). "Proposed" enforcement is specified in 8. Snippets marked [proposed] are sketches; the others are quoted from the tree at `078bace84` (spot-checked on this branch).

| Pattern | digikit name | Rule | Applies to | Enforced by |
| --- | --- | --- | --- | --- |
| Ports and adapters (hexagonal) | `CoreApi`, port seams, device facets | Service logic reaches anything outside itself through a trait passed in | every service | service-check (firmware names only under `dks/`, `svccheck.rs:413-422`); layercheck `service-crates`; proposed `no-target-cfg-in-neutral` |
| Functional core, imperative shell | decide, then act | Rules are pure functions; effects happen at the edge, after the decision | hooks, `Records::validate`, rasters, planners | compiler: `Owner::step` takes `decide` as a `fn` pointer (`owner/step.rs:15-24`); review |
| Owner object | owner | Each piece of state has one owner type with private fields and verb methods | every part | compiler (privacy); proposed `no-for-test-accessor` |
| Typed handle, newtype ID | `Slot`, `StableId`, `FirmwareId`, `Effect(u8)`, `ConsumerId` | An index or id that crosses a function boundary has a type | registry, instance, glue | compiler |
| Registry, identity map | `MachineRegistry`, `ShapeRegistry` over `FirmwareIdAllocator` | A stable ID is bound to a scarce number in one place | machines, lfo; later the extra LFO | contract suite (reload property); the registry's unit tests |
| Unit of work | plan, claim, publish | A fallible apply takes resources with an undo each and publishes last | every attach | compiler (`publish` takes `UndoLog` by value); proposed failure-injection helper |
| Command | a decoded event | A hook turns firmware bytes into a typed value before any decision | hooks | review; `Reentry::Event` is typed (`parts.rs:188`) |
| Strategy | a facet type parameter | A per-device strategy is chosen at build, never at run time | adapters | compiler (trait bound); E1; E3 does not see `DspKind`, so review |
| Value object | `ParamSpec`, `Range`, `TrackFields` | Values that travel together are one small `Copy` type | parameters, routes, ranges | review; clippy `too_many_arguments` where on |
| Anti-corruption layer | port seams and facets | Firmware layouts stop at the adapter; above it only our value objects exist | adapters, host tools | service-check; decision 5 |
| Builder | builder calls and `Gate` | A module declares content step by step; the first error is kept and a refused call returns a placeholder | machines, fx | `sdk/decl` contexts; `Gate` (`services/rows/src/builder.rs:59`) |
| Capability declaration | `[capabilities]`, `[limits]`, `[targets]`, hook filters | What a device can do is data, checked at pack time | everything device-specific | patchkit pack (`service.rs:9-12`); devdata `validate`; proposed targets-driven contract |
| Events, narrowly | `ModuleCallback`, `Reentry` queue | A service calls a module only through the core, on a task; a call that arrives while the owner is busy is queued | click, key, pass callbacks | proposed `no-module-fn-call`; domain-model decision 18 |
| State machine | an explicit state enum | Only where a lifecycle has more than two states that span ticks | chord matching, restore, jobs | review; R4 |

### 6.1 Examples

#### Ports and adapters

**Today (anti-pattern).** The neutral lfo crate reads a firmware symbol under a target cfg, so a host build has no firmware and the rule is untestable there (`services/lfo/src/lfo.rs:16-21,81-94`):

```rust
#[cfg(target_arch = "m68k")]
extern "C" { static DKRT_LFO_FW: [u32; 4]; }
fn bind_firmware() {
    #[cfg(target_arch = "m68k")]
    unsafe { crate::wave::set_firmware(read_volatile(&DKRT_LFO_FW[0]), [ /* three more words */ ]); }
}
```

After [proposed], the neutral crate asks a seam; the `dks` crate answers it:

```rust
pub trait WaveWords { fn table() -> Result<u32, Unbound>; fn rows() -> Result<[u32; 3], Unbound>; }  // wave_words.rs, with a fake beside it
// dks/src/wave_words.rs: `impl WaveWords for FirmwareWaveWords` reads DKRT_LFO_FW
```

**Payoff.** Immediate: step L2d removes the cfg and the public test hook `wave::set_firmware`, and the lfo wave rules run on a host over the fake. Future [future use case; not planned here]: the Syntakt FX or the extra LFO's `ModClock` read other firmware words through the same kind of seam, so a new device adds one impl and no cfg.

#### Functional core, imperative shell

**Today (partly followed).** The decision already runs in `Owner::step` and `Machines::row_turn` (`services/machines/src/machines.rs:221`), pure over `(code, counts, coarse, now)`. What is not yet typed is the decode: the adapter function `row_turn` (`services/machines/dks/src/fw.rs:197-253`) reads raw event offsets into bare locals before the owner call (`fw.rs:202-206`):

```rust
let enc = word(ev as usize, 0xc).wrapping_sub(1) as u32;   // :202
let counts = word(ev as usize, 0x10) as u32 as i32;        // :203
let coarse = *ev.add(0x14) != 0;                           // :205
if enc >= 8 { return false; }                              // :206
// the decision follows in Owner::step and Machines::row_turn
```

**Already used well.** `Owner::step` (`runtime/core/svc-rt/src/owner/step.rs:20-24`): `decide: fn(&mut T, I) -> X` captures nothing, so a firmware handle cannot be carried into the decision, and `act` gets the `Outside` token only after the owner call ended.

**Payoff.** Immediate: M4 moves the rule to `ParamTurn` over `dkcontrols` (a pure function tested against its curve) and leaves the three reads in the adapter. Future [future use case; not planned here]: the fx turn (F6) calls the same rule, and `ParamTurn` is the shared owner if the FX encoder anchor is the machine page's (fx-host decision 7).

#### Owner object

**Today (anti-pattern).** A static plus free functions: the machine type assignment is a `#[no_mangle] static mut DKRT_ASSIGN` read through `st()` (`services/machines/src/assign.rs:46-58`), and the owner is poked from tests by accessors (`services/machines/src/machines.rs:140-146`):

```rust
pub fn bind_params_for_test(&mut self, params: RowTable) { self.reg.params = params; }
```

**Payoff.** Immediate: M2 gives `MachineRegistry` private state and verbs (`settle`, `holds`), deletes the six `*_for_test` accessors and `seed_for_test` (rule `no-for-test-accessor`), and about 45 coupled tests are rewritten through verbs or deleted. Future [future use case; not planned here]: the extra LFO's `Modulator` and the mod matrix are owners from the first line, so their tests never need an accessor.

#### Typed handle, newtype ID

**Today (anti-pattern).** Stable IDs are bare `u32` and taken apart inline: `map[i] >> 8 != except` and `map[i] & 0xff` (`runtime/core/sdk/src/sticky.rs:56-60`), and `assign.rs:215`. A hash and a pinned number are the same type.

**After [proposed].**

```rust
#[repr(transparent)] pub struct StableId(u32);
impl StableId { pub fn hash(self) -> u32; pub fn pinned(self) -> Option<FirmwareId>; }
```

**Payoff.** Immediate: X1, L2b and M2 stop re-deriving the shift in three places, and `lfo` gains the pinned case it lacks. Future [future use case; not planned here]: `bindings()` hands `(StableId, FirmwareId)` pairs to the project for B2 without a stringly or raw form crossing a service boundary; `Effect(u8)` (F2) stops a machine row index being passed where an effect index is meant.

#### Registry, identity map (`MachineRegistry`, `ShapeRegistry`)

**Today (anti-pattern: two copies, drifted).** machines logs an eviction; lfo passes an empty closure and drops the save result (`services/lfo/src/lfo.rs:195-207`):

```rust
let dirty = assign(range, &from, &mut map, &self.key, &mut self.num, n, &mut |_: &Event| {});   // an eviction is silent
if dirty != 0 { save(core, &map); }                                                              // the result is dropped
```

and it falls back silently to the widest range (`lfo.rs:167`: `self.waves.range(core).unwrap_or(RANGE)`). machines refuses an empty range and keeps `dirty` on a refused write (`assign.rs:61-69,199-206`).

**Payoff.** Immediate: X1 and X5 write the rule once, tested against the results recorded from both old copies at X3; L2b gives lfo the log, the save check and the loud range error; M2 deletes the machines copy. Future [future use case; not planned here]: the extra LFO's slot is a third user with no third copy; B2 persists `bindings()` in the project so a number that moved is a warning, not a wrong machine.

#### Unit of work (plan, claim, publish)

**Today (anti-pattern).** Rollback by hand in the middle of apply (`services/lfo/src/records.rs:178-185`):

```rust
if let Err(e) = self.waves().put(core, number, owner, key, &samples) {
    if let Some((was, old)) = replaced { let _ = self.waves().put(core, number, was, key, &old); }  // put the old row back
    return Err(e);
}
```

and an owner word written before the fallible steps in `fxpage/apply.rs:118-120` (domain-model's citation).

**After [proposed].**

```rust
let mut c = UndoLog::<Undo, 4>::new();
c.push(Undo::Row(number))?;                // claim: each step records its undo
let live = c.publish();                    // publish takes `self` by value: infallible, runs once
```

**Payoff.** Immediate: L2c, M3 and F3a replace three hand rollbacks with one type and `fail_at_each_step` (fail at step k for every k, compare state), so "a failure leaves the state as it was" is tested once. Future [future use case; not planned here]: every new attach (the extra LFO's `Modulator`, a new module kind) inherits the guarantee instead of writing its own undo.

#### Command

**Today (partly followed).** Raw event offsets in bare locals of the adapter, before the owner call (`machines/dks/src/fw.rs:202-206`, above). **Already used well.** `Reentry::Event` is a typed queued value (`runtime/core/abi/src/provider/parts.rs:188`): the hook decodes once and the owner never sees bytes.

**Payoff.** Immediate: M4 types the turn (a proposed `ParamTurn { encoder, counts, coarse }`), so the decode is the one place that knows `0xc`, `0x10`, `0x14`. Future [future use case; not planned here]: a device whose event layout differs (the Syntakt) supplies its own decode and the rule is untouched.

#### Strategy (a facet type parameter)

**Today (anti-pattern).** A two-arm enum matched in every method (`services/samples/src/backing.rs:17-20,37-47`):

```rust
pub(crate) enum Backing { Card, Store(StorePool) }
pub(crate) fn open_first(&mut self, ..) -> i32 {
    match self { Backing::Card => tracks.open_first(core), Backing::Store(pool) => pool.open(core, table) }
}
```

**Already used well.** `TracksFacet` (`services/sequencer/src/tracks_facet.rs:15-20`): no default method, one impl per device, chosen at build in `dks/src/device_tracks.rs`.

**Payoff.** Immediate: S2 replaces the enum and its match in every method with `SamplePoolFacet` and a contract suite; a missing `peaks_window` on the Store impl is a compile error or a declared `Unsupported`. Future [future use case; not planned here]: a card-less device or a third backing adds one impl and no arm.

#### Value object

**Today (anti-pattern).** An eleven-argument forward (`services/samples/src/samples.rs:105-134`):

```rust
pub unsafe fn peaks_window<C: CoreApi>(&mut self, core: &C, jobs: &PeakJobs, done: JobDoneFn,
    handle: u32, index: u32, token: u32, /* five more */) -> i32
```

**Payoff.** Immediate: S2 passes one proposed `PeaksRequest`, so adding a field is a one-place change and the root forwards a value. Future [future use case; not planned here]: `ParamSpec` (F6) is the same idea for the machines and fx parameter model, so a new value kind is a table row, not a new argument threaded through six files.

#### Anti-corruption layer

**Today (anti-pattern).** Layout knowledge in the adapter's bare locals (`fw.rs:202-205`) and host code that holds stock layouts (decision 5). **Payoff.** Immediate: MR1 and FAC1 move every firmware layout behind one reader or one facet impl, with a recorded layout contract, so a firmware version change is one edit. Future [future use case; not planned here]: the Syntakt's stock layouts stay behind its impls and the project query (decision 5) replaces menu scraping.

#### Builder

**Already used well.** A module declares content step by step; the first error is kept and a refused call returns a placeholder (`services/rows/src/builder.rs:51-78`):

```rust
pub fn fail(err: &mut i32, e: i32) { if *err == 0 { *err = e; } }   // the first error is kept
pub fn placeholder(&self) -> *mut u8   // the address of this gate: not null, not an element of the state
```

**Payoff.** Immediate: X4 moves it to the shared crate (a P0 move) so fx and machines import one home. Future [future use case; not planned here]: it is the reason a fourth declaration style is refused: a new content kind (an fx role, F6) is another builder call, not another mechanism, and the eighth-knob refusal of fx-host section 6 is reported at the call.

#### Capability declaration

**Today (anti-pattern).** A proxy fact stands in for a device capability (`services/lfo/tests/contract.rs:216`: `ALL.iter().filter(|p| p.dyn_types > 0)`), and a limit of 0 stands for "no LFO table" (`devices/syntakt.toml:243`: `lfo_waves = 0`).

**After [proposed].** The contract runs for the devices in the service's `[targets]`, and an explicit `lfo` capability sits in `devices/syntakt.toml` (decision 20).

**Payoff.** Immediate: PC1 and L2e remove the hand filter, so a service with st in `[targets]` runs the provider contract on st. Future [future use case; not planned here]: a fifth device (or `fx = "none"` for the Syntakt, FH1) is refused at pack with a message naming module, device and capability.

#### Events, narrowly

**Today (anti-pattern).** A service transmutes and calls a module pointer (`services/machines/src/slots.rs:52-64`):

```rust
let call: unsafe extern "C" fn(u32, u32) = core::mem::transmute(self.callback as usize);
call(arg, self.track);
```

If the module unloaded between the click and the call, this enters module code the core has not checked (today safe only by the same-UI-pass invariant at `slots.rs:51`). **Already used well.** `ModuleCallback` in `shortcuts` and `sequencer` (`runtime/core/abi/src/module_callback.rs:13-73`).

**Payoff.** Immediate: M5 (decision 18) routes the click through `ModuleCallback` and draw and event through a core entry, with a test that an unloaded callback is refused (`E_NOT_FOUND`), and `no-module-fn-call` reaches zero. Future [future use case; not planned here]: every new service that keeps a module callback (the mod matrix's assignments) cannot reintroduce the hole.

#### State machine

**Already used well.** The chord matcher: a binding completes when its hold key is held and a key of its range is pressed, with an explicit verdict (`services/shortcuts/src/shortcuts.rs:1-5`, `chords.rs`: `Verdict`, `Fire`). **Today (anti-pattern).** One status code carrying several states (`E_CHANGED`, 2.2).

**Payoff.** Immediate: SQ1 and PJ1 give each state its own R4 code instead of overloading one. Future [future use case; not planned here]: project restore (B2's mismatch case) is a lifecycle with more than two states across ticks and gets an enum, not a flag.

### 6.2 Rejected patterns

| Pattern | Why not | What it would have cost, concretely |
| --- | --- | --- |
| Null object | It is the fault this design exists to remove: an absent anchor looks like success. Held by E4, E5 | `call_if_bound` (`services/machines/dks/src/guard.rs:6-12`) returns `neutral` when an address is 0, so a firmware version without the function silently does nothing; 19 call sites. Others: `passes.rs:23-24`, `RowTable::open(..).unwrap_or(RowTable::CLOSED)` (`machines.rs:380`), `waves.range(core).unwrap_or(RANGE)` (`lfo.rs:167`) |
| General observer or event bus | It needs subscriber lists (heap or dyn) and hides ordering. The three narrow mechanisms cover every real case | the shortcuts key subscribers are a fixed table of 16 rows (`devices/syntakt.toml:241`: `key_subscribers = 16`); a bus would add a heap list and make the order of two services' key handling depend on registration time |
| Run-time strategy | A service file is built per device; nothing is chosen at run time (2.5 R2) | `Backing::choose` (`samples/src/backing.rs:25-30`) picks at run time and keeps both arms in every `.dks`; a `dyn` facet would add a vtable and a heap-free box that the `service!` static cannot hold (`#[allow(clippy::large_enum_variant)]` already marks the cost) |
| Template method, base service type | Rust has no inheritance; `service!` plus the part traits is the skeleton, and a base struct would only hide fields | a base struct would hide `Lfo`'s four fields behind `self.base` and make `provider_contract` read private state through it; the sequencer root (`sequencer.rs:33-36`) shows the fields in one place today |
| Repository | The settings broker and the store are already reached through `CoreApi`; a second name for it adds nothing | a `Repository` over the settings record for `lfo.shapes` would wrap the same `stored(core)` and `save(core, &map)` pair (`lfo.rs:195-207`) in a second type with the same two methods |
| Dependency-injection container | Passing `core: &C` and type parameters is the injection; a container is run-time lookup | a service locator for `WaveWords` would need a table and a lookup per call on a ColdFire hook path, and a missing entry would fail at run time instead of at compile time (R2, R3) |

---

## 7. The shape of the other component kinds

### 7.1 Content module (C)

```text
modules/<kind>/<author>/<name>/
  module.toml          id, type, ports, [[record]] entries, [uses.<dev>] budgets, [[object]] sources, requires
  src/module.c         `init` (declares content, opens services), the callbacks, `const dk_module_def dk_module`
  src/<noun>.c, .h     pure logic: no SDK call, host-tested
  src/dsp/*.s          a SHARC voice or effect            [it makes sound on a SHARC device]
  src/voice/peer/*.c   a peer voice                       [it makes sound on a peer device]
  tests/               *.hostc.test.ts (pure logic), *.rig.test.ts (DSP), *.device.test.ts
```

Interface: one exported constant, `dk_module` (`sdk/include/dk/core/module.h:47-56`); the imports its headers declare; callbacks of the one shape `void (*)(void *arg, uint32_t index)`.

Rules:

- `module.c` holds `init`, callbacks and the entry constant. Logic lives in a pure `.c`/`.h` pair with a host test. `track-solo` is the example: `solo.c` behind `track_solo.c` (`modules/tool/digikit/track-solo/src/c/track_solo.c:14-25,45`).
- State is `static` in the module and reached only from its own callbacks (`track_solo.c:11`).
- A module imports SDK headers and declared imports only. No firmware address, no device name, no other module.
- Content is declared by the style 3.6 picks.
- A module with two DSP implementations declares both with `requires = { dsp = .. }`; the packer refuses a device none covers (R3).
- No macros in new SDK surface.

### 7.2 Pure library

```text
packages/<name>/
  Cargo.toml           no dependency on a repo crate
  src/lib.rs           #![no_std] (or cfg_attr for an std feature); private `mod`, `pub use`
  src/<noun>.rs        one owner or value type per file
  src/<noun>/tests.rs  unit tests beside the code
```

Rules: no `dkrt-abi`; no statics; no device name; no firmware layout; every input is an argument. [today] `packages/dkcontrols` (no dependencies, `Cargo.toml:14-15`; `src/lib.rs:3-13`) and `packages/chain` (`src/lib.rs:9,29-43`; `serde` and `toml` only behind `std`, `Cargo.toml:17-23`).

### 7.3 Shared service library

A static library compiled into each service that links it. It may know `dkrt-abi` and `dkrt-sdk` and take `core: &C`. It owns rules, not state: a service keeps the statics (`services/rows/src/builder.rs:1-3` says so of `Gate`). It has no provider identity, no hooks and no `dks/`.

[today] `services/rows` (`dkrt-svc-rows`; depends on `dkrt-abi`, `dkrt-sdk`, `dkheader`, `Cargo.toml:15-18`).

Two findings:

- `services/bitmap` has no dependencies at all and says it holds no state (`src/lib.rs:12`). It is a pure library that sits under `services/`.
- Both keep functions in `lib.rs` (`services/rows/src/lib.rs:31-211`; `services/bitmap/src/lib.rs:59`), against the layout rule.

### 7.4 The runtime core and services

- The core calls a service only through its `ProviderRow` (interface B) and names no service crate (`tools/nx/layercheck/service-crates.mjs:177-191`; rule `de-naming`).
- A service calls the core only through `CoreApi` (interface C). The core is kind-free: it does not know what a record means.
- Module code is entered only by the core (`CoreApi::call_module`, `runtime/core/abi/src/core_api.rs:124`).

### 7.5 The dependency rule

```text
content module (C)   -> SDK headers and declared imports
dks crate            -> its own neutral crate, dkrt-svc-rt, dkrt-sdk; firmware names
neutral service      -> dkrt-abi, dkrt-sdk, dkheader, the shared crate, pure leaves; a declared service surface (decision 8)
shared crate         -> dkrt-abi, dkrt-sdk, dkheader, pure leaves; never a service
pure leaf            -> nothing in the repository
runtime core         -> dkrt-abi and its own crates; never a service
```

Arrows point down only. How `check:layers` holds it, and what must change:

| Rule | Today | Change |
| --- | --- | --- |
| A leaf has no repo dependency | `LEAF_CRATES = ['packages/chain']` (`tools/nx/layercheck/leaf-crates.mjs:7`); the rule is at `:25-38` | add `packages/dkcontrols`; add `services/bitmap` or move it to `packages/` |
| A service's dependencies come from a set | `DEPS` = `dkrt-abi`, `dkrt-sdk`, `dkheader`, `dkrt-svc-rows`, `dkrt-svc-bitmap`, `dkcontrols` (`service-crates.mjs:23`) | add `dkchain` when F5 lands; add the shared crate of 3.4 row 9 if it is made |
| The shared crate is judged as a service | `SERVICE_ROOTS = ['services', 'tests/fixtures/services']` iterates every folder (`service-crates.mjs:20`) | a `SHARED` list with its own rule: the dependency subset above, no statics, no `dks/` |
| The core names no service | `service-crates.mjs:177-191` | none |
| A service names no firmware outside `dks/` | `service-crates.mjs:109`; `svccheck.rs:413-422` | none |

Domain-model A1 says of `LEAF_CRATES` that "each new leaf joins it"; `dkcontrols` has not.

---

## 8. Standardisation and enforcement

### The template should generate

| Item | Today | Proposed |
| --- | --- | --- |
| Root file | the owner sits in `src/records.rs` (`sdk/templates/service/src/records.rs:9`) | `src/__NAME__.rs` with the root and `impl Provider`; `records.rs` holds only `impl Records` and `validate` |
| `lib.rs` | `pub mod records; pub mod slots;` (`:11-12`) | private mods and `pub use`, each line with its reason |
| Tests | one start test, `tests/records.rs` | `src/__NAME__/tests.rs` and `tests/contract.rs` with the provider contract |
| Targets | dt2 and dn2 (`dks/module.toml:15-17`) | all three devices; removing one is a deliberate, declared act |
| Optional parts | none | a commented stanza per optional file of 1, with its condition |

### service-check should verify

| Check | Today |
| --- | --- |
| Package name; `dks/src/lib.rs` is the `service!` call alone; hooks, fills, patches equal the manifest; assembler only in `dks/src/hooks.rs`; firmware names only under `dks/`; exports are `gen_exports::exports()` | **exists** (`svccheck.rs:1063-1078,312,636-639,725-763,409-422,657-700`) |
| `src/NAME.rs` exists and holds the `Provider` impl; `src/records.rs` required only as the `Records` part | proposed; replaces the rule at `svccheck.rs:1088-1101` |
| `lib.rs` holds no function | proposed; baseline `services/rows/src/lib.rs`, `services/bitmap/src/lib.rs` |
| Each `<x>_facet/` holds one impl file per device in `[targets]` and a `tests.rs` | proposed |
| A neutral-crate trait implemented under `dks/src/` has no method with a body | proposed (2.11 conflict 6) |
| `tests/contract.rs` exists and runs for every device in `[targets]` | proposed; today only "a `.rs` file under `tests/`" (`svccheck.rs:1102-1110`) |
| `dks/surface.toml` matches the manifest | **[open]**: generated by `tools/nx/service-surface.mjs`; whether a freshness check exists was not read |

### ast-grep rules

| Rule | Matches | Baseline | Today |
| --- | --- | --- | --- |
| `no-device-branch` | a comparison or match arm on a device name | 6 Rust files | **exists** |
| E1, E2, E4, E5 | 2.10 | 2.10 | proposed |
| `no-module-fn-call` | `core::mem::transmute` to a function type, or a call through a stored module pointer, under `services/**` | `services/machines/src/slots.rs:55-60`; `services/machines/dks/src/native.rs:409-433` | proposed; reaches zero after M5 and decision 18 |
| `no-for-test-accessor` | a function named `*_for_test` outside `#[cfg(test)]` under `services/*/src` | `machines.rs:140-186` (six), `assign.rs:231` | proposed |
| `no-static-in-pure-lib` | `static mut`, or a `static` of a cell type, in `LEAF_CRATES` and `SHARED` paths | expected 0 **[inferred, not scanned]** | proposed |
| `no-target-cfg-in-neutral` | `cfg(target_arch` under `services/*/src/**` | `services/lfo/src/lfo.rs:16,82`; others not scanned | proposed |

### Contract suites

| Suite | Today | Proposed |
| --- | --- | --- |
| Provider contract (reload property) | **exists**: `runtime/core/test-support/src/contract.rs`; each service's `tests/contract.rs` | the device list comes from the service's `[targets]`, not from a hand filter (`services/lfo/tests/contract.rs:216`); a service with st in `[targets]` runs on the st profile, as the sequencer does |
| Facet contract, one per `*Facet` trait | **exists** for `TracksFacet` (`tracks_facet/tests.rs:7,23-27`) | one per facet as each lands |
| Unit-of-work failure injection | none | a test-support helper with `UndoLog` |
| Status class per code (R4) | none | a host test, step 2 |

### check:layers

The four changes of 7.5.

---

## 9. What is deliberately not standardised

| Not standardised | Why |
| --- | --- |
| A `Collection`, `Registry` (or generic `Registry<T>`) or `Instance` trait | No code is generic over two of them. The shared pieces are structs and types (3.5). Revisit when a host query lists members across collections. |
| Which parts a service has | The sequencer has no collection, shortcuts no facet, lfo no instance behaviour beyond install and retire. A mandatory empty file is speculative. |
| A shared `Refusal` enum | Services refuse for different reasons; only the mapping to status codes is common, and that is one `From`. |
| A base service struct or more macro | `service!` already emits everything that must be identical. More macro hides the part that should be read. |
| A general event bus | 6. |
| The mod-matrix seams (`ModClock`, `ParamSink`, `ModStore`) | No firmware read yet (decision 16). |
| A device facet for lfo | Nothing differs in behaviour today (2.11 conflict 4). |
| The wrong-device guard as framework | One user; the loader already selects by device (3.4 row 11). |
| The static layouts the assembly reads | They stay where they are; handles are views over them (decision 10). |
| File names of owners inside a service | The rule is "named after the noun it owns", not a fixed list. |

---

## 10. Conflicts, order, and what would change a decision

### Changes this document asked of domain-model.md (applied in the same PR)

1. **A2 "Adapters"** is replaced by 2: two adapter kinds; impl placement; the alias as the only device cfg.
2. **A2 root sketch**: `device: D` becomes `PhantomData<D>` unless a handle is held.
3. **A2, lfo row of the parts table**: Registry becomes "`ShapeRegistry` over `FirmwareIdAllocator`, shared with machines"; Adapters becomes "port seam `WaveWords`; no facet".
4. **Decision 11** is amended as 3.5 says.
5. **A1** says `LEAF_CRATES` grows with each leaf; `dkcontrols` is missing today (7.5).
6. **Decision 8 and A1** cite `docs/ARCHITECTURE.md:221`; on main the roles-table line is `:227`.
7. **A2** names the sequencer as the shape to move toward, while `docs/ARCHITECTURE.md:114` and `docs/ENGINEERING.md:9` name shortcuts. Both should point at the template (1).
8. **Part C** gains "FirmwareIdAllocator" inside M2, and "lfo adopts it" inside L2.

### Conflicts between items

- **`FirmwareIdAllocator` against "asm-read statics keep their layout".** `DKRT_ASSIGN` is tool-read (`assign.rs:31`), not assembly-read. If a proof tool depends on its layout, the static keeps it and holds the allocator's words in order; the 192 B saving is then not taken.
- **Facet impls in the neutral crate against "firmware names only in dks".** Resolved by the port seam (2.7); it costs one type parameter on impls that need firmware.
- **"Provider contract on all three devices" against lfo's `[targets]`.** The contract runs for the devices in `[targets]`. lfo on st is absent by declaration, not by a failing test.
- **Decision 13's budget against rows 1 and 2 of 3.4.** Both are expected within it; both are unmeasured. The budget is the stop rule.

### Order in which work lands

1. Template, service-check layout rules, the `LEAF_CRATES` and shared-crate lists. No product code moves.
2. The pure splits already planned (F1, M1, L1, S1 of Part C).
3. M2 with `FirmwareIdAllocator`, `StableId`, `FirmwareId`, `Origin`, `Slot` (and the shared crate, if Em chooses a new crate).
4. M3 with `UndoLog` and its failure-injection helper.
5. Facets 1 (machines) with E1, E2, E4 and the amended R1; then S2 with R4 and E6. **Stop for review**, as agreed.
6. L2: lfo adopts `FirmwareIdAllocator`, `Shape`, `WaveWords`; the project binding option (a) if approved.
7. F2 to F6 (fx).

### What would change these decisions

| Decision | Would change if |
| --- | --- |
| Two adapter kinds | a facet impl cannot be written over a fakeable seam |
| No lfo facet | the lfo service is built for st, or wave behaviour (not only numbers) starts to differ |
| `FirmwareIdAllocator` as a struct, not a trait | a third allocator with a different rule appears (then the rule becomes a parameter) |
| No `Collection` trait | a consumer lists members across two collections |
| `UndoLog` in the shared crate | the measured image delta breaks decision 13 on any device |
| Root in `NAME.rs` | nothing found; every real service already does it |

---

## 11. Decisions this raises for Em

Em's approvals of 2026-12-16: AGREED as recommended: decisions 11 (amended: no `Collection` trait; identity, allocation, backing and transaction are framework), 13 (size budget stop rule), 19 (new shared crate), 20 (Syntakt lfo absent by `[targets]` with an explicit capability), 23, 24, 25 (W0 landing with shrinking baselines), D-A (read through a recorded fixture now, port later), D-B / 14 (LFO pilot first), and the failure-path behaviour changes of plan table 5.3 as a list. Still OPEN: 15 and 21 (needed before W3), 18 (before M5), 22 (after MR1), 4 and FH0 (fx). All other decisions stand as written. (Numbers here are Part E's of domain-model.md, which lists these as 19 to 26.)

1. **Fold device-facets into this part with the amendments of 2.11** (alias as the only device cfg; two adapter kinds; impls in the neutral crate over port seams). Recommend yes.
2. **Decision 11, amended:** no `Collection` trait; identity, allocation, backing and transaction become framework. Whether the workbench should list every collection's members in one format, which is the trigger for a trait, is a product call. Recommend the amendment now and the listing later.
3. **Home of the shared pieces** (`FirmwareIdAllocator`, `UndoLog`, `Origin`): more files in `dkrt-svc-rows`, or a new shared crate `dkrt-svc-shared` with `builder.rs` moved. Recommend the new crate at M2.
4. **lfo on the Syntakt:** absent by `[targets]` with an explicit `lfo` capability written into `devices/syntakt.toml`, or an st build that refuses with `Unsupported`. Recommend the first until the extra LFO needs the service there.
5. **A project whose numbers disagree with the card's map:** (a) persist bindings and warn, (b) the project wins with a live rebind, (c) rewrite stock data. Recommend (a) now, (b) later, never (c). It changes a visible warning, so it needs Em's yes.
6. **`DKRT_ASSIGN` layout:** may it change (saving 192 B on machines) once the tool that peeks it is found? Recommend yes if only our tools read it.
7. **The template is the service to copy, mirroring 1**; `ARCHITECTURE.md` and `ENGINEERING.md` point at it. Recommend yes.
8. **`services/bitmap` is a pure library:** move it to `packages/` or list it as a leaf in place. Recommend list it now, move it with the next change that touches it.
9. **New lint rules** `no-module-fn-call`, `no-for-test-accessor`, `no-static-in-pure-lib`, `no-target-cfg-in-neutral`, each with a shrinking baseline. Recommend yes, each landing with the step that empties most of its baseline.
10. **Decision 18 (a)** is framework and gates rule `no-module-fn-call`. Recommend (a), unchanged from domain-model.

---
