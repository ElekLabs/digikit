# Device facets: one path, device specifics behind traits

Status: agreed (2026-12-15), decisions in section 8. Nothing is built. Marks: **[read]** read in the tree at origin/main (108eab88a), **[inferred]** concluded from what was read, **[open]** undecided or unmeasured.

Sources read: AGENTS.md, docs/ARCHITECTURE.md, docs/PRINCIPLES.md, docs/ENGINEERING.md, docs/design/device-data.md, `sdk/decl/runtime.toml` (status codes), `tools/lint/rules/no-device-branch.yml`, and the device divergence audit of 2026-12-15 (an inventory with `file:line`; every line cited here was re-read on this branch unless it says otherwise).

The principle: device-specific behaviour sits behind traits, so the code above them follows one path on every device; when a device lacks an implementation, the build fails (or, where the check can only happen at run time, the call raises a typed error) instead of degrading silently. It applies to every service (machines, samples, fx, sequencer, project, lfo, shortcuts, ui pages) and to content modules.

## 1. Problem

### 1.1 What the Syntakt look (#1220) showed

Three devices ship: dt2 and dn2 (SHARC DSP, firmware pages) and st (peer-CPU DSP, no sample pool, no seal). The first hardware look at the Syntakt found four faults. Each one is the same shape: a second path for st that nobody compared with the first.

- **A wrong SRC layout from a parallel layout path.** The page source layout has two implementations: dt2/dn2 use the `native_page`, `srcpage`, `type_page` and `param_code` hooks, st has a `source_key` and `source_turn` click only (`services/machines/dks/module.toml:105-226` [read], audit D). A layout rule fixed on one path did not reach the other.
- **A flat waveform.** `E_CHANGED` came back from the st store backing for "the overview of a different entry is not ready" (`services/samples/src/store_pool.rs:154` [read]) and a caller cached it as final, while on dt2/dn2 the same code means a stale token (`services/samples/src/table.rs:199` [read]). On top of that, `Backing::Store` has one overview and no `peaks_window`: `window()` without a `window_step` hook returns `E_CONTRACT` (`services/samples/src/peakwin.rs:471` [read]), so the zoomed view has nothing to draw.
- **A dead ZOOM.** The path that handles the page encoder sits under `#[cfg(not(feature = "peer-audio"))]` (`services/machines/dks/src/lib.rs:21`, the SHARC `service!`; the st file is the second one at `:50` [read]). st compiles without it and nothing says so.
- **Per-device test copies that encode the wrong output.** st has its own tests of "SMP turn steps the slot" (`modules/machine/digikit/shot/tests/syntakt/smp-turn.device.test.ts`, 125 lines, beside the dt2/dn2 `shot/tests/smp-turn.device.test.ts`, 182 lines [read, audit F]). They observe a different thing (glyph versus overlay boxes) and passed while the screen was wrong.

### 1.2 The audit's counts

Counts by category (audit A to F); the instance lists are in the audit, the top ones here.

| Category | Count | Silent (a missing or different device implementation degrades without a build or load failure) |
| --- | --- | --- |
| A. `cfg`/`#if` selecting device behaviour in service or runtime logic | 14 Rust sites (11 decisions) + 6 C/asm flags | mostly no (the build picks the file); one yes: parking skipped on st |
| B. Branches on a device name or id | 8 name branches in 6 baseline files, 14 profile-lookup defaults, 1 hard-coded track count, 53 test comparisons | yes |
| C. Traits with "unsupported" defaults, `Option` providers, NULL table entries | about 37 (19 `call_if_bound` sites) | yes |
| D. Parallel implementations of one behaviour | 31 (14 runtime, 9 service, 4 module, 4 patchkit) | by nature |
| E. Status codes with mixed or undocumented transient/final meaning | 8 codes, about 30 return sites | yes |
| F. Device tests | 117 acceptance records, 0 with `everyDevice`, 6 per-device test families | yes: a test that names no device never runs on st |

Top instances:

1. **`call_if_bound`** (`services/machines/dks/src/guard.rs:6`): a firmware function whose port anchor is 0 becomes a no-op with a neutral answer. 19 call sites (`fw.rs` 5, `native.rs` 14 [read]). A missing text, draw or view call draws nothing and returns 0 or -1. 196 of dt2's 489 anchor names are absent from st-1.42 (audit).
2. **The `peer-audio` feature** in `services/machines/src/machines.rs:61,82,361,365,383,493` [read]: two different start-up preconditions (`E_NO_REGISTRY` against `E_NO_DSP`), a field that exists on one device only, and at `:493` a tick that skips `parking.park_absent` when peer voices are present, with no marker on the peer path.
3. **`DspKind::of(device_id)` in the samples service** (`services/samples/src/samples.rs:220` [read]) decides whether "no backing" is an error. The header `sdk/include/dk/host/dsp_host.h` says "Services never branch on kind".
4. **A hard-coded track count** `const TRACKS: u32 = 16` (`services/sequencer/dks/src/pattern.rs:18` [read]) while `devices/syntakt.toml:211` says `tracks = 12`. Probably a bug; the bound ignores the profile.
5. **Unknown device falls back silently** in `services/samples/src/files.rs:8-24` (unknown id gives the DT2 root), `services/shortcuts/src/shortcuts.rs:178` (every key passes), `services/sequencer/src/sequencer.rs:164` (0 tracks) [audit; first one re-read].
6. **Name branches that survive in the lint baseline**: `packages/emulator/sharc-peer/src/dsp_core.rs:23` (`if device == "dt2" { "_2" }`, re-read), `packages/patchkit-module/src/dkmsynth.rs:175`, `packages/emulator/engine/src/cards.rs:122,193`, `default_card.rs:36`, `plusdrive.rs:83`, `apps/desktop/src-tauri/src/audio_inputs.rs:31` (the Rust `ignores` of `tools/lint/rules/no-device-branch.yml`, 6 files).
7. **`E_CONTRACT`** is "bad argument", "feature absent on this device" and "version mismatch" in one code (`sdk/decl/runtime.toml:150` says only the version meaning). **`E_CHANGED`** has three meanings (stale token, entry not ready, project counter mismatch). **`E_NOT_FOUND`** has three.
8. **`ALL_DEVICES = ['dt2', 'dn2']`** (`packages/test-support/src/emulator/devices.ts:11` [read]): a hand-kept list beside `devices/*.toml`; a file without `devices` never runs on st.

### 1.3 Why this keeps happening [inferred]

The structure invites it. A device difference is cheapest to add as a `cfg`, an `else` arm, an `Option` that returns "nothing", or a code that already exists. Each of these degrades without a signal when a device lacks its half. The rest of this document makes the missing half an error at the earliest point that can see it: the compiler, the packer, the loader, and last the run.

## 2. The model

One path of behaviour; device specifics only below it, behind traits with one implementation per device.

```text
  module (C SDK)                content module code: same calls on every device
      |                         (dk_machine_*, dk_sample_pool_*, dk_fx_*, ...)
      v
  service logic                 one path per behaviour, generic over the facets
      |                         no device cfg, no device name, no Option for "this device lacks it"
      v
  device facets (Rust traits)   one trait per concern; no default methods
      |                         e.g. SourcePage, SamplePool, FxSlots, Tracks
      v
  per-device impls              firmware glue only: `impl SourcePage for Dt2`,
      |                         `impl SourcePage for Dn2`, `impl SourcePage for St`
      v
  ports + device data           anchors (ports/<dev>-<ver>) and devices/*.toml
```

Rules of the layers:

- A **module** sees the SDK contract. It does not know the device. What a device cannot do is declared (3.R3), not hidden.
- **Service logic** is generic over its facets and holds the behaviour once. It reads device facts from `DeviceProfile` (generated from `devices/*.toml`).
- A **facet** is the smallest trait that names what differs: not "the device", but "how a source page is laid out and turned". A facet method states in its doc what the service may assume, and returns a typed result for what cannot be done.
- A **per-device impl** is glue to firmware: calling an anchor, reading a table, sending a peer message. It holds no decision that two devices would share. If two impls repeat a rule, the rule moves up into service logic.
- **Ports and device data** stay as they are ([device data](device-data.md)): one reader per language, generated profile, anchors by name.

This extends what already exists [read]: `dkrt_abi::fw::Fw` has 8 required methods and no defaults and the service file's `DkFw` implements it; `Platform` forwards facts to `DeviceProfile`; `Backing` in the samples service dispatches in one place; `dsp_host` parts follow capability, "services never branch on kind" (audit G5, G6). The change is to make that the rule for every concern, and to retire the places that do otherwise.

## 3. Rules

### R1. One path

- No device `cfg` or `#if` inside behaviour code. A `cfg` may only select which `impl Facet for X` file is compiled (a `#[cfg(feature = ...)] mod st;` line in the file that owns the facet). The behaviour that calls the facet has none.
- No device-name branches. `tools/lint/rules/no-device-branch.yml` already fails a comparison with a device id or name in product code in TS, TSX, JS and Rust under `apps`, `packages`, `runtime`, `services`, `sdk` and `modules`; its Rust `ignores` list is a baseline of 6 files that "branched on a device before the rule existed: remove a file from the list when it is fixed, add none" [read]. Tests, `tools/`, test-support and sharc-rig-kit are outside it (see R6 for tests). C and assembler flags (`DL_CHAIN_SP`, `DV_ACTIVE_ONE_BIT`, `PA_KNOB_GROUP`; audit A) are not reached by it at all [decision 6: left as is].
- A device fact that is a number or a flag is data in `devices/*.toml`, not a constant in code (the `TRACKS = 16` case).
- The per-device build selection in `module.toml` (`devices = [...]`, 255 lines in 19 files) is the build-level twin of the impl file choice and stays: it says which object a device gets. It is not behaviour.

### R2. Facet traits have no default methods; static dispatch

- A facet trait declares every method without a body. A missing method is a compile error for the device build that implements it (`error[E0046]`). No `unimplemented!()`, no "return the neutral value" default.
- Dispatch is static: services are generic (`struct Machines<F: SourcePage + ParamStore>`) and monomorphised per device build. Each `.dks` is already built per device and contains one impl, so nothing is chosen at run time [inferred from audit A: "the two files are built per device by module.toml"].
- `dyn` only where a choice is truly made at run time (for example a tool that lists all devices, or the emulator host that loads either device in one process). A service on the card does not need it.
- Cost [inferred]: calls are direct and inlinable, so the per-call cost equals today's `cfg` forest. Binaries should shrink or stay equal, because dead arms and the guard checks go away. Generic monomorphisation can grow code if a large generic is instantiated per facet; keep the generic parts thin. **[open]** Prove it on the first migration: `.dks` sizes before and after for each device, and one paired A/B of instruction counts on the hot path (`tools/devtools/coupled_ab.py`; host instruction ratios per AGENTS.md). If either regresses, stop and report.

### R3. A genuinely impossible feature is declared, and its use is loud

- "The device cannot do this" is a **capability in device data** (`[capabilities]` in `devices/*.toml`), not an absent function. `devdata.rs` `validate` cross-checks capabilities with tables already (for example `dsp = "peer"` needs `[container] cf2`) [read, audit G1].
- The facet returns a **typed `Unsupported`** for it (an `Err(Unsupported::Feature(Cap))` in Rust, one documented SDK status at the C boundary, see R4). It is never a neutral value and never an `Option` that means "nothing".
- A module that needs a capability is checked **per (module, device) at build**. Generalise the existing "absence fails the build" tools [read, audit G3]: `needs_device = ["input.keys"]` (refuses patchkit gen, build and pack, naming device, patch set, module and table), `needed_when = [{ switch = ..., with = ... }]`, the `[targets]` list of a service, and "a module id in a patch set that the library lacks is an error". One checker takes the module's declared needs (capabilities and imports) and each device's profile and port, and refuses the pair with a message naming both. Today a `[[fx]]` content module on st fails only at load (audit C); under this rule the packer refuses it for st.
- If an unsupported path is **reached at run time** anyway (an old module on a new image), it logs an **error-level event** (a `sdk/decl/log.toml` record naming the facet and the capability) and shows a **visible indication** (the module or page shows as unavailable). It never succeeds silently.
- **`call_if_bound` goes.** An anchor that a facet needs is **required** for that device's build: a port that lacks it fails `patchkit gen` or the service bind, naming the anchor and device. `optional_anchors` stay only for features that are themselves optional, declared in the module (for example `cf.lfo.hook.wave_name3`, dt2 binds two sites and dn2 three), and the facet for that feature is then implemented for the devices that have the anchor only. For st, the 14 `native.rs` calls (draw, text, string, view) are either implemented for st or are not part of st's `SourcePage` facet; they are not "bound or no-op".
- The same for **unknown device ids**: the profile lookup returns a `Result`, and the caller fails (R6 covers tests). The 14 profile-lookup defaults (audit B) become errors at start.

### R4. Pinned status semantics

- Every SDK status code carries one documented class: **transient** (retry is meaningful) or **final** (retry cannot help), and one meaning. The class is a field in `sdk/decl/runtime.toml` `[load.status]` (and the per-call `returns` text states which codes can occur), generated into `dk/core/status.h` and the TS tables.
- Fix the mixed codes: `E_CHANGED` becomes "the token you hold is stale" (final for that token); "overview not ready" gets its own transient code or the existing `E_BUSY` with a documented meaning; the project counter mismatch is checked against that definition. `E_CONTRACT` returns to "needs another runtime version" only: "bad argument" and "feature absent on this device" get their own codes (`E_UNSUPPORTED` for the second, which R3 needs anyway). `E_NOT_FOUND` loses its "not yet known" use on the peer host. Add `E_PEER_NOT_READY` to the `returns` of every call that can return it, with its class.
- A test pins this: a host test per code that checks each return site against the declared class (a site that returns a final code on a retry path, or the reverse, fails). **[open]** How far a generated check can see return sites in Rust and C; start with the samples and project services, where the mixed codes are.
- A chooser or caller then needs no device knowledge: it retries a transient code, caches nothing on it, and treats a final one as final.

### R5. A contract suite per facet

- One host test suite per facet trait, **generic over the trait** (`fn suite<F: SamplePool>(make: impl Fn() -> F)`), run against **every device's impl** with fakes of firmware and the peer. The suite states what the service relies on (peaks have the requested column count, `window` of an unchanged entry equals a second call, a stale token is `E_CHANGED` and nothing else). A new impl passes the suite or does not merge.
- This is the seam-contracts work: the suite is the contract of the facet and replaces the assertions that sit in per-device device tests today. It is a unit test (no firmware, no emulator), so it runs in `mise run test:changed`.
- The suite is also where "the device has the capability so the facet must not return Unsupported" is tested: for each declared capability the facet works; for each absent one it returns `Unsupported`, never anything else.

### R6. One device test per behaviour on every device

- A device test asserts one behaviour and runs on **every device that has the behaviour**; device facts (a menu position, a trailer size, a key) come from device data, not from a ternary in the test. The 53 comparisons in 31 test files (audit B) move into helper lookups that read the profile.
- `ALL_DEVICES` is **derived from `devices/*.toml`** (`devicesOf(has)` already reads capabilities from the device files [read, audit F]), and includes `st` wherever the behaviour exists. `everyDevice: true` is the default of a record for a behaviour that every device has; a record that restricts devices names the capability that restricts them.
- **Unknown device ids fail loudly in tests too**: `runtime/core/src/rs/src/platform.rs:180` defaults to `profiles::DT2` for host tests that forget `with_profile` (audit B); that becomes a required argument. `device === 'dt2' ? A : B` is rejected by lint in tests as well; extend `no-device-branch.yml` to tests, with a baseline that shrinks [decision 5].
- The per-device copy tests (`shot/tests/syntakt/*`, `machine-rows-and-source-page` against `machine-own-page`, the dn2-only rig specs) are merged into one test per behaviour where the behaviour is the same; the observation that differs (glyph against overlay boxes) is a facet of the test fixture, not a second test.
- Selection: a test that names no device runs on the primary device at merge ([testing](../TESTING.md)), and on all devices it applies to at the milestone proof; this document does not change the gate.

## 4. Facet catalogue (first cut)

Names are proposals. A facet is added when its first migration lands; this list is the order of work, not a spec. **[open]** marks a question about the shape.

**machines** (most instances: audit A 11, C 25, D 4 families)

- `SourcePage`: page count, the knob codes of each page, where the page draws (the draw site), how a turn or click is delivered to the machine. Replaces the SHARC hooks (`native_page`, `srcpage`, `type_page`, `param_code`, `group`) against the st click pair. **[open]** Whether dn2's `group`, `type_reader`, `owner_type_load`, `frametype` hooks are part of this facet or of `MachineTypes`.
- `ParamStore`: read and write a machine parameter by code (`param::set_value` and its st equivalent).
- `Rows`: the rows records of a machine on the device (`services/rows/src/lib.rs:87` takes "the words it has" on st; the facet gives the row length as a fact and fails if a recipe is longer).
- `MachineTypes`: assign, evict and load a machine type; admission preconditions (`E_NO_REGISTRY` for SHARC, `E_NO_DSP` for peer) as one `start()` of the facet.
- `Voices`: install and retire a voice. Parking of an absent machine (`machines.rs:493`) belongs here as a method both impls must give, even if the st one is "nothing to park" written out.
- `Draw` (text, string, view): the 14 `native.rs` calls. **[open]** Whether st gets a real implementation or the ui-page facet covers it.

**samples** (audit C 12, E 6)

- `SamplePool` backing: `load`, `check`, `peaks`, `peaks_window`, `play`, `free_frames`, `tick`, `cancel`, `limit`. Today `Backing { Card, Store }` has two arms in every method (`backing.rs:14-17`), and the optional hooks (`dkpool_cancel`, `dkpool_peaks`, `dkpool_window_step`) may be 0. Under the rule the three are required methods of the trait; the Store impl implements `peaks_window` (the missing piece of #1220: one overview is stored; a window is computed from the store or declared `Unsupported` with a capability and the picker hides ZOOM).
- `SampleLifetime`: `detach` and `release` (Card does nothing on one, Store on the other). **[open]** One trait or part of `SamplePool`.
- `SamplesRoot`: the route decision `runtime/core/src/rs/src/storage/route.rs:30-57` (+Drive writer present or not) as a capability plus a typed refusal in place of `E_CONTRACT`.

**fx**

- `FxSlots`: the effect page table for the device (`rust-fx-tables`, `fxpage/table.rs:119` `device_facts`, `kit.rs:42` `in_ddr`), and `FxHost`: install and route an effect. This is coupled to the FX host model (migration step 3). **[open]** How st offers effects at all (the peer path has no fx service; `[targets]` lists dt2 and dn2).

**sequencer**

- `Tracks`: the count (from the profile, not `TRACKS = 16`) and the pattern offsets (`FirmwarePattern` per port). Smallest facet; the first one to prove the mechanism end to end.

**project**

- No device code paths found (audit D). Facet: only the status class of the counter mismatch (R4). **[open]** Confirm with the hardware check; the audit read, it did not run.

**lfo**

- `LfoWaves`: the wave-name hooks (`wave_name` two sites, `wave_name3` three on dn2); no st implementation. The facet makes st an explicit `Unsupported` with the capability `lfo` false.

**shortcuts**

- `PanelKeys`: key codes of the device (`lacks_key`, `module_default(device_id, ..)`); an unknown device is an error, a key that the device lacks is a typed `Unsupported` that shows in the settings screen (today the binding is inactive without a word).

**ui pages**

- `Page`/`Canvas`: the one drawing surface (`dk_canvas`) is already shared; the per-device facts are the page area and keys (device data). **[open]** whether any facet is needed beyond data.

**Content modules**

- Module code stays one path per module. A module with two implementations (`shot`: SHARC `shot.s` and peer `shot.c`, `module.toml:30-42`) declares them with `requires = { dsp = ... }` as today; the checker of R3 refuses a device that no variant covers. Hand-set numbers (`[uses.dt2]`, `[uses.dn2]`, `[uses.st]`, `module.toml:49-66`) are derived from device data where they come from a device fact. **[open]**

**Out of scope here**: assembler and C platform pairs (`dsp-voice`, `dyndsp`, `dynfx`, `dsp-link` per device; audit D runtime). They are already one object per device chosen by `module.toml`; they implement the facets from below and do not call up.

## 5. Performance and memory

- Static dispatch is zero-cost calls (R2). The expected change in size is a reduction (dead arms, guard branches and duplicated `cfg` paths removed) with a risk of growth from monomorphisation.
- Measure on the first migration, before the second starts:
  1. `.dks` byte sizes of the machines service for dt2, dn2 and st, before and after.
  2. Stack and static memory of the services (the machines peer voices need 66 KiB of payload buffers on st; do not change that).
  3. One paired A/B on the hot path with `tools/devtools/coupled_ab.py` for dt2 and dn2: ceiling first (the share of time in the migrated code), then the pair; judge path-length with the host instruction ratios.
- Stop rule [inferred]: a regression above the noise of the A/B, or a size growth the card budget cannot take, ends the migration and goes back to Em.

## 6. Migration

One PR per step. Each PR carries: the facet trait, the impl per device, the contract suite (R5), the device tests on every device the behaviour exists on (R6), the removed forks (the `cfg`, the baseline entries, the `call_if_bound` sites), and the lint updates. Device proof once per PR at the end, with the printed `device proof now` selection, not per commit.

| Step | Scope | Estimate | Confidence |
| --- | --- | --- | --- |
| 1. machines | `SourcePage`, `ParamStore`, `Rows`, `Voices`, `MachineTypes`, `Draw`; remove `call_if_bound`, `peer-audio` cfgs in `machines.rs`; the #1220 fixes already follow the rules, so they are the first impls | 3 to 4 days | medium: the service has the most instances and two `service!` files |
| 2. samples | `SamplePool` with `peaks_window` on the Store backing; E_CHANGED, E_CONTRACT, E_NOT_FOUND and E_PEER_NOT_READY fixes (R4) with the SDK declaration and chooser changes; the sample view (peak fetch, retry on a transient status, zoom window, the NO DETAIL state) moves out of shot into one waveform component of the digikit design system's SDK, so no module re-implements the retry rules | 3 days | medium: the SDK status change touches the C chooser (`sdk/src/chooser/logic.c`) and modules |
| 3. fx with the FX host model | `FxSlots`, `FxHost`, the st question | 3 days, **[open]** | low until the host model is designed |
| 4. sequencer, project, lfo, shortcuts | `Tracks` first (small, fixes the 16 against 12), then `LfoWaves`, `PanelKeys`, project statuses | 2 days | high for `Tracks`, medium for the rest |
| 5. tests and tooling | `ALL_DEVICES` from device data, 53 test comparisons, `no-device-branch` on tests, merge of the per-device copies | 2 to 3 days | medium |

### 6.1 The waveform component (step 2)

The sample view leaves shot and becomes part of the digikit design system's SDK. The design-system session owns its API (agreed with it on 2026-12-16); the samples step owns the service calls and the status classes. Constraints:

1. **Two parts.** A draw-only component `waveform` (`sdk/include/dk/ui/components/waveform.h`) draws a state value into the canvas box it is given, with no screen coordinates, and takes a trailing `const dk_waveform_style *` (NULL is the stock look, `dk_waveform_style_stock()`). A pure behaviour owns the fetch, retry and zoom rules: the caller owns the state; answers, status classes and ticks go in; actions come out ("ask for window W", "show NO DETAIL", "show peaks"). The module or a thin helper makes the service calls, so the rules are unit-tested with no device.
2. **Classes, not codes.** The behaviour reads the R4 status classes (transient: ask again; final). A transient answer never lands in the peak data, and NO DETAIL clears when a window answers. Both #1220 bugs (`sample_view.c` at 72395b752) become unit tests.
3. **No allocation in draw.** Peak data is caller-owned; the zoom window is part of the state; zoom and scroll turns go through dkcontrols' `KnobMotion` with a device-data curve, like the other knobs.
4. **Stories and goldens.** A showcase, the edge cases (loading, transient retry pending, NO DETAIL, deep zoom, clipped peaks, empty sample) and one contract story, with goldens per device and the clip guard.
5. **Order.** The design system's box-based components and styles merge first. The stock sample editor's waveform geometry is measured from firmware (as finding 203 did) and checked by a second agent before the API is fixed. The change is additive under the `sdk/decl` versioning rules, with Doxygen on every symbol.

Total about 13 to 16 days of agent work, spread over the steps, plus the R2 measurement. By AGENTS.md ("before work likely to take more than a day, state payoff and confidence"): payoff is a removal of the class of fault in 1.1 (silent degrade on a third device) and a cheaper fourth device; confidence in the payoff is medium to high for steps 1, 2 and 4, low for step 3. Recommendation: do steps 1 and 2 and stop for a review, since they hold the #1220 faults and measure the cost of R2.

## 7. Enforcement

The rules of section 3 are held by ast-grep rules, one file per rule under `tools/lint/rules/` (`sgconfig.yml` lists that directory), so no rule lives only in a review.

**One tool: ast-grep, not GritQL.** ast-grep is in the repo (`@ast-grep/cli` 0.51.4), the pre-commit hook and CI both run it, rules are YAML, and it parses Rust, C, TypeScript and TSX, which covers every language these rules need. GritQL would be a second tool, a second rule syntax and a second hook, for rewrite and multi-file power that no rule here uses. Recommendation: stay on ast-grep; reconsider only if a rule needs a cross-file query that a script beside it cannot answer.

**How the existing baseline works [read].** ast-grep itself keeps no baseline. Two mechanisms sit on top of it:

- A per-rule `ignores` list of files that broke the rule before it existed (`no-device-branch-rust` lists 6). A file leaves the list when fixed; none joins.
- A JSON ratchet, `config/test-contract-baseline.json`, written by `node tools/lint/test-contract.mjs --write` through `tools/lint/ratchet.mjs`. `--write` only removes entries (an offender that the merge-base baseline does not list is refused). Both the CI target (`test-contract`, a dependency of `lint`) and the staged hook (`tools/nx/staged-check.mjs ast-grep`, which calls `findingProblems` from `test-contract.mjs`) judge findings the same way: a baselined file passes, any other finding fails.

New rules use the second mechanism: each adds a key to that baseline file (or a sibling `config/device-facets-baseline.json` read by the same `findingProblems`; decided in the first step that adds a rule, one file is preferred) with `{ file: count }` taken from the scan on the day the rule lands. Counts only shrink. **Where they run:** the staged pre-commit hook (`ast-grep` command in `lefthook.yml`, its `glob` gains `c,h` for the C rules) and the CI `lint` job through `test-contract`; the same command and the same baseline, so a commit that passes the hook passes CI. The rule files below are sketches in the syntax of `no-device-branch.yml`; the exact node kinds are confirmed with `ast-grep --debug-query` in the step that adds each.

### E1. `no-device-cfg` (R1, audit A)

- **Files**: `no-device-cfg-rust.yml` (Rust), `no-device-cfg-c.yml` (C). Paths: `services`, `runtime`, `packages` (not the emulator hosts), `modules`, `sdk/src`. Added in step 1.
- **Matches (Rust)**: an attribute or macro whose `cfg` tests a device feature (`peer-audio` and any later `<device>` feature), unless it selects a file or a facet impl.

```yaml
id: no-device-cfg-rust
language: Rust
rule:
  kind: attribute_item
  regex: 'cfg(_attr)?\(.*feature *= *"(peer-audio|dt2|dn2|st)"'
  not:
    any:
      - precedes: { kind: mod_item }
      - precedes:
          kind: impl_item
          has: { field: trait, regex: 'Facet$' }
```

A second `any` arm matches `macro_invocation` `cfg!(feature = "...")`, which is never allowed.

- **Allows**: `#[cfg(feature = "peer-audio")] mod st;` and `#[cfg(...)] impl SourcePageFacet for St { .. }`, the file selector of R1.
- **Matches (C)**: an `#if`, `#ifdef` or `#ifndef` of a device flag inside a function body; a guard around whole definitions at file level is a file selector and passes.

```yaml
id: no-device-cfg-c
language: C
rule:
  any:
    - kind: preproc_if
    - kind: preproc_ifdef
  has: { field: condition, regex: 'DL_CHAIN_SP|DV_ACTIVE_ONE_BIT|PA_KNOB_GROUP|DK_DEVICE_\w+' }
  inside: { kind: function_definition, stopBy: end }
```

- **Baseline**: 14 Rust sites (11 decisions) and the C sites that sit inside functions, by file, from the first scan (audit A). Per decision 6 the runtime platform flags stay: files under `runtime/core` that use them at file level do not match, and any that match inside functions are baselined, not fixed now.

### E2. `no-facet-default-method` (R2)

- **File**: `no-facet-default-method.yml` (Rust). Added in step 1, with the first facet.
- **How a facet is marked**: by name, a trait whose name ends in `Facet` (`SourcePageFacet`). A name is a plain `type_identifier` that ast-grep matches by `regex` on the declaration, with no proc macro and no comment parsing; a doc tag (`/// facet`) is a `line_comment` sibling whose position and attachment ast-grep does not model reliably, and an attribute needs a derive-like macro. The catalogue names in section 4 are shorthand; the traits carry the suffix. A trait that is a facet but lacks the suffix is caught in review of the first PR and by the contract suite of R5, which is generic over `*Facet` traits.
- **Matches**: a method with a body inside such a trait (a method without a body is a `function_signature_item` and passes).

```yaml
id: no-facet-default-method
language: Rust
rule:
  kind: function_item
  inside:
    kind: declaration_list
    inside:
      kind: trait_item
      has: { field: name, regex: 'Facet$' }
```

- **Allows**: required methods; provided behaviour moves to service logic or a free function. A `where Self: Sized` helper is not allowed either; write it outside the trait.
- **Baseline**: none (no facet exists before step 1), so the rule starts at zero.

### E3. `no-device-branch` extended (R1, R6, audit B)

- **Files**: the existing `no-device-branch.yml` gains `no-device-branch-c` (C: `strcmp(.., "dt2")`, comparisons of a device id constant) and the test and helper paths are removed from `ignores`: `**/tests/**`, `**/*.test.*`, `packages/test-support/**`, `packages/sharc-rig-kit/**`. Test-support moves in step 5.
- **Matches**: unchanged: a `binary_expression` with `==`/`!=` against a device string, and a `switch_case` or `match` arm on one. In tests this also catches `device === 'dt2' ? a : b`: add `kind: ternary_expression` whose `condition` has such a binary expression, since a ternary on a name is the usual test form.
- **Allows**: a device id as the value of a table, a record or a fixture parameter; naming a device in prose. A test that must pin a device gets it from `devicesOf(has)`.
- **Baseline**: the Rust `ignores` list (6 files, shrinks in the steps that own them) and, for tests and helpers, entries in the JSON ratchet: 53 comparisons in 31 test files (audit B) plus the C and `tools/` hits found by the first scan. Only shrinks; step 5 drives it to zero and the `ignores` for tests go away.

### E4. `no-call-if-bound` (R3, audit C)

- **File**: `no-call-if-bound.yml` (Rust). Added in step 1 with a baseline of 19 call sites (`fw.rs` 5, `native.rs` 14) plus its definition in `guard.rs`.

```yaml
id: no-call-if-bound
language: Rust
rule:
  any:
    - pattern: call_if_bound($$$)
    - kind: function_item
      has: { field: name, regex: '^call_if_bound$' }
```

- **Allows**: nothing. As each site is migrated its baseline entry goes; when the last goes, the definition goes and the rule stays at zero so it cannot return. Missing anchors are then build failures of R3, not a rule.

### E5. `no-default-device-fallback` (R3, R6, audit B)

- **File**: `no-default-device-fallback.yml` (Rust, plus a TypeScript sibling for `?? 'dt2'` and `|| 'dt2'`). Added in the step that migrates the lookup it touches.
- **Matches**: a device id used as the fallback value of an `Option`, `Result` or lookup, and a profile lookup that defaults.

```yaml
id: no-default-device-fallback-rust
language: Rust
rule:
  any:
    - pattern: $X.unwrap_or($D)
    - pattern: $X.unwrap_or_else($$$)
    - pattern: $X.unwrap_or_default()
  has:
    regex: 'DT2|DN2|ST\b|profiles::\w+|"dt2"|"dn2"|"st"'
    stopBy: end
```

The set of callee names (`profile_of`, `DeviceProfile::for_id`) is closed in the first scan so that only device and profile fallbacks match, not every `unwrap_or`.

- **Allows**: a `match` that returns an error for an unknown id; `unwrap_or` on values that are not device ids.
- **Baseline**: the 14 profile-lookup defaults (audit B) and `platform.rs:180` (`profiles::DT2` default), by file; each step removes the ones it migrates.

### E6. Status classes (R4): in the SDK generator, not ast-grep

Every status in `sdk/decl/runtime.toml` `[load.status]` carries a `class` (transient or final) and a meaning, and the generator that writes `dk/core/status.h` and the TS tables **fails when a status lacks a class**, and when a `returns` list names a code that does not exist. This is a property of a declaration file, which the loader already validates (`packages/dkdecl`), so it is a schema rule with one owner and needs no syntax matching. ast-grep cannot see what a return site means; the per-site check (a final code on a retry path) stays a host test as R4 says, and starts with the samples and project services. Added in step 2 with the SDK change.

### Summary

| Rule | Language | Baseline at start | Step |
| --- | --- | --- | --- |
| `no-device-cfg` | Rust, C | 14 Rust sites, in-function C sites | 1 |
| `no-facet-default-method` | Rust | 0 | 1 |
| `no-device-branch` (extended) | TS, Rust, C | 6 Rust files + 53 test comparisons in 31 files | 1 (C), 5 (tests) |
| `no-call-if-bound` | Rust | 19 sites | 1, last site gone at 1 or 2 |
| `no-default-device-fallback` | Rust, TS | 14 defaults + `platform.rs:180` | with each lookup, finished by 5 |
| status class | generator | n/a | 2 |

## 8. Decisions (agreed 2026-12-15)

Em agreed with the plan and with all ten decisions as recommended.

1. **Scope**: R1 to R3, R5 and R6 are adopted now; R4 (status classes) comes with step 2, since it needs an SDK change.
2. **Facet granularity**: many small traits, one per concern, combined in a per-device bound trait (`Machines<D: MachineFacets>`, where `MachineFacets` only combines the small ones), so a suite tests one concern.
3. **What st lacks**: ZOOM is implemented for st (the hardware look needs it); fx is declared unsupported on st until the FX host model exists; each choice is written into `devices/syntakt.toml`.
4. **New status codes**: add `E_UNSUPPORTED` and a transient "not ready" code, and re-class `E_CONTRACT` and `E_CHANGED`: one clean break, with the modules in the tree updated in the same PR (clean breaks are accepted while modules are few).
5. **Tests in the lint**: `no-device-branch` extends to tests and helpers with a shrinking baseline (53 comparisons now); the helpers read the profile.
6. **C and assembler device flags** (`DL_CHAIN_SP`, `DV_ACTIVE_ONE_BIT`, `PA_KNOB_GROUP`) stay: they select one object per device. Revisit when a runtime platform object moves to Rust. E1 covers only `#if` inside C function bodies.
7. **Required anchors**: a missing anchor is a build failure for the device. The first migration lists what st's `Draw` needs and drops the rest from that facet, so no anchor is invented for st.
8. **Run-time `dyn`**: allowed only in tools and the emulator host; a service on the card is always static.
9. **Order of work**: `Tracks` first as a half-day spike inside step 1 (it proves the mechanism and the R2 measurement), then machines.
10. **Unknown device ids** fail at start in services and in tests, replacing the 14 defaults, as part of each step that migrates the lookup.

## 9. Findings to fix separately

- **Stale references to `tools/nx/device-literals.mjs`.** That script no longer exists; the check is `tools/lint/rules/no-device-branch.yml`. AGENTS.md is already updated on origin/main (line 54 names the rule). Still stale [read]: `runtime/core/module.toml:13` (comment "device-literals baseline"), `docs/plans/rc3-briefs.md:226,314`. Also `sdk/decl/imports/runtime.toml:103` ("DT2 or DN2" for the device id; st exists) and `sdk/decl/runtime.toml:54` `DSP_H_DEVICE` ("1 dt2, 2 dn2"). One small docs and comments change, separate from this design.
