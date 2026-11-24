# Runtime contract and package lifecycle

Date: 2026-11-22. Status: **approved by Em 2026-11-22; RC2 active (RC2b), RC2s designed.** Items: **RC0** to **RC6**, plus the deferred **RC-D** (DSP-side installer).

This plan replaces the open parts of [runtime-and-services.md](runtime-and-services.md) and the "Remaining ownership work" of [ARCHITECTURE.md](../ARCHITECTURE.md). Where it disagrees with older docs, this plan wins and the older text is overwritten when the item lands. The static evidence is [finding 158](../findings/158-service-entry-survey.md) (service entries) and [finding 147](../findings/147-syntakt-flash-image-size.md) (Syntakt image size).

## 1. Goal

A small runtime that names no service and no domain concept. It owns boot and recovery, the package lifecycle, safe calling contexts and shared mechanisms. Services own their domain state, policy, records, resources and versioned operations. Content modules depend on services.

Done means:

- A new service, and the modules that use it, ship as card files. No runtime edit, no runtime rebuild, no reflash. The exception: a service that needs a new SHARC entry site needs a flash until RC-D lands (section 9).
- Loading, unloading and reloading a module or a service from the DIGIKIT menu use one code path. Unloading the last consumer of a service unloads the service, unless the selection pins it.
- `image-modules/` does not exist. Everything resident (flashed) is in `runtime/`. A service has no resident code.
- The flashed runtime is a small resident core: boot, safe mode and recovery, store and Transfer, the platform, and a stage-1 loader. The lifecycle, the full loader and the menu app load from the card as a system package (item RC2s). Every item states its size change and justifies any growth (section 11). The Syntakt image fits its container.
- Every behaviour has its test at the lowest layer that sees it (section 10).

## 2. Glossary

One meaning per word. These replace the older terms listed on the right.

| Term | Meaning | Replaces |
| --- | --- | --- |
| **runtime** | Everything resident: `runtime/core` (the core) and `runtime/platform` (the platform). | "image", "image module", "adapter" for all L1 code |
| **core** | `runtime/core`: boot, recovery, the package manager, installers, link, store, settings, jobs, diagnostics, query broker. Device- and service-neutral. | |
| **platform** | `runtime/platform/*`: resident code tied to the hardware or the firmware: the reset installer, the boot, UI-loop and MIDI hooks, `dsp-link`, UI, input, storage and USB drivers, the SHARC slot catalogue. | "adapter", "plug-in point", "fix" |
| **package** | A card file the core loads: a **module** (`.dkm`) or a **service** (`.dks`). | |
| **service** | A package that provides an API (a **provider**). One service per name and major version. | "provider" as a separate noun; "service" for SDK import groups |
| **module** | A content package (machine, effect, LFO shape, tool). It consumes services. | |
| **consumer** | A package that needs a service: a module or another service. | |
| **need** | A consumer's dependency on a service: name, minimum version, imports, resource uses, records. Derived by the packer. | "uses" and "needs" as two tables |
| **pin** | A selection entry that names a service directly, so it stays loaded without a consumer. | |
| **operation** | A versioned function a service exports. Reached through an SDK import or a service-local import. | |
| **query** | A synchronous request from a resident app to a service, in the UI task (`dkrt_service_query`). | |
| **record** | Data a consumer contributes to a service: kind local to the service, checked and applied by it. | global `[records.kinds]` |
| **resource** | Counted capacity a service (or the core) declares; consumers claim units; the core sums and admits. No meaning in the core. | fixed `[capacity.kinds]` ids for domain rows |
| **object** | A live thing a service gives a consumer through its own API (a pool handle, an effect instance). Not a core concept. | "shared live resource" |
| **part** | An optional part of the service contract (records, DSP, tick, query, describe). A service adopts only the parts it needs. | "facet" |
| **entry** | How stock code reaches our code: a **hook** (a code patch at a site) or a **slot** (a pointer word a flashed stub reads). | |
| **installer** | Core object that writes and restores entries: `ColdFireInstaller`, `SharcInstaller`. | |
| **port file** | `.dkport`: firmware names, sites and stock check values for one firmware version. | "binding" |
| **app** | A resident UI program in `runtime/apps` (`digikit-menu`). | |

## 3. Problems this plan fixes

Read from code on 2026-11-22 (lane `lane/fx-route-policy`).

1. **Two lifecycles.** Providers load only at boot through `Slot::Provider`; modules load at boot and at run time. Provider unload exists only as failure handling (`take_down`, `unload_rec_inner` `!module` branch). The reload job refuses `.dks` paths (`reload.rs`).
2. **Two dependency mechanisms.** The planner orders by NEEDS/PROVIDES tables (`plan.rs`); the linker resolves imports separately (`loader/mod.rs` `check_file`). Nothing records which loaded package uses which service. `take_down` finds dependents by scanning boot-time header tables (`needs_hash`); modules loaded at run time may be missed [O].
3. **Domain knowledge in the core.**
   - `handlers.rs` bridges `dkrt_fx` to `dk_fx_routes_entry` and the MODULES reply to `dk_machines_module_info`.
   - `svc_rows.rs` holds a callback-order table naming six services.
   - `[records.kinds]` carries `service = "machines"` and is generated into the core's `gen_sdk.rs`.
   - `[capacity.kinds]` has domain ids (`MACHINE_ROWS`, `VOICE_ROWS`, `FX_SLOTS`, `SEND_SLOTS`, `MAP_ENTRIES`).
   - `DspState` (voice and effect rows) is part of the ABI, and 8 of the 25 `ServiceRow` callbacks are voice or effect row steps.
4. **A fixed service row.** `ServiceRow` is 25 function pointers. Adding one changes `SVC_ABI` for every service.
5. **Service state in statics.** `Service<C>` methods are associated functions; state is crate statics. Host tests cannot make two instances or reset one.
6. **Resident code in the wrong place.**
   - `runtime/platform/dyndsp` requires the `dsp-voice` and `fx` points, and `dsp-link` names `_dl_vrows`, `_dl_frows` and `_sp_tail`: the runtime depends on service points.
   - `platform.rs` calls `dkfw::samples::worker_*`.
   - `image-modules/` mixes plug-in points, drivers, fixes and test proofs.
7. **Size.** The Syntakt `device` set is 5,888 bytes over `container_max` (section 14).

### Relation to other plans

- **E, extension model** ([extension-model.md](extension-model.md), active in lane `ext-model`): E gives content-module hot reload, derived keys with one planner rule and one contract suite per service. It leaves service replacement out of scope. RC1 adds new files only and can run beside E. RC2 and RC3 start after E's open branches merge; they reuse E's contract suite and key rule rather than adding a second one.
- **H, hot reload** ([digikit-hot-reload.md](digikit-hot-reload.md), todo): RC2 replaces it. Its findings on hook gates and task-reachable code are inputs to RC2's `can_stop` and refusal rules.
- **RS-S and RS-C, runtime slimming**: done. RC3 finishes the deferred `fx_entry` bridge.
- **R12-8, SHARC stubs**: the slot catalogue in section 9 is its stub design, owned by the platform instead of the points.

## 4. Target layout

```text
runtime/
  core/            the core (Rust): boot, packages/, install/, link, store, settings, jobs, diag, query
  platform/        resident platform code: expansion, platform, dsp-link (+ SHARC slot catalogue),
                   ui, input, health, storage and USB drivers, sample transport (DN2), peer-image (ST)
  apps/            digikit-menu
services/<name>/
  src/             the service crate: owner objects, host-tested over FakeCore
  dks/             module.toml, service!(...), hooks.rs (entries), fw.rs
  tests/           unit, assembly and device tests of the service
modules/<kind>/<author>/<name>/
sdk/               shared public contract: headers, sdk.toml, templates
ports/             firmware declarations and port files
tests/fixtures/modules/local-ping*   the reference contract fixtures (RC1, extended in RC3)
```

`image-modules/` is removed in RC5. Section 9 lists where each item goes.

### Code layout

Every RC change follows the "Code layout" rule of [AGENTS.md](../../AGENTS.md): one file per concept named after its noun, no logic in `lib.rs` or `mod.rs`, behaviour of a large type split into a folder of `impl` blocks, private state, tests beside the code. The RC crates:

```text
runtime/core/abi/src/package.rs      PackageId (shared by dkrt-fit and dkrt-lifecycle)
runtime/core/abi/src/version.rs      version_satisfies
runtime/core/lifecycle/src/           dkrt-lifecycle
  lib.rs                             crate doc, mod lines, pub use
  graph.rs                           PackageGraph: construction, the acyclic rule, lookups
  graph/bring_up.rs                  bring_up_order
  graph/take_down.rs                 take_down_order, the orphan rule
  node.rs, live.rs, steps.rs, refusal.rs
runtime/core/fit/src/ledger.rs       ResourceLedger
runtime/core/lifecycle/src/manager.rs  RC2: PackageManager, generic over the Placer, Linker, Installer and ProviderHost seams
runtime/core/src/rs/src/lifecycle/   RC2: the runtime's real Placer, Linker and ProviderHost
runtime/core/src/rs/src/install/     RC4: mod.rs (Installer, Entry, Installers), coldfire.rs, sharc.rs
```

## 5. Package manifests

The packer derives every table from these manifests and from the module's `init` calls. The core reads only the packed header tables.

```toml
# services/fx/dks/module.toml
[module]
id = "core/services/fx"            # ids do not change
role = "service"
service = "fx"
version = "3.0.0"                  # major = API compatibility

[[service.resource]]
name = "effect_slots"              # consumers write fx.effect_slots
limit = "profile:fx_slots"         # a number, "profile:<key>" (devices/*.toml), or "init" (declared in start)

[[service.resource]]
name = "fx_cost"
draws_from = "core.dsp_cost"       # units also count against the core's DSP budget
aggregate = "sum"

[[service.record]]
name = "effect"                    # local kind; the packed kind is (service hash, 1)
kind = 1
len = 0x1a4

[[export]]
name = "dk_fx_routes"              # an SDK import implemented here, or a service-local operation

[[hook]]                           # existing syntax: a ColdFire site resolved through the port file at load
name = "cf.page.hook.page_desc"
[[fill]]                           # existing syntax: a slot of the SHARC slot catalogue (section 9)
name = "dsp.fx.master"
```

```toml
# modules/fx/acme/chorus/module.toml: written by the packer from imports and init, not by hand
[[need]]
service = "fx"
min_version = "3.0.0"
imports = ["dk_module_ctx_add_fx", "dk_fx_routes"]
records = ["effect"]
resources = { "fx.effect_slots" = 1, "fx.fx_cost" = 1800 }
```

A service path in the selection is a pin (no new field; the selection's paths are shared by modules and pinned services).

## 6. Service contract

### 6.1 Rust side

A service is one owner object. The `service!` macro holds the one instance in a static cell and passes `&mut self`. Host tests construct it directly.

```rust
// runtime/core/abi/src/provider.rs
pub trait Provider<C: CoreApi>: Sized {
    /// Declarations the core checks against the packed header: resources with an "init" limit, entries.
    fn declare(&self, d: &mut Declarations) {}
    /// After placement and linking. Allocate state; no consumer is attached yet.
    fn start(core: &C) -> Result<Self, Status>;
    /// A consumer came up. Its records for this service arrive here.
    fn attach(&mut self, core: &C, consumer: &Consumer<'_>) -> Result<(), Status> { Ok(()) }
    /// A consumer goes down. Free everything it owns here: rows, objects, routes.
    fn detach(&mut self, core: &C, consumer: ConsumerId) {}
    /// Whether this service and its consumers may go down now (e.g. not while the transport plays).
    fn can_stop(&self, core: &C) -> Result<(), Status> { Ok(()) }
    /// Last call before the core restores entries and frees the package.
    fn stop(self, core: &C) {}
}

/// Optional parts. Each one is a separate tagged table in the packed row.
pub trait Records { fn validate(kind: u16, bodies: &[&[u8]], report: &mut dyn FnMut(Problem)); }
pub trait DspPart<C: CoreApi> { fn admit(&mut self, core: &C, c: &Consumer<'_>) -> Result<(), Status>; fn release(&mut self, core: &C, who: ConsumerId); }
pub trait Ticker<C: CoreApi>  { fn tick(&mut self, core: &C, phase: Phase); }
pub trait Query               { fn query(&self, op: u32, req: &[u8], reply: &mut [u8]) -> Status; }
pub trait Describe            { fn describe(&self, who: ConsumerId, out: &mut WordSink); }
```

`Records::validate` stays callable without a device, so `patchkit records --check` runs the same rule before load.

### 6.2 C ABI: tagged parts

```rust
#[repr(C)]
pub struct ProviderRow {
    pub abi: u32,                 // PROVIDER_ABI: changes only when this struct or PartRef changes
    pub name: u32,                // service name hash
    pub parts: *const PartRef,
    pub nparts: u16,
}

#[repr(C)]
pub struct PartRef {
    pub tag: u32,                 // PART_LIFECYCLE (required), PART_RECORDS, PART_DSP, PART_TICK, PART_QUERY, PART_DESCRIBE
    pub version: u16,             // per-part version: a new callback is a new version of one part
    pub table: *const (),         // the part's function table
}
```

The core finds a part by tag. A missing part means "not adopted". A part with a newer version than the core knows is refused at admission with a clear status. Adding a part or a part version changes no other service.

### 6.3 Service example

```rust
// services/fx/src/lib.rs: owner objects by concept
pub struct Fx { effects: EffectTable, routes: RouteRules }

impl<C: CoreApi> Provider<C> for Fx {
    fn start(core: &C) -> Result<Self, Status> {
        Ok(Fx { effects: EffectTable::new(core.profile().fx_slots), routes: RouteRules::default() })
    }
    fn attach(&mut self, core: &C, c: &Consumer<'_>) -> Result<(), Status> {
        for body in c.records(KIND_EFFECT) {
            self.effects.admit(core, c.id(), EffectRecord::parse(body)?)?;
        }
        Ok(())
    }
    fn detach(&mut self, core: &C, who: ConsumerId) {
        self.routes.forget(who);
        self.effects.remove_owner(core, who);
    }
    fn can_stop(&self, core: &C) -> Result<(), Status> { self.effects.refuse_while_routed(core) }
}

impl Query for Fx {
    fn query(&self, op: u32, req: &[u8], reply: &mut [u8]) -> Status {
        match op {
            OP_ROUTE_CHOICES => self.routes.choices(&self.effects, req, reply),
            OP_LIST_EFFECTS  => self.effects.list(reply),      // replaces the dkrt_fx bridge
            _ => DKRT_E_MISSING,
        }
    }
}

service!(Fx, parts = [Records, DspPart, Query, Describe]);
```

### 6.4 Choosing an API

- **SDK import** (`sdk.toml`): a public contract the project keeps stable for all modules, e.g. `dk_module_ctx_add_fx`. The service implements it; the header ships in the SDK.
- **Service-local import** (`[[service_import]]`): an API defined in the service's own header, versioned with the service. No SDK edit.
- **Query**: a resident app asks a service in the UI task. The service owns operation numbers and layouts.

The core resolves all three by name hash against live services. None needs a core rebuild.

### 6.5 Records and resources

- A packed record carries `(service hash, local kind, length)`. The core routes each record to its service's `attach`; it holds no kind table. `sdk.toml` keeps only the typed builder declarations of SDK imports.
- A resource is `(owner, name hash, limit, aggregate, draws_from)`. The core's own resources are `core.modules`, `core.arena`, `core.stage`, `core.dsp_area`, `core.dsp_cost`, `core.store`, `core.settings`. Every other capacity is declared by its service.
- The planner checks fit from header tables only, before any code runs. A resource with a limit of `"init"` is checked at `start`.
- The DSP voice cost rule (`max(per-voice cost) * voices + sum(effect costs)`) becomes an aggregate: `machines.voice_cost` with `aggregate = "max"`, `scale = "profile:dsp_voices"` and `draws_from = "core.dsp_cost"`.
- The CAPACITY reply lists `(owner, name hash, limit, used, largest)`. Hosts take labels from the manifests.

### 6.6 Settings

Decided in E1 (2026-11-24). Three layers, each with one job:

- **Provider contract** (runtime to service) stays generic: lifecycle, Records, Dsp, Tick, Query, Describe. No Settings part, no field kinds, no labels.
- **Settings store** holds every value: a module reads and writes keys under its own name through the SDK `dk_settings_*` calls; a service reads and writes full keys through `CoreApi::settings_get/put`. The store keeps persistence, the project overlay and the change notice. Settings a service owns about a module live under the service's namespace (the FX route is `fx/route/<module id>`).
- **UI** goes through the UI SDK and the menu app. A package (module or service) may own UI: it adds a row to the stock SETTINGS list with `dk_ui_settings_row` and shows stock dialogs. The fx service adds FX ROUTING; a pick saves `fx/route/<id>` and reloads the effect module, or defers the reload to transport stop with `dkc_reload_when_possible`. The DIGIKIT menu knows no service; its route panel is deleted.
- **Describe** gives a host tool opaque words per consumer; the MODULES reply carries them as per-service sections (caps bit `MODULE_SECTIONS`). It replaced the `dkrt_fx` and `dk_machines_module_info` bridges.
- Known limit: the stock SETTINGS list is rebuilt only when the menu is built and on a project change, so a live-loaded service's row appears, and an unloaded one disappears, at the next project change (follow-up: a rebuild trigger in the UI SDK).
- **Module fields as data (RC3m):** a page helper in the UI SDK built from declared keys stays a later item.

## 7. Core owners

Each owner holds its own state, has a narrow interface and has a fake.

```rust
// runtime/core/lifecycle/src/graph.rs: pure, no I/O
pub struct PackageGraph { nodes: ArrayVec<Node, MAX_PACKAGES> }
pub struct Node { pub id: PackageId, pub provides: Option<Api>, pub needs: ArrayVec<Need, MAX_NEEDS>, pub pinned: bool }

impl PackageGraph {
    pub fn from_tables(tables: &[HeaderTable]) -> Result<Self, Refusal>;
    /// Services before their consumers; refuses an unmet or cyclic need.
    pub fn bring_up_order(&self, roots: &[PackageId], live: &LiveSet) -> Result<Steps, Refusal>;
    /// Consumers first, then the target, then services left with no consumer and no pin.
    pub fn take_down_order(&self, target: PackageId, live: &LiveSet) -> Steps;
    pub fn services_of(&self, p: PackageId) -> impl Iterator<Item = PackageId> + '_;
}
```

```rust
// runtime/core/fit/src/ledger.rs: pure
pub struct ResourceLedger { pools: ArrayVec<Pool, MAX_POOLS> }

impl ResourceLedger {
    pub fn declare(&mut self, owner: PackageId, r: &ResourceDecl) -> Result<(), Status>;
    pub fn fits(&self, wants: &[Want]) -> Result<(), Short>;          // the planner, before load
    pub fn claim(&mut self, consumer: PackageId, wants: &[Want]) -> Result<(), Short>;
    pub fn release(&mut self, consumer: PackageId);
    pub fn withdraw(&mut self, owner: PackageId) -> Result<(), Status>; // refused while claims remain
    pub fn report(&self, out: &mut CapacitySink);
}
```

```rust
// runtime/core/src/rs/src/install/mod.rs
pub trait Installer {
    fn install(&mut self, owner: PackageId, entries: &[Entry]) -> Result<(), Status>; // all or nothing
    fn restore(&mut self, owner: PackageId) -> Result<(), Status>;                     // E_BUSY: retry next pass
}
pub enum Entry { Hook { site: SiteRef, target: u32 }, Patch { site: SiteRef, bytes: PatchBytes }, Slot { slot: SlotRef, target: u32 } }

/// Routes each entry by the CPU the port data gives for its site.
pub struct Installers<CF: Installer, DSP: Installer> { pub coldfire: CF, pub sharc: DSP }

// install/coldfire.rs: check stock bytes, mask interrupts, write, flush. Over a CodeMemory trait.
pub struct ColdFireInstaller<M: CodeMemory> { mem: M, owned: EntryLog }
// install/sharc.rs: v1 fills catalogue slots through the link queue; RC-D v2 patches sites through the DSP-side installer.
pub struct SharcInstaller<L: LinkQueue> { link: L, owned: EntryLog }
```

Every firmware write a service makes goes through the installer, including table pointers and bounds (`Entry::Patch`), so `restore` returns the firmware to stock.

```rust
// runtime/core/lifecycle/src/manager.rs: the one lifecycle, generic over its seams
pub struct PackageManager<S: Store, P: Placer, L: Linker, I: Installer, H: ProviderHost> {
    graph: PackageGraph, ledger: ResourceLedger, live: LiveSet,
    store: S, placer: P, linker: L, installer: I, host: H,
}

impl<S: Store, P: Placer, L: Linker, I: Installer, H: ProviderHost> PackageManager<S, P, L, I, H> {
    pub fn boot(&mut self, selection: &Selection) -> BootReport;
    pub fn load(&mut self, id: PackageId) -> Result<(), Refusal>;
    pub fn unload(&mut self, id: PackageId) -> Result<(), Refusal>;
    pub fn reload(&mut self, id: PackageId) -> Result<(), Refusal>;   // a module or a service

    fn bring_up(&mut self, p: PackageId) -> Result<(), Refusal> {
        let at = self.placer.place(p)?;
        self.linker.link(p, at, &self.graph, &self.live)?;   // an import must resolve to a live service in p's needs
        let decl = self.host.start(p)?;                      // services only; checked against the header
        self.ledger.declare_all(p, &decl.resources)?;
        self.ledger.claim(p, &self.graph.wants_of(p))?;
        self.installer.install(p, &decl.entries)?;
        self.host.attach(p, &self.graph.services_of(p))?;    // one call: the host walks the records over all the services
        self.live.insert(p);
        Ok(())
    }
    // A failure at any step runs take_down for the steps already done.
    fn take_down(&mut self, p: PackageId) {
        for s in self.graph.services_of(p) { self.host.detach(s, p); }
        self.ledger.release(p);
        self.installer.restore(p).ok();                      // E_BUSY: the job retries next pass
        self.host.stop(p);
        self.linker.unbind(p);
        self.placer.free(p);
        self.live.remove(p);
    }
}
```

`ProviderHost` calls the parts of a service row. `FakeHost` records the calls, so a test asserts the order (detach before restore, restore before stop).

The link-time import list and the graph edges are the same data: the packer writes needs from the imports, and the linker refuses an import whose service is not in the package's needs. That removes the second dependency mechanism.

## 8. Lifecycle

### 8.1 States

```text
Absent -> Placed -> Linked -> Started -> Claimed -> Installed -> Activated -> Active
Active -> Detached -> Deactivated -> Released -> Restored -> Stopped -> Freed (Absent)
```

`Activated` makes the package public (a service publishes its exports and resident query entry; the tick and the record go live): it follows the install and precedes every attach, so nothing is visible before the package's entries are in firmware. `Deactivated` withdraws it before the entries are restored. A failure unwinds exactly the steps done. The DSP part of a package comes up over UI passes after `Installed`; a DSP failure takes down the closure of that package through the same path.

### 8.2 Boot

1. The platform calls `dkrt_boot` at the main-OS task entry (before the MainScreenView constructor; finding 158).
2. Read the selection; decide safe mode. In safe mode no card package loads and both installers stay disarmed; stock paths and the recovery UI run.
3. Read the header tables of the selected packages and of the services they need; build `PackageGraph`.
4. `fits` for all claims; refuse what does not fit (with the reason shown in Transfer and the menu).
5. `bring_up` in `bring_up_order`. Services and modules follow the same steps.

### 8.3 Run-time load, unload, reload

All in the UI task, queued as one job (`reload.rs` job steps CHECK, QUIESCE, UNLOAD, LOAD, DSP, DONE).

- **Load**: `bring_up_order(target)`: brings up any service it needs that is not live.
- **Unload**: `take_down_order(target)`: consumers first, then the target, then orphans. `can_stop` of every service in the closure is asked first.
- **Reload**: take down the closure, bring it up again (orphans excluded). Reloading a service reloads its consumers.
- **Refusals** (generic, in the core): safe mode, transport playing, upload open, card busy, a package in the closure has built menus (the menu lifetime rule; section 12), and each service's `can_stop`.

### 8.4 Calling contexts

| Context | What runs there |
| --- | --- |
| UI task | Lifecycle, `attach`/`detach`, `tick`, queries, settings changes |
| MIDI task | Protocol commands. Reads the module list through a snapshot the UI task publishes after each lifecycle step, never live tables |
| Interrupts, SHARC | Entry targets only. Read state that the UI task publishes; never call the core's lifecycle |

## 9. Entries into firmware and what stays resident

Finding 158: no firmware dispatcher can be reused, so every entry is a code patch or a flashed slot.

| Today | Entry after this plan | Owner after this plan |
| --- | --- | --- |
| `points/lfo` (12 ColdFire stubs) | Hooks installed at load | `services/lfo` |
| `points/machines`, `dynreg` (hooks, bounds, pointers, copied tables) | Hooks and patches at load; tables in arena buffers owned by the package | `services/machines`, `services/rows` |
| `points/params` | Row content written at load; the enlarged table stays one flashed reservation (110 absolute readers per device) | Reservation in `runtime/platform/rows`; claim policy in `services/rows` |
| `points/fxpages` | Already data plus service hooks | `services/fx` |
| `points/fx`, `dsp-voice`, `dynfx`, `runtime/platform/dyndsp` (SHARC) | Flashed numbered slots ("call slot N or run stock"), generated from port data, no service code; row capacity a platform reservation offered as resources | `runtime/platform/dsp-link` (slot catalogue); dispatch stays in `services/fx` and `services/machines` |
| `points/sample-pool` | DN2 boot path stays flashed | Transport in `runtime/platform/sample-transport`; policy in `services/samples` |
| `adapters/*` (USB, SD, card guard, +Drive) | Unchanged | `runtime/platform/*` |
| `fixes/introblank` | Unchanged | `runtime/platform/introblank` |
| `fixes/overdrive` | Deleted | |
| `proofs/*` | Test fixtures | The test project that uses each one |
| `adapters/peer-image` | Unchanged | `runtime/platform/peer-image` |

The platform stops naming services: `dsp-link` registers windows by number instead of naming `_dl_vrows`, `_dl_frows` and `_sp_tail`, `dyndsp` loses its `requires` on the points, and `platform.rs` gets the sample worker through the sample transport's interface.

A service needs a flash only for a new SHARC site that no slot covers. RC-D removes that case.

## 10. Tests

| Layer | Owns | Example |
| --- | --- | --- |
| Unit (host, most tests) | `PackageGraph`, `ResourceLedger`, `PackageManager` over fakes, each installer over a fake memory, each service over `FakeCore` | `unloading_last_consumer_unloads_unpinned_service`, `take_down_detaches_before_restore`, `claim_over_limit_is_refused` |
| Assembly (host, real packed files) | The seams: header tables to graph, import binding, part lookup, record routing, entry declarations against the port file. One fit and one refusal per seam | `ref_reload_rebinds_consumer_imports`, `part_with_newer_version_is_refused` |
| Device (DT2 and DN2) | Only what the firmware shows: entries back to stock after unload, audio and pages after a service reload | `service-reload.device.test.ts` (RC2), the existing tests of each moved service (RC3, RC4) |

```rust
#[test]
fn unloading_last_consumer_unloads_unpinned_service() {
    let g = graph![service("ref"), module("a", needs = "ref"), module("b", needs = "ref")];
    assert_eq!(g.take_down_order(id("a"), &live!["ref", "a", "b"]), steps!["a"]);
    assert_eq!(g.take_down_order(id("b"), &live!["ref", "b"]), steps!["b", "ref"]);
}

#[test]
fn take_down_detaches_before_restore() {
    let mut pm = manager_with_fakes(&[service("ref"), module("a", needs = "ref")]);
    pm.load(id("a")).unwrap();
    pm.unload(id("a")).unwrap();
    assert_eq!(pm.host().calls(), [Start("ref"), Attach("ref", "a"), Detach("ref", "a"), Stop("ref")]);
    assert!(pm.installer().log().restored_before(Stop("ref")));
}
```

**Reference fixtures.** One canonical fixture per contract feature (`tests/fixtures/modules`). RC1d extends the existing `local-ping` pair with what today's header table can express (finding: every header parser refuses an unknown tag, so a new tag needs a table version and a runtime minor; RC3 brings that version):

| Fixture | Exercises | Item |
| --- | --- | --- |
| `test/local-ping` | Service `local-ping`: one export, PROVIDES with its version | RC1d |
| `test/local-ping-user` | A consumer of the service (`min_version` 1.2.0) | RC1d |
| `test/local-ping-user-b` | A second consumer of the service: shared service, orphan unload | RC1d |
| `test/local-ping-old-user` | Needs a major version the provider does not have: the incompatible-need refusal | RC1d |
| the same fixtures | One resource `local-ping.tokens` (limit 2), one record kind owned by the service, attach/detach counters, a query, one ColdFire hook entry; a greedy consumer for the fit refusal | RC3 |

A newer minor version satisfying a need is a unit test of `from_tables`, because a second provider of one service cannot be packed beside the first (service files are named by service).

They replace `svc-test`, `svc-test-user` and `svc-echo` where coverage overlaps (RC3). Each deletion is mapped to the test that now covers it and reviewed before merge.

Development style: write the unit test first for each owner method; then the assembly case for the seam; device tests last and only for the rows above.

## 11. Size gate

Every item records, before and after:

- the stored container size against `container_max` for the `device` set of DT2 1.17, DN2 1.12 and Syntakt 1.42, and for `core/runtime` alone;
- the runtime object's code and data sizes, grouped by Rust module.

The tool is `patchkit size` (built first in RC1; section 14 has the baseline). "The runtime did not change" is shown with `patchkit objdiff` against the committed object, not with the text size: a change to the dependencies or files of a crate the runtime links (`dkrt-abi`, `dkrt-fit`) changes the crate hash in symbol names, relocations and rodata layout, so the committed objects are rebuilt and the image hash changes even when the code bytes do not (RC1d). An item that grows the core states why in its PR. Measured in RC2b-2: one lifecycle costs about 15-20 KB more than the old planner and loader paths it replaces, so the flashed runtime shrinks only when the lifecycle moves to the card (RC2s). The Syntakt fit has its own track (the 70 KB packing loss, finding 147).

## 12. Decisions

Taken (Em, 2026-11-22):

- `fixes/overdrive` is deleted.
- The selection may pin a service: a service path in the selection is a pin; the record gains no field (decided 2026-11-22).
- A `rows` service owns the claim policy for the reserved parameter, machine and page rows.
- The enlarged parameter table stays one flashed reservation, owned by the platform. It replaces today's copy in the `params` point and adds no bytes.
- Two installers behind one `Installer` interface: `ColdFireInstaller` in the core, `SharcInstaller` beside `dsp-link`.
- The DSP-side installer (RC-D) is deferred, and planned.
- One service ABI change per item, with all six services adapted in the same stack. No dual old and new path in the core.

Open:

- The menu lifetime rule (menus are never freed) blocks reload of a module with menus. `core/ui` needs a menu owner and a free path. Separate item after RC2.
- The interrupt level of vector 191 (LFO). If it is 7, masking does not keep it out during an install (RC4) [O].
- Whether `permit` (DT2 `0x400da514`) is read before the main-OS task entry (RC4) [O].
- `project.dks` has no consumer module: confirm it is pinned in every selection that uses projects (RC2).

## 13. Items

Each item is one PR or a small stack, lands green and merges before the next starts. Estimates are agent time.

| Item | What | Exit check | Size | Estimate, confidence |
| --- | --- | --- | --- | --- |
| **RC0 Plan and baseline** | This plan; size baseline and gate commands | Em's review | baseline | 0.5 day, high |
| **RC1 Contract and fixtures** | `patchkit size` (section 14); `Provider`, parts, `ProviderRow`, `Installer`, manifest schema (`[[service.resource]]`, `[[service.record]]`; entries keep the existing `[[hook]]` and `[[fill]]`) parsed and validated in patchkit, not packed; `PackageGraph` and `ResourceLedger` test-first, not wired; `PackageGraph::from_tables` over the packed `local-ping` fixtures | `core/runtime:rust-tests`, patchkit tests, fixture pack checks | no change in the image | 1-2 days, high |
| **RC1g Device test diet** | Inventory of every device test (what it proves, firmware-only or logic, lowest layer that sees it, minutes); a smoke set per device approved by Em, run only for changes to inputs every device test reads (runtime image, SDK, patchkit, platform), in place of every selected device test; a change local to one owner runs only that owner's device tests; from RC2 on, each item moves the device assertions of the area it touches to unit or assembly tests and deletes the redundant device tests (adversarial review, Em decides); Nx keys simplified once device tests are few. The gate target `gate-device-smoke` runs the 8 smoke tests on DT2 and DN2; AGENTS.md states the rule. | Inventory reviewed; smoke set approved | none | inventory 0.5 day, then per item |
| **RC2 One lifecycle** | `PackageManager` replaces the provider and module paths, `take_down`, `needs_hash` and `plan.rs` provider handling; replaces the loader's two inline version checks (loader/mod.rs, `[[service_import]]` and live plan) with `dkrt_abi::version::version_satisfies`; reload of services from the menu; services listed in MODULES; orphans; pins (decided 2026-11-22: no new field; a service path in the selection is a pin, sharing the selection's paths with modules); MIDI snapshot. Splits the device tests of ledger item RC2 (loading and lifecycle; 17 files, see [ledgers/device-test-inventory.md](ledgers/device-test-inventory.md)). | Unit and `core/runtime:test-assembly`; one device test per device: `core/runtime-tests:test-device--service-reload` | must shrink | 3-5 days, medium |
| **RC2s Resident core and system package** (design: [resident-core-and-system-package.md](resident-core-and-system-package.md); then RC2s-1 boundary in one binary, RC2s-2 package and stage 1, RC2s-3 menu) | What stays resident (reset installer, platform hooks, boot counter, safe mode and recovery screen, store and Transfer, a stage-1 loader) and what moves to a card system package (package manager, graph, ledger, the runtime's seams, planner, reload job, service registration, settings overlay, full loader, the menu app); the stage-1 format, the resident function table and its versioning, the recovery path when the system package is missing or broken, how apps load; measured sizes per part. Re-cuts RC2c-RC6 | Em approves the design | measured | 1 day design, medium |
| **RC-I Lifecycle instrumentation** (after RC2s) | A trace seam in the package manager (state changes, refusals with reasons, attach and restore, DSP phases, time per step), free when nobody listens (one flag check, rule 5); events through the existing log and span sink channels; the debug module subscribes when loaded or when profiling is on; dkprof and the Profile pane show a lifecycle timeline; folds in the consistent emit points of the instrumentation audit | unit tests over a fake sink; one device test with the debug module | small | 1-2 days, medium |
| **RC2t Test dedupe** (after RC2s) | Where one behaviour is asserted at several layers (lifecycle unit tests, runtime seam tests, assembly tests; the RC2b and RC4-lfo assembly refusal cases), keep the lowest owning test and one seam case per seam; each deletion through the adversarial review | test counts and runtimes before and after | none | 0.5 day |
| **RC3 Service contract v2** | Owner-object services; tagged parts; provider-local record kinds and resources; `Describe` and query replace both bridges; `svc_rows` fallback, `[records.kinds]` owners and domain capacity ids deleted; header table version 4 with the new schema packed (provider-qualified resources with aggregate and parent, provider-local record kinds, entries); `.dkm` record format version bump; the fixtures gain resources, records, a query, a hook and one settings field of each scope; the `Settings` part (6.6) with FX's route choice moved to it and the menu's FX route panel deleted; all 6 services and content modules repacked. Splits the device tests of ledger item RC3 (FX, services, settings; 16 files, see the ledger). The hook table allows the same hook name once per disjoint device set (packer, loader lookup, service check, `service!` macro), and the device-suffixed lfo hook names of RC4-lfo (`cf.lfo.hook.*_dt2`, `*_dn2`) return to plain names. Format proposal: [rc3-header-table-v4.md](rc3-header-table-v4.md). | Service unit tests, assembly, the device tests `test:plan` selects for the services | must shrink | 4-6 days, medium |
| **RC3m Module settings schema** | SDK builder calls for module settings fields, packed as records and rendered by the RC3 renderer; values keep the SDK get/put calls; `menu` stays supported | SDK header tests, assembly (packed fields reach the renderer), one menu device test per device | small | 1-2 days, medium |
| **RC4 Installers and ColdFire points** | `Installers` with both backends; `lfo` first (deletes `points/lfo`), then `machines`, `dynreg`, `params` content, `fxpages` into their services and `services/rows`. Splits the LFO, machine and row device tests (ledger item RC4). | Backend unit tests; the existing device tests of each service | the image shrinks | 3-5 days, medium (lfo 1 day, high) |
| **RC5 Remove image-modules and tidy runtime/core** | SHARC slot catalogue and drivers to `runtime/platform`; platform stops naming services; proofs to tests; `overdrive` deleted; the crates of `runtime/core` move to `runtime/core/crates/<name>` (the runtime crate from `src/rs` to `crates/dkrt`, assembly from `src/cf` to `asm/`); the runtime crate's remaining flat files grouped into concept folders. Splits the platform, storage, +Drive, upload and fault device tests (ledger item RC5). The remaining large resident files are split by concept (`storage/store_writer.rs` 1,577 lines, `io.rs`, `files.rs`, `settings.rs`, `boot.rs`). | Byte manifest for pure moves; named tests for the de-naming | neutral or smaller | 1-2 days, high |
| **RC6 Runtime size** (folded into RC2s) | The menu app and the lifecycle move to the card system package (RC2s). Transfer and recovery stay resident | Per moved part | Syntakt fits | sized after RC5 |
| **RC-D DSP-side installer** (deferred) | A resident DSP installer that patches sites at block tail; `SharcInstaller` v2; SHARC slots leave the image | Static design, emulator, one hardware test | the image shrinks | 2-4 days, low-medium |

Before RC2 and RC3 start: state payoff and confidence again with the RC1 results, and stop if they are weak.

### Status (for a restart)

Update this block whenever the state changes; keep it a current summary, not a log. Plan file: `/Users/em/src/digi/lanes/fx-route-policy/docs/plans/runtime-contract-and-lifecycle.md` (lane A worktree).

- **RESTART HERE (2026-11-23, evening; read this first after a context reset):**
  - **Lanes and branches (all local, nothing of RC2s pushed):** lane A `/Users/em/src/digi/lanes/fx-route-policy`: `rc/rc2s-1` (RC2s-0 + RC2s-1 complete, tip `5969fade2`) and `rc/rc2s-2c` (step c, tip with plan commits after `1a999c433`; plan file lives here). Lane `lfo-shapes`: `rc/rc2s-2` (join a `ff96a5535` + step b `3e1af5da5`, `c23f7d2f4` + objects; b fix round in progress). Lane `nx-test-keys`: RC2t stack `rc/rc2t-refusal` (`8be64e883`) → `rc/rc2t-store` (`4f1217f96`) → `rc/rc2t-settings` (`91edc8968`) → `rc/rc2t-load` (area 4 in progress), all based on rc/rc2s-1. Main is `0172a84a2` (#699-#708 merged).
  - **In flight:** RC2s-2 (b) DONE and reviewed on `rc/rc2s-2` (lfo-shapes, tip `21b40b294`: attach_package in boot::run after decide, core-only attaches nothing and does not count, saturating counter, package_written_with before the commit clears counter and LATE_FLOOR, RETRY 0x0b, one-shot flag consumed, crash-capture hang guard derived from its delays). Now: step (d) in lane A on `rc/rc2s-2c` rebased onto `rc/rc2s-2` (see Next). RC2t area 4 fix round done (`81c6650e2`, `cc3c4a6dc`, `f991ec2c5` on `rc/rc2t-load`); its device run in progress, then a delta review.
  - **Next (in order):** (1) combine `rc/rc2s-2` (after the b fix round's review) with `rc/rc2s-2c` into one branch. (2) RC2s-2 step (d): stage 1 loads `digikit/system.dksp` into `core.package` at the arena top (Placer over the arena; capacity reports it) and replaces `hooks::attach_package` in `init_once`; remove the `link-package` switch (keep the test-only attach for host tests); stage 1 runs `dkrt_abi::resident::check` before calling `dkpkg_entry` and logs the refusal reason, null-table check; `SAFE_CORE_ONLY` reason plus a cause field (crashes, missing, incompatible, damaged, unreadable) in abi.toml; an append-safety test for the new LinkRows group (1.0 package on a 1.1 table accepted, 1.1 package on a 1.0 core refused); a symbol-size listing to explain the 193 KB package vs the 112 KB image saving (duplicated SDK/abi/builtin code?); a relocation scan test (no absolute in-image address without a relocation entry); `patchkit size` for DT2, DN2, Syntakt (expect Syntakt to fit); boot-restart and safe-mode device checks. (3) step (e): card installation of system.dksp in tests/regression/runtime/card-kit.ts buildCard (also the folder branch) and card-cache.ts cardKey; device tests: extend safe-mode, a new core-only recovery test (package removed → core-only screen and status → Transfer upload → restart → normal). (4) RC2s-3: `ui.settings_rows` hook + shim.s calls it; the C menu into the package artifact; menu device tests; Syntakt size. (5) RC2t area 4 review and done. (6) RC2s milestone gate: `DIGI_GATE_BASE=origin/main mise run test:changed` first, then one device gate (smoke set + boot, safe-mode, menu, refusal, store, settings, lfo tests on DT2 and DN2, halves in parallel), post-landing reviewer on the combined diff, then ask Em to push/PR/merge the stack (RC2s-0/1/2/3 + RC2t) and do the one ABI bump.
  - **Key bug fixed: merged #711 (be80d4f21):** a device test's own files and setup are in its key again (Nx applies negations to the whole input list; subject excludes now carve around the test project; siblings named). The test-dir listing is a graph-build snapshot: a stray file added later only over-selects until rebuild. Its post-landing review found the parent test project's key holding nested test projects' files (over-selection); fixed in #712 (a75adc36a): every dir with a project.json below a test root is left out of the parent's key. #713 (a7482d1f8) drops #712's process-wide scan cache so a long-lived Nx daemon sees new nested projects.
  - **Device-test speed findings (profile 2026-11-23, raw timelines in the session scratchpad profile/TIMELINES.md):** with warm caches, firmware cold boots are nearly all device-test time (one cold boot ~20 s DT2, ~50 s DN2; a snapshot restore ~1 s); body waits are 20-200 ms polls and events (fine); warm prerequisites 21-25 s, cold ones add test-assembly ~130 s and the emulator-slot wait ~110 s. Agreed by Em: "device speed 2" PR, queued after the current device runs (one device run at a time): (1) safe-mode uses the snapshot (key it on initial buttons, or snapshot before the key press) and runs REC-held and REC-released from one boot-window snapshot (rerun ~46 s → ~2 s DT2, ~108 s → ~2 s DN2); (2) replace `bootInfoLoaded`'s 100 ms steps (tests/regression/runtime/card-kit.ts ~:346) with a state event. boot-restart keeps its real soft reset in the default tier. Follow-up (after the RC2s gate): an emulator-performance scout of the firmware cold-boot path (why ~50 s wall on DN2).
  - **Device speed 2** (`perf/safe-mode-snapshot` 02767965c, lane nx-test-keys, reviewed): the daemon accepts initial_buttons with any start (the pair key already hashes presses, order and card overlay), session sends start: auto. safe-mode warm run 71 s → 5 s DT2, 136 s → 5 s DN2 (cold 200/262 s incl. daemon rebuild), both pass; introblank-rec, bootscreen-safe and gate-smoke pass; merged as #714 (2be80ac11). PGO profiles for DT2 and DN2 are stale (retrain after the RC2s gate with the cold-boot scout). Snapshot-miss audit done (session scratchpad snapshot-audit/snapshot-misses.tsv): ~880 s DT2 / ~1630 s DN2 per gate recoverable by harness fixes (DT2 maybe 3x high), plus ~400/~900 s if in-test restarts could restore. **Device speed 3** (Em 2026-11-23) running on `perf/card-snapshot-keys` (lane nx-test-keys): step 0 checks derived card bytes repeat; then linkCard carries a content card.key, card-rig key hashes drive/folder contents, liveOptions always passes the shared snapshot store, FX seed cards get a content key; cold/warm timings on file-write-cut, plusdrive-write, transfer-live, one FX preset test. Later, own step: soft-reset boots restoring their own pair (daemon, medium risk). **Speed 3 merged as #721 (296aeda46):** A/B warm run 2, main vs branch: file-write-cut ~400/526 s -> 87/83 s (26 cold boots -> 0), plusdrive-write 451 -> 321 s, transfer-live 48/149 -> 39/107 s; about 15 min per gate (raw: out/runs/speed3-ab/). transfer-live in-test restarts (~15 s each) stay cold: the soft-reset restore item. Its post-landing review found cachedCard overwriting linkCard's read-only card.key (EACCES): fixed in #722 (3d06d44b9). Speed 3 result: fixes landed (5079cf97e, 59bbf8620, 904d7174c); warm timings lacked a baseline, so a clean A/B (main vs branch, one half at a time, cold boots vs restores counted) is running. Review: the FX seed-card key hashed Python imports with a regex (misses multi-line imports: stale-snapshot risk), mirror sessions claim an unused run dir, card.key not written atomically. **Decided by Em 2026-11-23:** drop fix 4 (the Python-hashed seed-card key) instead of repairing it; fix the other two findings; merge fixes 1-3. **New item, Python out of device-test paths (Em 2026-11-23):** tests and harness use TS (Rust for build tooling), Python only for RE/analysis; **steps 2, 3, 5 merged as #715 (1bbb94982)**: frame grab via daemon RPC + TS PNG (OLED layout owner workbench-core/oled-frame.ts, golden from the Python oracle), PCM compare in TS, no-DSP daemon as Nx cargo target `digi-control:daemon-nodsp` (no-DSP halves keyed on its hash), emud_key/cargo lists aligned. Scouted and decided by Em: settings seeding is already TS (project-kit.ts); next side-lane PR after speed 3 = steps 2 frame grab (daemon frame RPC via control-client, 1-2 h), 3 cold daemon build (`native_emu --build-only` → verify_build daemons / Nx daemons target, 2-3 h), 5 hook_ab compare (TS or patchkit, 3-4 h); step 6, the FX analyzers (`pk_digikit_fx*` profile and render-shots, ~8 FX device tests incl. the seed card, 12-20 h, high risk) folds into RC4 (which rewrites those FX tests anyway; the seed card gets a TS content key then); last, step 4 ready inputs (check whether on the test path) and step 7 delete py-imports.mjs and the 284 `.py` record `sources` entries. The Python smoke matrix (pk_harness, gate-smoke) stays. Emulator cold-boot scout after the RC2s gate.
  - **RC2t DONE (2026-11-23):** all four areas moved down and reviewed: refusal (`rc/rc2t-refusal` 8be64e883), store (`rc/rc2t-store` 4f1217f96), settings (`rc/rc2t-settings` 91edc8968), module-load and commit (`rc/rc2t-load` 81c6650e2, cc3c4a6dc, f991ec2c5; one stacked chain); fixture and commit device halves pass on DT2 and DN2 (commit run uncached after the key bug). Joins the RC2s milestone gate.
  - **Open follow-ups:** other devices' port files are still inputs of a device half (merge and narrow keys); the record `dsp` field (DIGI_EMU_DSP budget) is not a key input; the test-source guard does not look inside nested tests/ dirs; cfg(test) modules with other names over-select; stale PGO profiles; dkpkg_entry returns null without a reason (fixed in d).
- **Merged on main (`b348fd19b`):** #692-#697 (RC1, RC1g, RC2a, RC2b), #699 fixture pack targets, #702 live sessions start on a card with a short stable period (`stable_blocks` 1500; opt-outs `stableBlocks: 0`, `blankCard: true`), #703 RC4-lfo (lfo hooks installed at load, `points/lfo` deleted), #704 three FX device tests merged into fx-contract, #700 Rust test sources out of selection and build keys (one definition `config/test-source-patterns.json`, guard `workspace:test-source`). The stack #702-#704 passed one device gate (smoke 16 halves, lfo files, fx-contract, fx-routes-panel, card-safety; 41 min, halves in parallel).
- **Working rules (Em):** each step updates ARCHITECTURE.md, keeps one owning test per behaviour at the lowest layer, runs the static checks and `test:plan`; a reviewer sub-agent after every step, fix round and PR (adversarial when tests are deleted), and a post-landing reviewer on the combined diff after each chunk merges; a step is committed after its review findings are fixed; Em reviews per milestone and decides open questions; pushes, PRs and merges need Em's OK; pass or fail only from test results. Device tests once per milestone plus a quick device check per step.
- **Speed-ups (Em):** stacked device gates for queued branches, with the affected host targets (`mise run test:changed` from the stack base) run first; DT2 and DN2 halves in parallel; behaviour-neutral steps proven by the boot-effects snapshot and `patchkit objdiff`; a scout before a worker whose brief rests on an unverified assumption; `dk:dev` for device iteration; at most three lanes, 2 builds at a time.
- **Load discipline (2026-11-23, revised with Em):** emulators always run through the Nx targets or `tools/devtools/emu-slot.mjs` (never bare): emu-slot admits machine-wide by core budget and idle cores across all worktrees, so no manual "one device run" rule. Cold cargo builds: at most two at once (the load-70 run came from parallel builds plus emulators). Lanes are limited by merge conflicts and review bandwidth, not by the machine; moving tests down the pyramid lowers the emulator load further. Known bug to fix: two Nx device invocations at once collide on `patchkit:device-images` (`patchkit.tmp`).
- **RESTART HERE (latest, 2026-11-23 ~23:00):**
  - Running after the RC3 merge (2026-11-24): E2 rebase + loader-level refusal test + lfo/machines device + smoke/pins (lane nx-test-keys); E1 rebased onto main (e1/fx-routing 07fcbc227, backup e1/fx-routing-pre-rebase; checks green); step 3 menu route-panel deletion DONE c5e4404a9 (menu -169 lines; review: host-dir ids renumbered -> fix round restores them as tombstones + pinned-id test; fx-routes-panel, fx-routes-persist and fx-routes-ui.ts are broken until step 5, which must rewrite all three; fx Query op deletion + porting the_fx_query_is_private_to_its_provider to local-ping moved to step 5) on e1/fx-routing (lane gate-select) and step 4 built on e1/describe (d57964486 4504258f1 61dfd6f4f; review: decision-2 guard off in rigsetup, MODULES layout change unversioned (old firmware misparsed), Describe reads vrows/fx route unlocked across fields, put_sections drops silently: fix round done 18e76dd73 42b5c1e1f b1c687703: setup guard default on, caps bit 21 MODULE_SECTIONS with decoder gates, published Shared views for Describe, over-limit sections refused; reviewed) (lane lfo-shapes). E1 integration running in gate-select: merge e1/describe into e1/fx-routing, rebase onto main (E2 0.12.4), remove the DT2 literal in machines records.rs test, rows::reset republish; then step 5 (fx-routing device test; rewrite fx-routes-panel/persist/fx-routes-ui.ts; delete fx Query op and port its privacy assembly test to local-ping), step 6 docs, E1 gate, phase review, merge running in parallel (files split: step 3 does not touch handlers.rs/module_cmds/hooks/rt.rs/decoders); RC5a first slice DONE on rc5a/drivers (lane rc3-b; 7 modules incl. usb-bulk/usb-bulk-audio, WinUSB was already merged as #583; all image hashes identical on DT2/DN2/Syntakt; byte-manifest tool fixed; device tests do not replay because their paths moved; review clean; gate (moved modules' device tests + device-smoke), PR and merge running; follow-up: usb-fast project.json has no area tag (widens every gate)): sdhc-large, card-guard, peer-image, plusdrive-write, introblank moved to runtime/platform with byte-identical images (usb-bulk and usb-bulk-audio wait for the WinUSB branch). Next when load allows: shot-dn2-audio bisect. Follow-up: compiler warnings now on main (unused imports, unneeded unsafe in svc-rt/contract/services) after E1 lands.
  - Gap found 2026-11-24: nothing installs digikit/system.dksp on a real device (no app code references it; the RC2s design says the workbench offers "install the system package" in one action on core-only). A device flashed with current firmware boots core-only until the package is uploaded by hand. Em: another branch does it (flash flow uploads the package; core-only offers install). Not in this plan's lanes; do not flash hardware before it lands.
  - RC4-0 built (rc4/patch-entries 7ff39922f..1b01befbd: HookContext fakes; [[patch]] entries, kind-3 sites, dk_service_declare_patch appended, install all-or-nothing, mask only for compare/writes/flush, reverse restore; fixtures local-patch(-user); package +6 KB; provider-tests dn2 pass); reviewed; fix round 3b7770bdb cb1bb1d25 (fixture on the dead bound cf.filter.site.test_bound, E_RANGE for wide values, local-patch-user a thin wrapper, break proofs confirmed) and fc7f017e5 (Em approved: generated ports/bindings files excluded from device-literals; hand-written files stay counted). RC4-0 DONE on rc4/patch-entries; lands with the RC4 stack. E1 step 5 DONE (7302d0900 36e382d72 f3e1a43e4 e68ba8e14: fx-routing device test dt2+dn2, persist via the row, route query deleted, privacy test on local-ping; screenshots out/runs/fx-routing/{dt2,dn2}; reviewed, non-blocking items batched). E1 cleanup done (3f29f85e0 docs fixed against code; e3a7a7f8a full names like MODULES with shared ui_text.h padding, popup does not scroll so names over 19 chars cut in the middle, choice-window class check, ledger). E1 phase review: no blocking; fix round running (rebase onto main; MINOR bump to 0.13.0 for the removed public header/stub; pick_route owner check; BUSY toast when a dialog is open; stale FX ROUTES text). Then E1 gate (needs disk >= 55 GB: Em to thin snapshots) and merge. Machines+dynreg unit on rc4/machines (lane lfo-shapes): slice 1 done (2b30de3f0 87633ec18 d74144177: list/rank tables built in start, 4 list patches, rank hook, DN2 frametype hook, stop rebuilds; D7 fallback: view capture hook + 1 word stay resident; DT2 -80 B, DN2 -48 B, package +5.5 KB); slice 2 done 7898bb256 (native pages served by machines.dks, native-page.c deleted from the point, machines_info v5; DT2 point 28.5 -> 3.4 KB, DT2 headroom +25 KB; machines.dks 94 KB); slice 3 done (e67a71724 1c8498158 a99f11d85: dynreg in, points/machines and points/dynreg deleted, registries/dispatch in core/rows, DSP selector in dyndsp, view capture in ui (debt: machine-view.s is machine-specific code in a platform module, D7 fallback), generic loader rule for plain hook names, page table 8 types, machines.dks 84 KB, Python tests ported); unit review: no blocking; fix round running (O_NAME offset from rows_info, loader overflow test, exact decode count, new device literals trimmed) (dynreg, delete points, remaining Python tests). Open fact for the gate: a live load after the first list call may find the list already cached.
  - Speed-up (Em asked, 2026-11-24): RC4-3+RC4-4 become one unit "machines point and dynreg into machines.dks" (stacked on rc4/patch-entries once RC4-0's core is committed); RC4-2+RC4-6 one unit "fxpages into fx + FX analyzers to TS" (stacked on the integrated E1 branch); RC4 lands as one stack with one device gate and one phase review; RC5a-3 (proofs to fixtures, overdrive deleted) started now on rc5a/proofs (lane rc3-b); SHARC/sample-pool moves wait for RC4 (dyndsp). Reviews per unit and phase review per milestone stay. Estimate ~1.5-2 days.
  - Main breakage found 2026-11-24: digi-control:rust-tests fails 2 tests on main (runtime_patch.rs:555, ui_session.rs:48: DT2 emulator set 16 modules vs 17 expected), likely from the RC5a driver slice moving modules; fix waits for Em OK to merge (outside the standing OK). E1 integrated at 574faf822 (runtime 0.12.5; step 5 running).
  - Merged 2026-11-24: RC5a-3 proofs to fixtures + overdrive deleted (PR #737, 07e7d6c96); digi-control tests assert behaviour not a module count (PR #735, 7912c8413). RC5a sample-pool move MERGED (PR #738, 3b05715f9; runtime/platform/sample-pool, id core/sample-pool, dkrt_pool.h in its src/; images identical; patchkit svccheck now also reads adapter slots under runtime/platform). The Syntakt pool work (other session) can start on main. Running: E1 step 5; RC4-0 fix round; RC4 machines+dynreg.
  - **RC5a driver slice MERGED** (2026-11-24): PR #734, merge 2c1ff4271 (sdhc-large, card-guard, peer-image, plusdrive-write, usb-bulk, usb-bulk-audio, introblank now in runtime/platform; images identical; 33 device tasks green twice). usb-fast area: no fix needed (on main a usb-fast source change already selects narrowly; the RC5a slice went wide only because it edited usb-fast's project.json itself). Rest of RC5a after RC4 (SHARC catalogue, sample-pool, proofs to fixtures, overdrive delete, de-naming rule, docs).
  - **E2 MERGED** (2026-11-24): PR #733, merge 9351ccaf8 (lfo plain hook names; one name per disjoint device set; HOOKS mask = runtime-id bit; runtime 0.12.4 refuses 0.11 files; device literals -186). RC4-0 (context fakes first, then patch entries) started on rc4/patch-entries from main in lane nx-test-keys.
  - **RC3 MERGED** (2026-11-24): PR #728, merge e5f7cf1e2 (rc/rc3 at 632547796 = de1abf137 tree). Follow-ups: stale boot info right after a restart (runtime per-boot counter or restart helper clears the boot magic); shot-dn2-audio DN2 level drop on main; lfo-shape-output flake (diagnostics in place); owner-guard follow-ups. Next: rebase E2 (e2/lfo-hook-names) and E1 (e1/fx-routing) onto main; RC4 units rebase too; start RC5a drivers group? (no: RC5a after RC4, as one unit).
  - **RC2s MERGED** (2026-11-24): PR #726, merge 0c15dd03d (rc/rc2s-gate 789a31f01; with RC2t and the gate fixes). Next: rebase rc/rc3 onto main.
  - E1 step 2 (e1/fx-routing c49d3980b) review found: success toast on a queued-then-refused reload (playing), picks lost when fx is busy, DSP refusal untested, save after queue, +6.1 KB. Fix round running. Decided (Em, 2026-11-24): option A, a new generic core import "reload this loaded module when possible" that marks the module pending in the existing settings_reload queue regardless of dk_settings_open (service-owned settings about a module, like fx/route/<id>, then apply now or on stop like module-owned ones); toast `<NAME>: <ROUTE> ON STOP` when deferred (one constant; no second toast when it applies; a job-done event can come later). E1 step 2 DONE on e1/fx-routing (c49d3980b, 7bba03b4f, 0ac7ec0b5 dkc_reload_when_possible, 746b95f6b job serial in DkrtLive + PENDING toast, 907a7b1d9 + d94a9765b re-pick via the runtime queue, a515d90ab re-mark-after-drop test; break proof verified: only that test fails without the retry reset); every round reviewed. SVC_ABI changes on this branch (new import, DkrtLive +3 words).
  - Lean mode (Em, 2026-11-24, token budget to Friday): one review per unit and one phase review per milestone; docs-only, comment-only and test-wording fixes get no separate review (I check each commit's file list; any code change is reviewed); non-blocking findings go to a batched list below, fixed in one cleanup commit per milestone and checked by the phase review before merge; at most two fix rounds per issue, then non-blocking edge cases become follow-ups (blocking findings always fixed; fall back to the last known-good version rather than ship a guess); side investigations parked (shot-dn2-audio bisect, lfo flake, compiler-warning cleanup); plan commits at each merge, decision and long wait. Batched non-blocking findings: RC4 unit review: check slice 2 lowered the patchkit test floor in every_instruction_the_framework_places_decodes from 100 to 30 (justified by less placed code?). RC4 phase review: check the test_bound fixture site evidence (DT2 0x40052d40, DN2 0x4004db8a). E1 phase review: e1/docs 9a8333ef0 was written from the design, not checked against the code: verify each doc claim (cherry-pick into e1/fx-routing after step 5). E1 cleanup commit: correct docs/plans/ledgers/device-test-inventory.md:23 (sendonly leg dropped; host tests own the send-only choice logic); choice-window.ts checks the top view's class and reports read errors instead of a 10 s timeout; the FX ROUTING name cut (Em to choose: as designed / trim trailing punctuation / cut in the middle).
  - Test pyramid in every brief and review (Em, 2026-11-24): each assertion at the lowest layer that can see it (unit tests over fakes, then assembly tests for seams); device tests only for firmware facts and the record names the fact; when a fake is missing (e.g. the reload queue in FakeCore, hook calling contexts), add the fake instead of a device test; reviewers flag any assertion that sits higher than it needs to.
  - Em (2026-11-24): do the ENTIRE plan, as fast as safely possible. Overlap milestones where files do not collide. Started early on rc/rc3: RC4-0a hook calling contexts DONE (out/runs/rc4-design/hook-contexts.md: no interrupt hook enters the Owner, so the guard cannot drop an LFO tick or machine type; machines key/turn and shortcuts key hooks enter it from the UI task only; modelling the contexts in the fakes stays RC4-0's first task), RC4-1 rows reservation DONE and reviewed (rc4/rows-reservation up to 6a4f4d54b: fix rounds ced38431a, 4adb770b7, 6a4f4d54b: block sizes in devices/*.toml [rows], counts derived by patchkit, platform text neutral except admission cap names and fxpages_info (goes in RC4-2), schema in device-data.md, bytes unchanged, literals baseline not raised; rebase onto main after RC3 merges). Was: built (lane lfo-shapes, rc4/rows-reservation 0f165bb4a..cd41b445d: params -> core/rows in runtime/platform/rows, 42 rows as 3 counted entries, rows_info + 4 cap words, images differ only by rows_info +172 B, 110 sites match, Python params test replaced by tests/rows.rs; dynreg equiv dt2+dn2 pass; review running), RC4-3a native-page C->Rust port DONE (rc4/native-page cc3a26c94 + 24206618f: shared native-page-layout.h with C _Static_asserts and a Rust test that parses it; read order as C; PARAM past H refused before any write (C indexed out of bounds); dots and mask golden hashes; two duplicated Python cases deleted, frame case kept; reviewed; not wired: RC4-3 wires it and sets descriptor[0..1]). RC4-0 patch entries after E2 merges (role.rs/hook table); RC4-2 fxpages and RC4-6 analyzers after E1 merges; RC5a as ONE mechanical unit (~4-6 h: moves + references, proof = byte-identical images, one review) after RC4.
  - **Standing OK (Em, 2026-11-24):** push, PR and merge each remaining milestone of this plan (RC3, E2, E1, RC4 and later) without asking once its device gate is green and its independent reviews have no open findings. Reviews (Em, 2026-11-24): an independent reviewer after every step and every fix round, AND one post-landing review of the whole phase diff (milestone branch against main) before its merge; all findings fixed and re-reviewed before the merge. Still ask for: a test deletion a reviewer objects to, a PCM or golden pin change, a sound change, a new ABI decision. RC4 decisions: Em wants to discuss some before accepting. RC5/RC6 design pass (architect, read-only) running; brief to be saved as out/runs/rc5-rc6-design/briefs.md.
  - Also running (2026-11-24 late): RC3t audit (read-only scout: classify the device-test assertions of samples, lfo, project, shortcuts, machines as FACT or LOGIC); E1 step 2 fx routing logic on e1/fx-routing (gate-select; from rc/rc3 ca8116ffb + E1 step 1 cherry-picked; host tests only); E2 fix round done (e2/lfo-hook-names b580902b9: runtime minor 0.12, a 0.11 file refused with E_CONTRACT; duplicate hook per device refused E_FORMAT; manifest overlap test; devdata in tests; lfo dn2 device pass); quick review clean (a 0.x minor may break the file format per sdk.toml); E2 rebases onto main after the RC3 merge (picks up the sdkgen test fix from RC3-8) and adds then one loader-level test that loads a 0.11 file through load_provider (the image.rs test covers only the header parser). Status table refreshed 2026-11-24.
  - RC3 gate selection (Em, 2026-11-24): option (c) minus most fx tests: services, reloads, loading, every content module that loads through a service, settings, project, debug, capacity, commit, input, gate-smoke/pins/device-smoke, conformance; NOT the storage/boot/USB set (bootscreen, introblank, plusdrive-write, file-write, sdhc, usb-bulk(-audio), usb-fast, upload*, card-guard, card-safety, store-format, crash-capture, addrmap, memaudit, log-names, safe-mode, core-only, boot-restart, platform-contract) and of the fx group only fx-send and reload-fx. RC3-8 (595613156) reviewed clean; fix round ca8116ffb (row-name vs PROVIDES test, docs rewritten, .gitignore reverted; test:plan still 165, forced by Cargo.lock). Gate run 1 (2026-11-24, ~106 tasks, 71 min) NOT green: most failures were the 50 GB disk guard (49.7 GB free); real-looking: digikit/shot 4 halves (module state -19, not loaded), core/dynreg roundtrip--dt2 (0 of 2 modules loaded), native-page-proof dt2+dn2 (not listed), lfo-shape-output--dt2 (incomplete summaries). Passed: gate-smoke, gate-pins, gate-device-smoke, conformance, fx-send, capacity, machines, settings. Deleted patched-image cache entries older than 2 days (out/runs/.cache/patched 33 -> 8.9 GB); free space still 54 GB until local snapshots are thinned (Em). Triage: native-page-proof test setup fixed (ed91b3af9, machines.dks now installed; pass dt2+dn2); dynreg roundtrip test used the wrong store path (916e58b6f; pass dt2+dn2); lfo-shape-output flaky (failed twice, passed unchanged: fix to wait on an event, per the flaky-test rule); **shot open:** -19 = E_CONTEXT on samples exports (status/add/clear) called from the MIDI task while the UI task is inside the samples owner: the Owner guard refuses a cross-task call that ran concurrently before RC3 (the aliasing the guard exists to stop). Not yet proven with the refusal counter. Proven on the host (E_CONTEXT, refused()==1). Inventory: the only cross-task writes are the samples pool exports (add returns the index at once, clear leaves a hole at once, status must see them); project dk_project_status is a cross-task read. So queued writes would change results: implemented instead as a generic irq-masked shared cell in svc-rt holding only the samples pool table (short bounded sections, immediate results, read-your-writes), the Owner guard for everything else; dk_project_status from a published copy (worker on rc/rc3-xtask in lane rc3-b). Built: rc/rc3-xtask 5d623db1e 3fddbfd6a (Shared<T> in dkrt-abi, POOL_TABLE static, requests applied at tick start, DK_STATUS copy); -19 gone; shot 6/7 halves, samples-live, samples-store-live, project-tests pass. shot-dn2-audio--dn2: PRE-EXISTING on main (origin/main d4db5d95d, rc/rc3 and rc/rc3-xtask give identical levels: beforeA 1e-17, beforeB 0.0222, afterA 0.0224, afterB ~1e-7 against the 0.05 floor; shape right, absolute DN2 level about half): not an RC3 regression; does not block RC3 (Em agreed 2026-11-24); own item: bisect main for the DN2 level drop, compare WAVs against an older main; the finding goes to Em before any threshold or level change. Facts: shot stock gain 0.4045 since c15a5246f (2026-11-02); the test and its 0.05 floor since 2e30a83fa (2026-11-10), after the gain; the test comment predicts ~0.031 per tone after the gain, so beforeB ~0.062; main measures 0.022 (~0.36x): a real drop between 2026-11-10 and now, not a too-high floor. Suspects: DN2 voice/stereo path, the emulator DSP core or audio capture, PCM summing helpers. Bisect needs device runs on older main commits (each needs its own image build). main's core/runtime:test-assembly fails a boot_effects snapshot after ~12 merges from other sessions since RC2s: rc/rc3 must rebase onto newest main before the phase review and fix it on the way; flaky dkrt-abi test a_kinds_array_that_leaves_the_package... (address-dependent, ~50%: fix). Review of the two commits running. Original decision (Em): cross-task exports in the contract: reads from a published copy the UI task updates (never refused, never wait), writes queued and run on the UI task after its current call; first list every export modules call from another task (samples, machines, fx). Disk freed (195 GB after Em thinned snapshots); rerun of the 27 disk-blocked targets: all pass (23 real, 4 valid cache replays). Gate now green except shot (cross-task fix on rc/rc3-xtask) and the flaky lfo-shape-output: cause unknown (2/28 DT2; boot already waits for the UI pass = FW_READY; kit_ptr constant, so the stale-pointer guess is disproved); the count-based main-loop wait is removed and the test now records firmware diagnostics on failure (MIDI rx, track/channel, Sound word history) so the next failure names the cause; tracked as a known flake until then. Status 2026-11-24 late: cross-task fix done and reviewed (rc/rc3-xtask 5d623db1e 3fddbfd6a 15dec0564; shot 6/7 halves + samples + project pass); lfo diagnostics 7abf86f7a (flake tracked); RC3 integration running in nx-test-keys (backup rc/rc3-pre-integrate; cherry-pick xtask, failed-load release check, post-gate commit, rebase onto newest main incl. main's broken boot_effects snapshot, host checks, shot/samples/project device + smoke/pins/device-smoke). Integration DONE: rc/rc3 a1c1fc630 on newest origin/main (backup rc/rc3-pre-integrate); xtask cherry-picked; .gitignore exception restored and verified; docs fixed; failed-load release path checked (no gap); main's snapshot break was 7568f18c4 (runtime 0.11.4 without regenerated snapshots; only the version arg changed); host green; device: shot 6 halves, samples, project, gate-smoke/pins/device-smoke (84 tasks) pass. Phase review: both halves no blocking findings; fix round running on rc/rc3: confirm every post-init load refusal undoes Owner::start (fail_started) with a test; test and document E_BUSY from retire_jobs in fail; stale Service:: references (~15 comments/docs); owner-pattern reasons (lfo/fx statics) and machines rstate into the owner with an isolation test; unload.rs doc comment; profiling.md/hot-reload.md current-state text. Fix round b9f6303f8 (real bug: activate refusal left the Owner live; now fail_started, test) and 1be40157f (machines static kept, reason: mach_owner read on the MODULES task; E1 step 4 moves it into a Shared cell). Final smoke on 1be40157f: 83/84; boot-restart--dn2 failed once, passed twice on reruns: race in the shared wait bootInfoLoaded (result 0 is also 'not started'); fix to wait on boot-load completion running. Then merge (standing OK). Earlier plan: post-gate small commit (.gitignore exception, stale doc lines, lfo test path), merge rc/rc3-xtask, shot rerun, phase review of rc/rc3 vs main, merge (standing OK). quick review of ca8116ffb: one real finding (confirmed with git check-ignore: new files under services/samples/src/samples/ are ignored by the root `samples/` rule) plus stale doc lines (runtime-and-services.md:894 ServiceRow; ARCHITECTURE.md R10 `Service<C>`; runtime-and-services.md:710 vs :212 contradiction). Fix after the gate in one commit: restore `!services/samples/src/samples/` (do not anchor the root rule: other samples/ dirs may hold user audio), fix the three doc lines and the lfo.device.test.ts:16 assembly-test path; no test input changes. After the gate: post-landing review, PR, Em's merge OK.
  - RC3 integrated (2026-11-24 night): rc/rc3 rebased onto main at 872f283c9 (backup rc/rc3-pre-rebase 1b777fecd), with the Owner guard (fbf3ad099..39354fd37 via 3184e4b0f) and machines on the guard (e273b1dd9); host green. Running: RC3-8 delete the old path on rc/rc3 (nx-test-keys; also registry.rs comment, docs naming, rerere forget for generated files); E2 lfo plain hook names on e2/lfo-hook-names from 872f283c9 (lfo-shapes; rebase onto rc/rc3 after RC3-8); E1 step 1 reviewed (e1/ui-owners 39914d6ca): no blocking findings; unload with an open dialog is safe (strings copied, callbacks in core/ui); fix round dd646d614 reviewed clean (ui_owner_name host test, 32-byte name gives no row, comments). E1 step 1 DONE on e1/ui-owners (from main); steps 2-6 start after RC3 merges (rebase e1/ui-owners onto main then). **Decided (Em, 2026-11-24): (a) accept for E1; the SETTINGS rebuild anchor is a follow-up item.** Follow-up item (after E1): SETTINGS list rebuild trigger in the UI SDK (anchor for the rebuild function on DT2 1.17 / DN2 1.12; cache the menu `this` with a lifetime proof), so a live-loaded service shows its row at once and an unloaded one disappears; ~3-4 h. Was open: the stock SETTINGS list rebuilds only at menu construction and on a Project change; the SDK cannot trigger it without a new firmware anchor for the rebuild function (DT2 1.16 FUN_400a59a0 / DN2 1.11 0x4009fa7c, resolve on 1.17/1.12) plus caching the menu `this` with a lifetime proof (~3-4 h). Without it, a live-loaded fx shows FX ROUTING after the next project change, and an unloaded fx leaves an inert row until then. Recommend: accept for E1 (fx loads at boot in normal use; the inert row does nothing when pressed), rebuild anchor as a follow-up. Then the RC3 gate (device targets once) and PR.
  - RC3 all six ported (2026-11-24 night): machines on rc/rc3 (moves 638b2bfb8 55537b9b0 3d8f01bf5 objdiff-identical; rename params->rows 241d4be74; port 6d053335d; objects 1b777fecd; +3,414 B text; break proofs seen; host green; no device runs). Machines review: no blocking findings; callback orders verified (samples 100, machines 200, fx 300, lfo 400, shortcuts 500, project 600 in each module.toml = the old name fallback; patchkit dkm.rs packs callback_order); literals baseline net -1. Follow-up for RC3-8: docs that still say dkrt-svc-params (extension-model.md:928 describes current naming). Running: integration in nx-test-keys: backup rc/rc3-pre-rebase, cherry-pick rc/rc3-owner-guard, guard notes for machines, rebase onto main with rerere. Then RC3-8 delete (also fix the dkrt_svc_params comment in abi/registry.rs), RC3 gate (device targets once), PR.
  - Running in parallel (2026-11-24 night): machines port on rc/rc3 (nx-test-keys; no device runs); Owner guard DONE (rc/rc3-owner-guard 39354fd37; final review: no blocking findings; merges onto rc/rc3 after machines: rebuild every *.dko.json and boot snapshot, shortcuts parts drop Reentry, machines tests use the shared stub path). Follow-ups (small): services reach runtime/core/test-support/stubs by #[path] (a shared module would be cleaner); a dangling comment in samples/tests/dsp.rs; check core_imports.rs for unused dkc_irq_mask/restore stubs; trial rebase DONE (lfo-shapes, local rc/rc3-trial-rebase d1e7d931f from rc/rc3 241d4be74 onto main 0c15dd03d; conflicts: card-safety + project.json via rerere, store_dump.rs formatted side, settings-cards keeps main's core-only checks; generated files regenerated; host checks green; rerere recorded, so the real rebase after machines replays them); E1 step 1 UI SDK owners (gate-select, branch e1/ui-owners from main); RC4 design pass (architect, out/runs/rc4-design/rc4-briefs.md). E2 starts after the real rc/rc3 rebase onto main (avoids a second rebase).
  - Speed rule from here (Em asked why so slow, 2026-11-24): RC3 steps run host tests, the contract suite, objdiff and service-check only; device targets run once, at the RC3 gate (fx ran its 11 targets twice, ~2.5 h). No more workflow scripts: plain lane-workers.
  - RC3 status (2026-11-24, evening): rc/rc3 (lane nx-test-keys) holds shortcuts, samples (868f728ff; its later fixes 8ed1b2751 come via rc/rc3-owner-guard), project, lfo (3a8ad1ab0), fx (be9122c13 + c95e38d6d; all 11 fx device targets pass). The workflow is finished with; machines (RC3-7) runs as a plain lane-worker on rc/rc3 directly; then merge rc/rc3-owner-guard (fix round running), RC3-8 delete, RC3 gate. RC2s waits for Em's merge OK.
  - RC3 status (2026-11-24, later): project (a4381cab9) and lfo (296da6249) reviewed clean; integration onto rc/rc3 + machines running (task wranlst91, same run id; integrate had died on a login timeout). fx: clean (ed1fcbe39 fixes reviewed, a774f928b test strengthened with break proof); evidence in out/runs/rc3-workflow/fx-evidence.md; integrate onto rc/rc3 after the running integration. E1 scout done: reload re-reads fx/route/<id> and service init may add a SETTINGS row (both yes, static); fx-routes-persist drives the old panel, so E1 step 5 rewrites it; results in E1-design.md "Scout results". samples: five of six findings fixed (8ed1b2751); **decided (Em, 2026-11-24): (b) fix once in svc-rt Owner/service!; worker on rc/rc3-owner-guard in lane rc3-b (moves samples and project onto it).** First round (282e9c1d7..85bb13a2c): Owner::run busy guard, Reentry part with Owner::post, samples moved. Review: busy test-and-set not atomic (no irq mask); interrupt hooks refused (dropped keys); project io_step and samples peak-window job still cross-task aliasing; pool completions one pass late (not neutral); generic guard copies (+2.4-2.8 KB per service); no real-table wiring test. Fix round running: irq-masked busy and queue, interrupt hooks post, per-job cell with phase-word handoff (Idle/Posted/Running/Done), dkpool_tick before Owner::run, non-generic guard, contract wiring case. RC2s gate final: rc/rc2s-gate tip 789a31f01 (148 commits on current origin/main; CLEAR keeps the package 38a7883b3, full-store fallback, cut tests and repack skip c55922332, UPLOAD sub-codes 0xb5-0xb9 in storage/upload_codes.rs 789a31f01); all reviews clean; upload-faults DT2 real run green. Waiting for Em's push/PR/merge OK. Mock path in dkupload stays a copy (no_std owner crate; commented). Was open: the tick re-entry aliasing (pool callbacks reach the owner while Ticker::tick holds &mut Samples; project has the same pattern in io_step). Options: (a) per-service event queue in the dks glue; (b) fix once in svc-rt Owner/service! so part calls run under busy and re-entrant events are queued (recommended: one fix for every service, removes a real miscompile risk); (c) keep the documented alias. Delete (RC3-8) waits for fx and samples.
  - RC3 workflow status (2026-11-24): samples reviewed and integrated onto rc/rc3 (868f728ff); lfo fix round done (b3c9f1d3f; its objects-check/service-check/snapshot test run only on rc/rc3); fx and project fix rounds blocked again on lane checkout (fix prompt lacked the switch permission): prompt fixed, resume again with the same run id and args. RC2s gate: rebase resolutions and fix commits reviewed clean; upload-faults now asserts the package survives each fault (e1ebc8545, break proof seen, default tier green). **Decided (Em, 2026-11-24): (a) CLEAR keeps digikit/system.dksp; worker running on rc/rc2s-gate.** Was: the full-tier upload-clear-cut test fails: CLEAR wipes the whole store including digikit/system.dksp, so the next boot is core-only and the test waits for the normal UI. Options: (a) CLEAR keeps digikit/system.dksp (recommended: clearing modules should not remove the system package; removing the package stays an explicit act); (b) keep CLEAR wiping everything and make the test expect core-only then re-upload. Then Em's push/PR/merge OK.
  - RC3 ports done (2026-11-24): fx rc/rc3-fx (9fdacb930 port; all 11 fx device targets pass), samples rc/rc3-samples (4a9a6a873), project rc/rc3-project (49ffe4915, Project<H: Host>), lfo rc/rc3-lfo (b907f30de...d098689e4); all device runs pass. The script read "Nothing blocks" as blocked; fixed (isBlocked) and resumed as task wuqj5w9ou (same run id): reviews, integrate, machines, then delete.
  - RC2s gate result (2026-11-24): rc/rc2s-gate tip 3f6fbf409 (142 commits on main), host green, device subset passes except core/digikit-menu apply-live (unloaded module stays ACTIVE) and reload-menus (DKRT_MENU_OBJS 8 vs 1), DT2+DN2: cause: api.rs in_range used 64-bit arithmetic, wrong on the device for an address below module 0 (the package now sits in DKRT_PKG below the arena), so menu objects counted as module 0's; fixed in 953356cad (compare in usize), both tests and menu/core-only pass DT2+DN2; 8872f3a64 makes in_range take u32 with a host unit test (break proof seen: the top-of-space case fails without wrapping_sub); static checks pass (16 ok); post-landing review of the gate's conflict resolutions running; then Em's push/PR/merge OK (gate tip rc/rc2s-gate 8872f3a64). Sizes fit (Syntakt 1,970,848/2,096,640). Machine load hit 60-83 from a concurrent Codex gate (PR 725, sharc_gen release build).
  - Running: (1) the **RC2s gate** in lane lfo-shapes on `rc/rc2s-gate` (from rc/rc2s-3 tip af52b00a3: rebase onto origin/main with rerere, RC2t commits cherry-picked as in trial/rc2t-stack, test:changed, narrow device set `C:boot C:loading C:storage C:fault` + menu tests + capacity + core-only/safe-mode/card-safety + gate-device-smoke + gate-smoke + gate-pins, patchkit size). Next: post-landing review, then ask Em to push/PR/merge (the one ABI bump; resident table now major 2.3). (2) the **RC3 workflow** run wf_faacc736-404 (task wgicggj4s), script `/Users/em/src/digi/digitakt2/out/runs/rc3-workflow/rc3-services.js`, lanes: gate-select (fx then samples), rc3-b (project then lfo), integration + machines + delete in nx-test-keys on `rc/rc3` (tip 5d06538da: contract path 4c99e9cd7, template 13dac9f37). To resume after a stop: Workflow({scriptPath, resumeFromRunId: "wf_faacc736-404", args}) with the same args (templateDone, chains, machinesMove, maxRounds 3, decisions 1-6 from rc3-briefs.md "Decisions during the ports"). Deletion runs only when all six services are ported. RC3 branches sit on the trial-rebased RC2s stack: rebase rc/rc3 onto main after the RC2s merge (rerere), then the RC3 gate (named subset; sdk.toml touched) and PR.
  - Lane A (fx-route-policy, rc/rc2s-2c) holds this plan: commit plan edits by file name only.
  - Waiting on Em: merge OKs as they come. E1 is fully decided (1 hot reload, 2 host-side debug check, 3 drop the INFO ROUTE line).
  - After RC3: E1 (layered model; decisions 1-2 done), E2 (lfo suffixes), project-manager module v1, per-device arena size, then RC4 and later items. Parked: soft-reset snapshot restore, emulator cold-boot scout + PGO retrain, firmwareTable registry cleanup, patchkit:device-images parallel collision, a DT2 expansion headroom watch (27.9 KB after the package block).
- **Speed-ups (Em, 2026-11-23, after a slow day):** (1) withdrawn by Em: implementation workers stay on Sonnet (core-worker added in #718 and removed in #720; the model-pinning hook is unchanged); (2) reviewers may run `git grep` (flag allowlist) and `pnpm nx:pilot show target|project ... --check` and search with the Grep tool: merged as #718 (44694dc36), which also hardens the guard (abbreviated forbidden options and unquoted shell expansion refused) (#720 removed the core-worker agent again: workers stay on Sonnet); (3) RC3 runs as a workflow (worker -> reviewer -> fix -> re-review per step, stopping only when clean or a decision is needed; Em opted in); (4) side work is frozen until RC2s merges, except finishing device speed 3.
- **RC2s-2 (e) DONE and reviewed (2026-11-23):** rc/rc2s-2c through 6ef655887 (f2ed44c5f + fixes 2308143ac, fa46dda30, 2241f9727, 24e52818d, 27035490c, eda5ca6dc, 6ef655887): system.dksp on every test card (one owner, hash in cardKey); listings expect the package (withoutSystemPackage deleted); core-only recovery device test (record required, two core-only boots, upload and RETRY clear, MODULES refused E_PROTO); CardRig.restart({coreOnly}) waits on the new epoch; cards the runtime cannot use (blank, foreign, torn, too small, overlap) boot core-only and assert their cause (missing; unreadable for a bad store) and unchanged bytes; CAPACITY is package-only. Next: RC2s-3 fix round review, then the gate.
- **In parallel (2026-11-23):** area-based gate selection running in a new Node-only lane `gate-select` (branch infra/area-gate-selection, from main); E1 design draft -> out/runs/e1-design/E1-design.md; **decided by Em: layered model** (the draft's Settings part with UI field kinds in the provider contract is rejected): the provider contract stays generic (lifecycle + Records, Dsp, Tick, Query, Describe; no UI concepts); settings storage is the settings store (data, not UI); UI is the UI SDK + menu: fx registers its "FX ROUTING" row via the public dk_ui_settings_row and shows its own popup; Query/Describe replace dkrt_fx and dk_machines_module_info; a generic settings-page helper is a UI SDK item for RC3m. Revised design in out/runs/e1-design/E1-design.md (~17 h: includes a generic fix so services can own a SETTINGS row and an owned dialog slot). **Decided by Em 2026-11-23:** (1) a route pick saves fx/route/<id> and hot-reloads the effect's module (the existing live reload job): no restart, no confirm, no new import (a short scout first confirms the reload re-applies the records and reads the saved route); (2) dk_debug_setup: the device accepts any profile machine type and the host checks "loaded" from the MODULES reply, so the runtime names no service; (3) the INFO page's ROUTE line is dropped (the FX ROUTING page shows every route). RC3 workflow script drafted at out/runs/rc3-workflow/rc3-services.js (template -> four parallel services -> integrate -> machines -> delete; worker/reviewer/fix loop up to 3 rounds per unit; stops on anything needing Em; the gate and PR stay with the orchestrator).
- **RC2s COMPLETE (2026-11-23), gate running:** rc/rc2s-3 tip af52b00a3 holds the whole stack, including the package block (521a512f8, 5ef502986, b721cf29b + af1a5ad25 resident table major 2 for the PackageState field, af52b00a3). Gate on `rc/rc2s-gate` (lane lfo-shapes): rebase onto main (rerere), RC2t cherry-picked on top, test:changed, the narrow named device set, gate-smoke, gate-pins, patchkit size; then a post-landing review and Em's merge OK (the one ABI bump).
- **RC2s-3 finish (2026-11-23):** rc/rc2s-3 rebased onto (e) (tip 57d049fcc); Python smoke cards carry system.dksp; the two DIGIKIT smoke cells restored (menu frames re-pinned); health proof via host-dir ids; gate-smoke and gate-pins pass. Investigated (2cef1a7ea): the MEMORY page "CPU" row is the ColdFire module ARENA fill, not processor load: the package block (image + relocation table + bss, at the arena top) takes 249,664 of 524,288 B (47%), so modules have about half the arena they had (the golden is deterministic and kept). No load-time regression (project load 380 ms after ready with and without; cold boot 8.25 s with vs 10.11 s without). Fixed waits replaced by emulated-time frame waits. Arena scout (out/runs/arena-scout/arena.md): the arena is the static DKRT_ARENA (ARENA_BYTES 512 KiB, a build constant shared by all devices); the moved runtime text freed ~184 KB of expansion RAM that nothing uses; the reloc table already overlaps the bss. **Decided by Em (2026-11-23): A + D** before the RC2s gate: the package gets its own resident block (~320 KiB, PACKAGE_BYTES, patchkit refuses a larger body), modules keep the full 512 KiB arena; the MEMORY page shows module use only. Done on rc/rc2s-3 (521a512f8, 5ef502986): DKRT_PKG, PACKAGE_BYTES 327,680 in abi.toml, PackagePlacer, alloc_top removed, patchkit and stage 1 refuse an oversize body, capacity kind PACKAGE (17), DKPKG_PLACED word; MEMORY row shows arena use only (CPU 0%, golden re-pinned); device runs DT2+DN2 pass; review running. **DT2 expansion headroom after the block is 27,900 B** (package has ~78 KB room in its block): measure any new resident code on DT2; revisit the block size (288 KiB would leave ~60 KB) at E1. **Follow-up (later item):** arena size per device from device data (DT2 ~1.4 MB region is the tight one; DN2 ~24.8 MB, Syntakt ~3.2 MB could give modules far more).
- **RC3 pure-move splits DONE (objdiff identical):** machines `rc/rc3-machines-move` (01bc4862a, 63abfbcb8 naming, 39d6f8000 literals back to the pre-split total), fx `rc/rc3-fx-move` (66f50ea73, 56c56f530 symbols.rs/aligned16.rs + stale refs), project `rc/rc3-project-move` (fd6192be2; engine/mod.rs still holds ~390 lines of code: fix in the project port). The ports build on these branches.
- **RC3-2 shortcuts template DONE and reviewed (2026-11-23):** rc/rc3 cffba28f5 (contract path: Owner<T> in .bss, built and dropped in place, one transition flag; start stack 8004 -> 56 B), 8c5a0975f (shortcuts: owner + Provider/Ticker, records.rs, builder.rs, README with the pattern and steps), ec68928c1 (snapshots), a070fd6d4 (layercheck: services may dev-depend on dkrt-svc-rt, Em OK). Device: shortcuts and provider tests DN2 pass. **RC3 workflow first run (wf_faacc736-404) stopped on decisions:** fx, samples, project, lfo ported on rc/rc3-{fx,samples,project,lfo} (device runs pass except fx, whose run was killed); Em decided 1-7 (rc3-briefs.md "Decisions during the ports"): contract-path fix done and reviewed (rc/rc3: 4c99e9cd7 contract path, 13dac9f37 template README, 79d60b481, a1630ac38, 5d06538da objects); workflow resumed with the decisions; fx and project resumes refused to switch lanes the second service had taken, and the script would have run the old-path deletion with two services unported: stopped, fixed (a chain owns its lane; deletion waits until every service is ported) and resumed again (wgicggj4s, same run id) (script now applies decisions, rebases, finishes device proof, reviews; stops if nothing is clean). Earlier: **RC3 workflow running** (wf_faacc736-404, out/runs/rc3-workflow/rc3-services.js): chains gate-select (fx with its move commit, then samples) and rc3-b (project with its move commit, then lfo), then integrate, machines (with its move commit), delete the old path, in nx-test-keys; worker -> reviewer -> fix up to 3 rounds per unit; stops on anything for Em; the RC3 gate and PR stay with the orchestrator and Em.
- **RC3-1 DONE and reviewed (2026-11-23)** on `rc/rc3` (lane nx-test-keys, base trial/rc2t-stack): 1126bb373 (svc-rt split, pure move), d2c60b98f (service-check parts form), 52037284a (contract path: part tables v1, Owner<T>, one row table of both kinds, local-ping ported), a2b8b5dd3 (kinds bounds check, part version 0 refused, stateless fixture only for local-ping, detach only attached providers, fini after a failed commit), afa14786d (fini-on-failure only for providers), 22d63e448 (a failed start retires the file's worker jobs and polls before the block is freed: a use-after-free that is pre-existing on main; shared retire_jobs/drop_registrations). Rebase onto main after the RC2s merge (rerere), then the RC3 workflow (out/runs/rc3-workflow/rc3-services.js).
- **Area-based gate selection merged as #723 (e8d7e2271)**: areas from owners.toml/services/port users/device files/record sources; a path with no area that any device or conformance task reads (Nx affected) makes the gate wide; boot.rs 175 -> 42 halves; `-- --all-affected` keeps the old behaviour. #724 (294f8c1ab): the gate passes on an unchanged tree (was exit 2); gate tests trimmed 33 -> 9 safety-rule cases (Em: keep only tests that protect real behaviour). The use-after-free fix (22d63e448) lands with RC3 (recommended to Em, not yet confirmed: rare trigger, no hardware yet, does not apply cleanly to RC2s). RC2s-3 finish: rebase onto (e), Python smoke cards get system.dksp, the two DT2 failures re-run, the two menu smoke cells restored against the package (the only on-device render check of ABOUT/MEMORY/MODULES).
- **RC3-1 head start (Em, 2026-11-23):** running in lane nx-test-keys on `rc/rc3` from `trial/rc2t-stack` (the trial-rebased RC2s stack), per rc3-briefs.md RC3-1 (D1-D6, D8); rebased onto main after the RC2s merge (rerere enabled). The service ports RC3-2..RC3-7 run as a workflow after the merge.
- **Follow-up after RC3 (Em, 2026-11-23): the `digikit/project-manager` tool module** (planned in [digikit-project.md](digikit-project.md), not built yet): UI only, through the public UI SDK (a SETTINGS row via dk_ui_settings_row and its own page) and the project service's exports `dk_project_current`/`dk_project_status`; v1 shows the current project and its status, later a list of `projects/*.dkp` and a load through the stock load; it never writes `.dkp` files. Needs the RC3-5 project port; not E1 (modules can already own SETTINGS rows). It is the first content module that is the UI for a service, so it checks the service/module split end to end. Split recap: content modules (what the user installs) declare records; one service per firmware integration point checks, applies and detaches them and owns the shared state; the runtime routes records and names no service (E1 removes the last two bridges, E2 the lfo device suffixes).
- **First infra item after RC2s (Em, 2026-11-23): area-based device selection as the merge-gate default.** Caching stays artifact-keyed (a runtime change means no device result replays), but selection for the merge gate stops being "every test whose key changed": changed paths -> the owner's unit and assembly tests (test:changed, as today) + the device tests of the changed areas (paths -> record area tags) + one fixed smoke set (gate-device-smoke, cross-service integration); the rest runs in the full tier on request or periodically. tools/nx and the gate commands, a few hours. RC2s's own gate uses the narrow named set by hand: C:boot C:loading C:storage C:fault + menu tests + gate-device-smoke + gate-smoke + gate-pins (~55-60 files, ~1 h cold).
- **Gate prep (2026-11-23):** trial rebase of the stack onto current main in lane nx-test-keys on `trial/rc2s-stack` (from rc/rc2s-2c) and `trial/rc2t-stack` (rc/rc2t-load on top), with `git rerere` enabled repo-wide. DONE: `trial/rc2s-stack` (e60d63c2d, 100 commits on main) + `trial/rc2t-stack` (e080d7fe1), host-green (test:changed, core/runtime:rust-tests; build core/runtime:package before card-disk.test.ts). Conflicts recorded: generated .dko.json (take main, rebuild with `mise run module:build`), spans_tests.rs, TESTING.md, device-tests.mjs, card-kit.test.ts, safe_mode tests (main moved them to safe_mode/tests.rs), store-format, host_io.rs/lib.rs, settings-cards/assert-load/commit trims. Gate preview: test:plan 218 tasks (39 test-device projects, 7 conformance, 24 dsp-conformance, 17 test-dsp, stock, gate-smoke, gate-card, gate-pins); named subset `C:boot C:loading C:storage C:fault C:state C:diagnostics C:types S:machines S:lfo S:samples S:shortcuts` = 77 files / 237 halves, est. 1-2 h cold; name gate-smoke and gate-pins explicitly. Real rebase: include rc/* commits after the trial, rerun module:build. Tooling follow-ups (frozen): test:subset says gate-smoke/pins not affected while test:plan selects them; test:subset ignores tags with --base.
- **RC2s-3 (a)+(b) done** on rc/rc2s-3 (128c127ad hook+shim, 220dc6baa menu as a package part via ExportFns, 415946bf4 menu unit tests, cc7cf92a4 device tests; image -9 KB DT2/DN2, -19 KB Syntakt; screenshot checked); review found ui-demo broken (it used the internal image-app slot): ported to the public dk_ui_settings_row in the fix round, plus a core-only absence assertion, append offset test, RE tools to the host directory, unrun device tests. Earlier note:
- **RC2s-3 running (2026-11-23)** in lane lfo-shapes, branch `rc/rc2s-3` from the rc/rc2s-2c tip (rebased onto (e)'s fixes later): (a) `ui.settings_rows` hook + shim, (b) C menu in the package. Test split agreed with Em, "the menu as a mechanism, not its items": unit tests on the host with a fake table (structure from data: one row per module, settings rows from the hook, status from the table; selection kept; empty/null/safe data), assembly (package contains the menu and its imports resolve; shim slot points into the package; no package -> stock default), at most 2-3 device tests (normal boot shows and opens DIGIKIT; core-only has none; events/menu state, not pixels); existing menu device tests moved down where a lower layer sees them; one screenshot.
- **RC2s-2 (e) verified after the crash:** f2ed44c5f plus fixes a3ab73f85 (registry device in the host test), the safe-mode coreCause commit, 70b4ad30a (uploads:true for the core-only test), ae714cefb (assert-load and the package file); core-only, safe-mode, boot-restart DT2+DN2 and core/runtime-fixture-tests pass; review running.
- **First-pass checklist (Em, 2026-11-23), in every worker brief; the worker checks it before handing back, the reviewer still reviews every step and fix round:** (1) every new or moved test has been seen to fail: by writing it first (TDD), or, for code that already exists, by temporarily breaking the code (report each break); (2) no device literals, devices from the registry or capabilities, the device-literals baseline only goes down; (3) tests drive the real entry points (`boot::run`, the real reload `Job`, production initial values), fakes only for hardware, no hand-copied production sequences; (4) objdiff and size: every differing function explained, size before and after; (5) after any move, search the tree for the old path and update docs, tables and comments; (6) for each rule one accept and one refuse case plus the design's edge cases; (7) a change to build inputs runs that build (`verify_build daemons`, patchkit), and `DIGI_GATE_BASE=<base> mise run test:changed` before a merge; (8) globals in tests go through one owner with a guard that restores on unwind (TestArena, scoped `with_*`). Fix rounds address every finding at once; the delta review is full when fixes touch production logic, focused when they touch only tests or docs.
- **Design checklist (Em), in every worker and reviewer brief:** separation of concerns (device facts only from device data behind capabilities); DRY (one definition; other copies derived or checked by a test); owner objects with private state and lifecycle; files named after the noun they own, methods after the verb; no utils/helpers files; language conventions.
- **Decisions:** pins are service paths in the selection; a module's record follows its selection index; lfo hooks carry `_dt2`/`_dn2` until RC3 (RC3 removes them and lowers the device-literals baseline); RC2s design approved (normal; safe = system package and menu, no modules; core-only fallback; DSP watch resident; package at the top of the arena); RC3 header table v4 decisions taken; RC2s-1 adds the typed address seam (`DevAddr`), RC3 moves the services' raw reads behind it; RC2t moves tests down assertion by assertion per area (bulk deletion list refuted); RC-K device and conformance test keys hold only the artifacts they load.
- **Active now (2026-11-23, later):**
  - RC2s-1 complete at `5969fade2` (S7c versioned resident table: header {magic, major, minor, size} plus one pointer per group, each group with its size in bytes; `dkrt_abi::resident::check` refuses and logs, never panics; `PackageState` view with the arena words opaque; append-safety and per-group parity tests; all steps reviewed).
  - RC2s-2: (a) join on `rc/rc2s-2` (`ff96a5535`) done; (b) counter rules and `level::decide` in boot (`3e1af5da5`, `c23f7d2f4`; RETRY, package-write clear) reviewed, fix round running (core-only installs no package hooks and stops counting; the package-write clear moves to a level-owned hook called before the commit; one-shot flag consumed; rename/InsertMany/RETRY tests; full-tier safe-mode and crash-capture runs); (c) the package as its own artifact on `rc/rc2s-2c` (`9fe4635ae`..`1a999c433`): a second object of the runtime crate (`[system_package]`, `--features package-image`) packed to `dist/syspkg/runtime/system.dksp` (192,856 B, resident table 1.1 with a new LinkRows group for 45 optional dk_*/dl_* symbols), entry `dkpkg_entry`; a temporary `link-package` switch keeps it linked until (d). With the switch off: resident text 260,756 → 76,168 B; stored image DT2 1,493,552 and DN2 1,898,976 (−108 KB vs main), Syntakt 2,048,448 (fits container_max 2,096,640 with 48 KB spare). Review running. Then (d) stage 1 loads system.dksp at the arena top (`core.package`), the switch goes, `dkpkg_entry` refusals get a logged reason, SAFE_CORE_ONLY with its cause field; (e) card installation and device tests (core-only recovery).
  - **RC2s-2 (d) DONE (2026-11-23):** reviewed after four fix rounds (rc/rc2s-2c tip 711e4e4e5): stage 1 loads system.dksp at the arena top; host directory (option C) with owner per id and a ready word; boot counted before start_package; start failure -> core-only CORE_INCOMPATIBLE; no core-only boot clears the counter (only a system.dksp write or RETRY); DkrtBootInfo 256 B (dsp_wait at 72 became core_cause); pk_hostdir.py for the RE scripts. **(e) committed** as f2ed44c5f (system.dksp on every test card, core-only recovery device test) but UNVERIFIED: the Mac crashed 2026-11-23 ~13:30 before its checks and device runs reported; next: a fresh agent runs its checks and device tests, then a review. The #715 fix-forward merged as #716 (8d35ebdc9: every key kind of no-DSP halves on daemon-nodsp.sha256; one noDspDaemon resolver; hasDsp via @digi/devices). Follow-up: test-support `firmwareTable` (inputs.ts) parses devices/*.toml itself and hard-codes device/version keys: move to the registry. Speed 3: fix round first (drop fix 4, run-dir claim, atomic card.key), then the A/B on the final code (the first A/B was lost). The reboot cleared /private/tmp: the profile timelines and snapshot-audit table are gone (summaries above). Restart gently: two agents at a time, after load < 20. Then RC2s-3, then the milestone gate (rebase the stack onto current main first: #711-#714 and speed 3 land in between).
  - **Decided by Em 2026-11-23 (host-visible package statics, option C):** the about 16 `#[no_mangle]` statics tools read by name (`DKRT_PROVIDERS`, `DKRT_CTXS`, `DKRT_TICKS`, `DKRT_DSP`, ...) stay package-owned. The core keeps one resident host directory (`[address; N]`, indexed by a stable append-only id in abi.toml, versioned like the resident table); stage 1 clears it before starting the package, the package fills it at entry, tools read one resident symbol and follow the address; an empty entry means no package (core-only). Tools (harness `planSymbol` users, `dkaddrmap` in the daemon, `patchkit size` groups) look up by id through one helper per language. Rejected: A (core owns package state: boundary leak), B (per-build package symbol map: version mismatch risk).
  - **(d) review findings, fixed in one round with option C:** a crash or hang in `dkpkg_entry` is not counted (count the boot before `start_package`); a start failure after a good load leaves Normal with no package (core-only incompatible, cause set); the package block stays allocated in a core-only boot (abandon it); `DkrtBootInfo` grew 256 → 260 B (keep 256 or size-checked copy); no host test of the real `RealBootEnv::load_package`/`start_package` order.
  - RC2s-2 (d) done on `rc/rc2s-2c` (host-green; static set, verify_build daemons, objects-check green): stage 1 loads `digikit/system.dksp` into an `ArenaPlacer` block at the arena top (`arena::alloc_top`, relocated in place, bss cleared, caches flushed), `accept_table` (`resident::check`) before `dkpkg_entry`, `link-package` removed, `SAFE_CORE_ONLY` + `DkrtBootInfo.core_cause`. `patchkit size` (stored container, limit 2,096,640): DT2 1,561,952 (main 1,640,800), DN2 1,973,664 (main 2,052,480), Syntakt 1,988,384 (main 2,153,872, fits with 108,256 spare); patchkit Syntakt tests pass. Package file 192,856 B = image 177,256 (text 154,650 + data 22,606) + about 15.6 KB relocation table; resident non-bss 278,414 -> 130,326 B. Duplicated code about 17 KB (sha256 7.8 KB, strings, core::fmt/str/slice, compiler_builtins). Device: safe-mode DT2/DN2 pass; boot-restart passes the load, results and voice-row asserts on both and then fails reading `DKRT_PROVIDERS` (a package static: host tools find it by plan symbol; open: where host-visible package statics live, step e).
  - RC2s-3 scouted (about 1 day of planner time, less at the measured pace): `ui.settings_rows` hook with a null default and the UI shim (runtime/platform/ui/src/shim.s) calling it instead of the link-time `dk_app_settings_rows`; the C menu (runtime/apps/digikit-menu/src/menu.c) compiled into the package artifact (step c must link a C object), its remaining `dkrt_*` calls through table entries; menu device tests and core-only recovery on DT2/DN2. Size: the Syntakt image is now 2,164,416 B stored vs 2,096,640 (~67.8 KB over); the menu alone (19 KB stored) does not fit it; moving package code out in step (c) must; re-measure each step. DN2 headroom ~39.7 KB.
  - RC2t (moves down) on `nx-test-keys`: area 1 refusal (`8be64e883`), area 2 card-safety and store-format (`ff0111864`, `4f1217f96`), area 3 settings (`rc/rc2t-settings` tip `91edc8968`) done and adversarially reviewed; area 4 module-load and commit running on `rc/rc2t-load`. Each move: lower test first with a break-it proof; device tests keep only firmware and real-card facts.
- **Decided by Em (2026-11-23, later):** core-only by crashes needs no stored hash: a core-only boot does not clear the boot counter (it runs no package code), so every boot stays core-only while the counter is at or above CORE_ONLY_AFTER; writing `digikit/system.dksp` through the resident store clears it, and a RETRY command clears it without an upload; re-uploading the same broken package gives one more bounded round (4 boots). The resident store and transport stay usable in core-only (host sees status and boot info, can list, upload or remove the package); the device shows the safe-screen reason frame, then stock firmware without the DIGIKIT menu. No selection-record format change. (Replaces "until the package hash changes".) Also decided (Em, 2026-11-23): RETRY is transport command 0x0b (fixture reservation narrowed to 0x0c-0x0f in sdk/sdk.toml; documented in docs/design/digikit-upload.md); core-only reports a proper `SAFE_CORE_ONLY` reason plus a cause field (crashes, missing, incompatible, damaged, unreadable) in abi.toml, shipped in the one RC2s ABI bump (implemented in RC2s-2 step d).
- **Decided by Em (2026-11-23):** (1) service ABI word: S3's type-only edit of ABI-hashed files accepted inside RC2s; one deliberate ABI bump when RC2s merges; later steps avoid ABI files without reason. (2) Boot wiring rules: a safe boot caused by the counter counts itself, key/flag safe boots do not; a safe boot clears the counter only after the stable period; core-only by crashes lasts until the package hash changes (Transfer upload); the safe key cannot override core-only by crashes; header errors: bad magic/format → incompatible, bad hash → damaged, both core-only without a crash count; package file `digikit/system.dksp`; an unreadable card gives core-only for that boot, no crash count, retried next boot (`PackageStatus::Unreadable`). (3) RC2t starts right after S7b's review, beside the RC2s-2 join: refusal codes → assembly/unit; card-safety and store-format → store and fake-platform tests; settings copies/cards → settings.rs units; module-load and commit → the snapshot; each move writes the lower test first, shows it fails when the behaviour breaks, then removes the device assertion, adversarial review. (4) Design checklist gains: a behaviour is tested at the lowest layer that sees it (unit with fakes for logic, assembly for a seam with one fit and one refusal, device only for firmware or hardware facts); reviewers flag device tests that check logic and repeated assertions.
- **Merged since:** #705 fix-forward (daemon key, stale patchkit tests), #706 RC-K test keys from artifacts, #707 key gaps (pack sidecars, device/port data, patched-dsp-startup sources), #708 reload-menus waits and three `dsp` records. Follow-ups: other devices' port files are still inputs of a device half; the record `dsp` field (emulator budget) is not a key input.
- **Next:** RC2s-1 S1 (`DevAddr`) in lane A and S4 (loader split) in lane `nx-test-keys`, then S2, S3, S5-S7, S8 in its own lane; RC2s-2 host parts A-D in a third lane (A `level.rs`, B package header, C `stage1.rs`, D patchkit `syspkg`), joined after S7; then RC2s-3 and one RC2s milestone device gate. Host-only infra when a lane is free: RC-K, then the device-test speed PR (`fault-trace-dt2` timing, `reload-menus` drained taps, four `dsp` records; needs device runs). Target: about 3-4 days to the RC2s gate.
- **Known failures on main (`6458690f8`):** the Syntakt container-overflow patchkit tests (`card_guard`, `repack`; wait on RC2s). #705 fixed the daemon key (#700 made patchkit compile in `config/test-source-patterns.json`) and three patchkit tests #703 left stale. Lesson: a change to build inputs runs the build itself (`verify_build daemons`) in its proof.
- **Open follow-ups:** the test-source guard does not look inside nested `tests/` dirs; `#[cfg(test)]` modules with other names (`test_lock.rs`, `host_io.rs`) still over-select; stale PGO profiles (warning); the check that fails on a `dependsOn` naming a missing target.
- **Size:** runtime text after #697 about 252,900 (+41 KB), accepted until RC2s moves the lifecycle to the card; the Syntakt fit waits for RC2s (finding 159). `patchkit size` compiles device data in: measure a branch with a binary built from it.

### Progress

Status: `todo`, `active`, `review`, `done`. Each item and step ends the same way:

1. The worker updates docs/ARCHITECTURE.md (and its inventories) for what the step changes. Device tests run once per milestone, not per step: a milestone (RC2s-0 to RC2s-3; RC2c to RC2e; RC3 and RC3m; the rest of RC4; RC5) is a stack of reviewed commits that merges together after one device gate (the smoke set when a shared input changed, plus the device tests of the firmware paths it changed). Each step adds one quick device check of about 5-10 minutes (one `boot-restart` run on DN2, or `dk:dev` with one module). Small independent PRs keep their own narrow device proof. Where possible a step is either a byte-identical move (proved with `patchkit objdiff`; the image hash and so the device-test keys stay the same, and Nx replays device results from cache) or a behaviour change (proved by the boot-effects snapshot and, for firmware paths only, device tests). Each behaviour has one owning test at the lowest layer that sees it; an assembly test proves that the real built files reach the logic (one case that fits and one refusal per seam), not every refusal code. The worker runs the static checks (`pnpm nx:pilot run-many -t lint,fmt-check,rust-fmt,typecheck,python-checks`), leaves its changes uncommitted and marks the row `review`.
2. The worker runs `mise run test:plan` with `DIGI_GATE_BASE` at the start of the phase and states whether the selection matches what the change can reach; a selection that is wider is fixed in the inputs and edges, not run. An independent reviewer sub-agent reviews the diff and the selection; it flags a test that repeats an assertion a lower layer already owns, and lost coverage only where no lower layer covers it (ranked findings with `file:line` and a failure scenario; boundaries, separation of concerns and device specifics behind capabilities included). Findings are fixed or answered.
3. Em reviews the phase or deliverable. Only then is it committed and the row set to `done` with the commit.

| Item or step | Status | Commits, PR |
| --- | --- | --- |
| RC0 Plan and baseline | done | `57b861aaa` (finding 158), `3d6a6bc49` (plan, baseline); approved by Em 2026-11-22 |
| RC1 Contract and fixtures | done, merged in PR #692 (`82e5f39ee`) | lane `fx-route-policy`, `dd211d711`..`a4d2ecfcb` |
| RC1a `patchkit size`: stored container per device, runtime with its `requires`, drop-one per module, runtime groups, compare with a saved baseline | done | `dd211d711` |
| RC1b crate `dkrt-lifecycle` (`runtime/core/lifecycle`): `PackageGraph` and `ResourceLedger`, test-first, pure, not a runtime dependency yet | done | `65bb121db` |
| RC1c contract types: `Provider`, parts, `ProviderRow`, `PartRef` (a new `dkrt-abi` file outside `SVC_ABI_FILES`); `Installer`, `Entry` (in `dkrt-lifecycle`) | done | `4b48e0de9` |
| RC1f rename `dkrt-packages` to `dkrt-lifecycle` (`runtime/core/lifecycle`): the crate holds the lifecycle logic, RC2's `PackageManager` included | done | `1066f6351` |
| RC1d `PackageGraph::from_tables` over the existing header table (NEEDS, PROVIDES; shared `dkneeds` parser); `[[service.resource]]` and `[[service.record]]` parsed and validated in patchkit, not packed (packing is RC3; entries keep `[[hook]]` and `[[fill]]`); the `local-ping` fixtures extended (second consumer, incompatible consumer); one host test that packs them and checks bring-up and take-down orders (a newer provider minor is a `from_tables` unit test) | done | `a4d2ecfcb` (objects refreshed in `890092c7d`) |
| RC1e selection check: RC1's host-only changes select device tests (runtime `Cargo.lock`), every Rust target (workspace `Cargo.lock`) and every service (any `dkrt-abi` file); narrow the edges that are wrong so `test:plan` shows what the change can reach | done | `b62328998` |
| RC1g Device test diet: inventory and smoke set | done | PR #693 (`125419d11`) |
| RC2 One lifecycle | done: RC2a, RC2b, RC2s merged (RC2s PR #726, `0c15dd03d`) | lane `fx-route-policy` |
| RC2a `PackageManager` in `dkrt-lifecycle` over seam traits, test-first with fakes; ledger bound check against `REC_MAX` | done | PR #695 (`132db2ece`), merged as `3a27bd7dc` |
| RC2b-1 the runtime's real seams (placer, linker, host, installer, manifest) over the existing loader code, unit-tested over FakePlatform/FakeStorage and assembly-tested with packed fixtures; boot unchanged | done | committed on `rc/rc2b-runtime-seams` (merged with RC2b-3) |
| RC2b-2 boot and the reload job go through `PackageManager`; the DSP part as a seam step | done | committed on `rc/rc2b-runtime-seams` (merged with RC2b-3) |
| RC2b-2s stack and regressions: build `Rt` in place (boot frame 60 KB to about 7 KB), attach in callback order, a busy module keeps its tick on unload, `live_plan` and a refused-then-unloaded service | done | committed on `rc/rc2b-runtime-seams` (merged with RC2b-3) |
| RC2b-3a the graph replaces `plan.rs` in boot and the live-load checks; old loader paths deleted; a record whose owner is not among the module's needs is refused at load; `last_name` cleared; the attach test against the full walk table | done | committed on `rc/rc2b-runtime-seams` (merged with RC2b-3b) |
| RC2b-3b RC2 device tests split (ledger item RC2); main merged in; device proof on DT2 and DN2 (smoke set, remaining loading tests, the provider-event tests); the RC2b PR | done | PR #697, merged as `fc23903c5` |
| RC2s Resident core and system package: design | done (approved by Em 2026-11-22) | [resident-core-and-system-package.md](resident-core-and-system-package.md) |
| RC2s-0 boot-effects snapshot: one host test per device runs a standard selection through boot, a live load, a reload and an unload over FakePlatform and the real packed files, and records the effects (installer writes and restores, registry rows in order, arena layout, module states and reasons, selection and settings records) into a committed text snapshot; a behaviour-neutral step must leave it unchanged, a behaviour change shows its difference for Em to approve | done (merged with RC2s, PR #726) | lane `fx-route-policy` |
| RC2s-1 boundary in one binary (resident table, hooks, layer rule; plus the typed address seam decided 2026-11-22: `DevAddr(u32)`, one owner of device memory access, arena hands out device addresses, device build unchanged code, host build translates, then the boot-effects snapshot drops its child process); `loader/mod.rs` (1,781 lines), `reload.rs` (1,372) and their test files split by concept as they move behind the boundary | done (merged with RC2s, PR #726) | |
| RC2s-1 sub-steps (planned 2026-11-22; 5-6.5 agent-days, about 4 days wall with parallel lanes; confidence ~80% S1-S5, ~65% S6-S7). S1 `DevAddr(u32)` in `runtime/core/abi/src/dev_addr.rs` (`#[repr(transparent)]`; `ptr::<T>()` so callers keep their access kind), `mem::read32/write32/call` as the one access path that `rd/wr/rd16/wr16/call` and the `FwMem` defaults delegate to; host address map in `fake_platform/address_map.rs`; objdiff identical for the runtime and every service object. S2 arena hands out `DevAddr`, host-arena workaround deleted; every host test (or FakePlatform::new) installs an address map, so S3 can turn the host's "no map installed → plain cast" arms in dev_addr.rs into panics (objdiff + snapshot). S3 `ctx_addr` and `fn as u32` sites through `DevAddr`, callers move from `mem::call(u32)` to `call_at(DevAddr)` and `call` goes, the no-map fallback arms panic; the snapshot drops its child process only if 60 in-process runs match, else it stays with both causes written (narrowing; service statics not reset, RC3) (objdiff + snapshot). S4 split `loader/mod.rs`, `reload.rs` and tests by concept (objdiff; parallel with S1-S2). S5 split mixed files, pure helpers to abi, package files into `package/` (snapshot: call order moves). S6 typed `PackageHooks`, 28 call sites (objdiff shows only hook calls; snapshot). S7 `ResidentTable` by owner, `package/resident.rs`, `PackagePlatform` as a narrow trait of the 17 methods the package uses, import rows (snapshot, `patchkit size`, boot stack frame 6,740 B). S8 enforced `check:layers` boundary rule, ARCHITECTURE.md (own lane after S5). Placement decided by Em 2026-11-22: io, worker, aux_task, intro, speed and sha256 resident (sha256 offered to the package through the table; stage 1 needs it); dsp_stats resident if the DSP hang watch reads it, else package. Each sub-step: reviewer sub-agent, commit; Em per milestone | done (merged with RC2s, PR #726) | |
| RC2s-2 system package artifact, stage 1, the three levels. Decided 2026-11-22 (Em): its host parts start in a third lane in parallel with RC2s-1 once RC2s-0 is committed (stage-1 loader over FakeStorage/FakePlatform with unit tests for good package, bad hash, incompatible version, missing file; the level decision with both counter thresholds, the safe key and a DSP hang; the package as its own artifact; card preparation installing it); linking joins after RC2s-1 S7. Lanes: A = RC2s-1 S1-S3, S5-S7; lane 2 = S4 then S8; lane 3 = RC2s-2 host parts; at most three lanes (2 builds at a time). Target: about 3-4 days to the RC2s milestone gate | done (merged with RC2s, PR #726) | |
| RC2s-3 the menu moves into the system package | done (merged with RC2s, PR #726) | |
| Syntakt fit: deferred to RC2s. Finding 159: the stored size of MAIN is bounded by its unpacked size (in-place unpack), so each flashed byte removed saves one stored byte; RC2s moves about 167 KB to the card. Fallback: lower `main_margin_min` (about 7.9 KB) after the depacker's read loop is checked a second time and `depack_check` passes | deferred to RC2s | finding 159 |
| RC2t Test dedupe | done 2026-11-23: four areas moved down and reviewed (branches rc/rc2t-refusal, -store, -settings, -load); joins the RC2s gate | |
| RC-K Test keys from artifacts (decided by Em 2026-11-22; next infra item after the selection fix `fix/device-keys-skip-host-tests`): builds key on sources, tests key on what they run. Every device and conformance test target keys only on the artifacts it loads (patched image hashes `dist/bytes/images-<device>.sha256`, the `.dkm`/`.dks` packs it loads), its own test files and setup, and the driver subject files (`DRIVER_SUBJECT_FILES`): the `mergeTests` form for all; no source-file inputs. `affected`, `test:plan` and `test:subset` stay the coarse source-based list; a selected test whose artifacts are byte-identical replays from cache. Then the device-test part of the selection fix (`production`/`subjectInputs` test-source exclusions) is deleted; the test-source patterns stay for build keys (daemon key, cargo globs, patchkit `source_sha256`). Scout (2026-11-22): both non-full keys still add `production`, imports and `sources` (`tools/nx/device-test-keys.mjs:348-351`); the merge key (13 `mergeTests` files) subtracts built dirs, the narrow key (~85 files) keeps all of `production` and holds no image hash or daemon key except for image-module subjects; conformance keys hold the module's own non-built sources. Smallest change: the narrow key takes `MERGE_BYTES` (image hashes, daemon key via `forDevice`) and `builtSourceExclusions` in place of `production`; tests that read source files at run time list them in `sources`. Proof: a host-test edit and a comment edit in a runtime source both replay every device test from cache, a code change in the runtime does not | done: #706, #707, #708; own-file key fix #711 (be80d4f21) | |
| RC-I Lifecycle instrumentation | todo (after RC2s) | |
| Canonical service layout (decided by Em 2026-11-23; every service PR must meet it): `services/<name>/` with `Cargo.toml` (crate `dkrt-svc-<name>`, matching the folder; `rows` is renamed from `dkrt-svc-params`), `README.md`; `src/lib.rs` module docs, mod lines, pub use only; `src/<name>.rs` the owner object (Fx, Lfo, Machines, Project, Samples, Shortcuts) with all state private in it and its `Provider` impl (start/attach/detach/can_stop/stop together in one impl); `src/<concept>.rs` one noun per file, each concept owning its logic; `src/records.rs` the record kinds and `Records::validate` (split to `records/<kind>.rs` only if it grows); a part's impl in its own file only when substantial and its own concept (`queries.rs`, `settings.rs`, `dsp.rs`), a small part beside the Provider impl; host tests beside code (`<file>/tests.rs`, `tests/`) over a fake CoreApi; firmware crate `dks/` with `module.toml`, `src/{lib.rs,hooks.rs,hooks_<dev>.s,gen_exports.rs}`; few device tests in `tests/device/`. The `service!` macro holds the one owner instance; hooks reach state through it, no loose `static mut`. Split a file by behaviour into a folder of impl blocks only past ~400 lines or two concepts (AGENTS.md). Scout (2026-11-23) found: owner in `records.rs` for fx/lfo/samples/shortcuts, `ProjectSvc` in project lib.rs, mixed owner names, `static mut` state almost everywhere (hence test locks), lfo `hooks-ui.s` vs `hooks.rs`, project `engine/` and in-crate `dkp/tests.rs`, fx `fxpage.rs`/`fxsend.rs` and machines `slots.rs`/`build.rs` oversized | decided | |
| RC3 briefs (decided by Em 2026-11-23: lean scope) | [rc3-briefs.md](rc3-briefs.md) (architect pass): one branch, no adapter; RC3-1 contract path 10 h, RC3-2 shortcuts template 3 h, samples 3 h / lfo 4 h / project 4 h / fx 6 h in parallel worktrees, machines 9 h, delete old path 2 h, gate 3 h: 44 agent-hours, about 2-2.5 days; behaviour-neutral (snapshots and device tests unchanged). D3 accepted: both row kinds in the row table only inside the branch, deleted in RC3-8. After RC3, own items: E1 Settings part + FX route panel + `dkrt_fx`/`dk_machines_module_info` bridges (with RC3m), E2 lfo hook-name suffix drop (~4 h); later: header table v4, typed-address cleanup | |
| RC3 order (decided by Em 2026-11-23): (1) shared work once: header table v4 packed by patchkit and read by the runtime ([[service.resource]]/[[service.record]]); PackageManager part lookup and admission by tag and version; `service!` emits ProviderRow and PartRef; the services' raw device-memory reads (~64 sites, 17 files) through FwMem/DevAddr; the fake CoreApi and the contract harness (test-support contract.rs, `Service`-typed today) take a Provider. (2) Template service: shortcuts (smallest, has a device test): canonical layout + contract v2 in one PR. (3) Parallel lanes, one PR per service, layout + contract together: samples; lfo (drops `_dt2`/`_dn2`, hooks chosen by device capability, device-literals baseline back down); project (Settings candidate); fx (`dkrt_fx` bridge → Query). (4) machines last (slot fills, voice-cost aggregate), together with RC4's machines point. Logic to host tests over the fake CoreApi (record validation, admit/detach ownership, Query ops, resource limits); device tests only for page hooks, DSP fills, lfo tick, key events. Estimate at the measured pace: ~0.5 day shared, ~1 day lanes | done: all six services ported on rc/rc3; gate running | |
| RC4 order (decided by Em 2026-11-23): fxpages → fx service (data table only; its hooks already in fx.dks), first, parallel with machines; machines point → machines service as hooks installed at load like lfo, with machines' RC3 lane (same files); dynreg → rows service, hooks at load, after machines; params split: the flashed table reservation stays resident (runtime/platform/rows), the rows service writes the content at load, after dynreg (hardest; check whether params can leave flash at all). SHARC points (fx, dynfx, dsp-voice, dyndsp) and sample-pool stay resident: they become the platform DSP-slot catalogue and sample transport in RC5, policy stays in the services. Python `test_pk_*_fw` tests become Rust host tests in the owning service; patchkit side: remove each point's ops and anchors and its smoke/fast-roots/project entries; sites declared in ports/fw/*.toml. Estimate ~1 day, overlapping RC3's machines lane | todo | Also (Em 2026-11-23): port the FX device tests' Python analyzers (pk_digikit_fx* profile, render-shots, seed card) to TS/patchkit while rewriting those tests. |
| RC3 Service contract v2 (must also drop the `_dt2`/`_dn2` lfo hook-name suffixes and lower the device-literals baseline they raised: lfo `module.toml` 28→76, `lfo.dko.json` 24→84; plus, decided 2026-11-22: the services' raw device-memory reads go through the typed address seam from RC2s-1; then RC2s-0b, a real machines commit in the host snapshot) | in gate: rc/rc3 `ca8116ffb` (six services ported, Owner guard, old path deleted in RC3-8); lfo suffix drop is E2 (branch e2/lfo-hook-names) | |
| RC3t Service test diet (added by Em 2026-11-24): after RC3 merges, parallel with E1. For samples, lfo, project, shortcuts and machines (fx is done inside E1 and RC4, which rewrite its tests): classify every device-test assertion as firmware fact or logic; move logic to unit tests (provider parts over the fake core/host) and assembly tests (packed .dks through PackageManager and installer on FakePlatform: order, admission, refusals, reload/unload, guard wiring); keep one device test per firmware fact (hook really called from that task or interrupt, DSP fill reaches the SHARC, stock UI, persistence through firmware save/load, real-image layout). Record each hook's calling context once as a device fact and model it in the fakes (e.g. key hook fired inside a part call). About half a day of agent time; adversarial review before deleting device tests. Audit done 2026-11-24 (out/runs/rc3t/audit.md): saving only about 8-15 device min per gate, nothing deletable outright, all shrink; the real value is recording each hook's calling context and modelling it in the fakes (none recorded for shortcuts, lfo, machines). Decided 2026-11-24 (Em agreed): RC3t is dropped as a separate item. The hook calling contexts (record which task or interrupt calls each shortcuts, lfo and machines hook; model it in the fakes, e.g. the key hook fired inside a part call; ~45-60 min) are the first task of RC4-0, which reworks the installer and hooks. The shrink candidates in out/runs/rc3t/audit.md are applied only when a test is touched for another reason. Fix the stale lfo test path (lfo.device.test.ts:16) with the RC3 post-gate commit. fx (the ~80 min win) is in E1/RC4 | folded into RC4-0 | |
| RC3m Module settings schema | todo | |
| RC4-lfo the lfo plug-in point becomes lfo.dks hooks installed at load; `image-modules/points/lfo` deleted. Decided 2026-11-22: device-suffixed hook names now (one hook name may appear once per service file); RC3 restores plain names | done (PR #703, `f7277f795`; branch can be deleted) | |
| RC4 Installers and ColdFire points | designed 2026-11-24 (architect): briefs in out/runs/rc4-design/rc4-briefs.md (move into docs/plans/ when RC4 starts). Units RC4-0 patch entries 8 h, RC4-1 rows reservation 4 h, RC4-2 fxpages 4 h, RC4-3 machines point 14 h, RC4-4 dynreg 6 h, RC4-5 params 1 h, RC4-6 FX analyzers to TS 6 h, RC4-7 gate 6 h: 49 h, two lanes, ~2.5 days, medium. Base: main after RC3 and E2; RC4-2/RC4-6 after E1. Decided by Em 2026-11-24, all as recommended: E1 keep the machine-type reservation in the image (a project keeps digikit types 16-23 without machines.dks and plays them as type 0); E2 the rows code is a library compiled into machines and fx; E3 the parameter table copy and its 110 redirects stay in the image for RC4 (revisit only if DT2 headroom runs out after RC4-3); E4 the reservation lands first in runtime/platform/rows; E5 device tests move to core/services/fx-tests and machines-tests. Principle (Em agreed): the firmware image makes room (platform modules sized from device data, publishing a generic rows_info); services fill only their own block at load through the installer; the runtime names no service concept. Open check before any bigger type reservation: confirm the 8 type rows limit machines loaded at once, not machines on the card | |
| RC5 Remove image-modules | designed 2026-11-24 (architect; out/runs/rc5-rc6-design/briefs.md): do RC5a only, ~20 h one lane after RC4 and E1: move the remaining image-modules to runtime/platform/<leaf> keeping ids, byte-identical images (a 2 h slice proves it first), overdrive deleted, proofs to fixtures, one de-naming layer rule; SHARC points are already stubs+data, the DN2 stereo path stays flashed as platform; RC5b (runtime/core file splits, ~11.5 h) optional, crate relocation cut. Decided by Em 2026-11-24: E1 RC5a now, RC5b runtime/core tidy optional at the tail end; E2 RC6 closed; E3 keep ids; E4 DN2 stereo path stays flashed as platform; E5 sample pool moves whole; E6 fx service tests to core/services/fx-tests; E7 proofs move unchanged; E8 audit debug-module only. Speed: RC5a-1 (drivers, introblank: card-guard, peer-image, plusdrive-write, sdhc-large, usb-bulk, usb-bulk-audio) touches nothing RC4 or E1 edit, so it starts right after RC3 merges, in parallel; the rest of RC5a after RC4 and E1 (check the WinUSB lane, which touches usb-bulk*, first). Syntakt (Em): future support must not be designed against: Syntakt has its own 64-slot sample pool and the Syntakt store in Transfer, a separate adapter/backend beside DN2's; keep sample-pool and Transfer backends capability-driven (no device names), so a Syntakt pool adapter sits beside DT2/DN2 | |
| RC6 Runtime size | closed (Em 2026-11-24): exit met by RC2s (Syntakt 125,792 B spare). The goal stays as a rule for every milestone: a slim resident runtime, low blast radius, Syntakt flashable with margin; each milestone reports patchkit size for DT2, DN2, Syntakt and the package; levers with triggers in out/runs/rc5-rc6-design/briefs.md section 4; measured close-out in the RC5a gate | |
| RC-D DSP-side installer | todo (deferred) | |

## 14. Size baseline (RC0)

Measured 2026-11-22 on the lane state at `57b861aaa` with the lane's patchkit build and `runtime/core/build/runtime.dko.json` (newer than every runtime, service and SDK source). Static: `patchkit apply` to scratch files with a scratch copy of `ports/` that raises `container_max` so that apply completes; nothing built, flashed or emulated. **[D]**

Stored container against `container_max` (2,096,640 bytes on all three ports):

| Device | `device` set | Headroom | Runtime and its `requires` only |
| --- | --- | --- | --- |
| DT2 1.17 | 1,616,928 | +479,712 | 1,577,872 |
| DN2 1.12 | 2,028,608 | +68,032 | 1,983,248 |
| Syntakt 1.42 | 2,102,528 | **-5,888** | 2,185,808 with `card-guard`; 2,067,856 with `peer-image` added |

- `core/peer-image` is in the Syntakt `device` set and already saves 118,048 bytes (finding 147's first route).
- The Syntakt image pays a literal-tail penalty of about 69.8 KB: when the unpack margin is small (8.0 KB), patchkit stores the tail of MAIN unpacked. A shrink that restores the margin may remove the penalty [O].
- The largest resident module after the runtime is `core/digikit-menu`: 19,104 bytes stored on the Syntakt (9.3 KB on DT2 and DN2). Every other module saves 4.3 KB or less when dropped. Loading the menu app from the card (the recovery screen stays in the core) would bring the Syntakt under the limit by itself; it is the first RC6 candidate.
- On DT2 and DN2, `core/runtime` `requires` the `machines`, `params`, `dsp-voice` and `fx` points: the runtime depends on service points (section 3, problem 6). RC4 and RC5 remove these edges.

Runtime object: text 211,942 bytes, data and rodata 20,817, bss 791,234 (arena 524,288, stage 131,072). Largest groups by text and data (Rust v0 names demangled, grouped by crate and first module):

| Group | Bytes | Share |
| --- | --- | --- |
| `dkrt::loader` | 35,504 | 15.3% |
| `dkrt::storage` | 20,641 | 8.9% |
| `dkrt::files` | 19,440 | 8.4% |
| `dkrt_sdk::store` | 16,426 | 7.1% |
| `dkrt::sha256` | 7,660 | 3.3% |
| `dkrt::imports` | 6,828 | 2.9% |
| `dkrt::store_cmds` | 6,550 | 2.8% |
| `dkrt_scan` (export) | 6,092 | 2.6% |
| `dkrt::svc_imports` | 5,744 | 2.5% |
| `dkrt::plan` | 5,224 | 2.2% |
| `dkrt::reload` | 4,948 | 2.1% |

RC2 replaces most of `loader`, `plan`, `reload`, `imports` and `svc_imports` (58 KB together): the target is that `packages/` and `install/` together are smaller.

**Gate tool.** No existing tool reports these numbers; the baseline used two scratch scripts. RC1 starts by adding `patchkit size` (Rust, documented in [PATCHING.md](../PATCHING.md) and linked from DEVELOPMENT.md). It prints the stored container per device for a patch set and for the runtime with its `requires`, the drop-one saving per module, and the runtime object grouped by module, and it compares against a saved baseline. Every later item runs it before and after.
