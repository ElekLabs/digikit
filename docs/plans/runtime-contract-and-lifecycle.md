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
| **RC-M Runtime memory** (findings 161, 162; Em approved 2026-11-29) | One memory seam: `RuntimeMemory` owns the ARENA and system PACKAGE blocks, claimed once at boot from a `MemorySource` (`StaticReserve` = today's bss, `FirmwareHeap` = the firmware buddy heap: never 0 bytes, never freed, guarded by `GuardedBlock`, NULL → core-only boot level). Source chosen per device in devices/*.toml `[memory] runtime_buffers` (heap on the tight device, static elsewhere). STAGE, upload buffer, recovery and resident code stay static. PR 1: seam with static everywhere (no behaviour change); PR 2: flip the tight device to heap + a project-with-samples device test. Then reassess device [limits] and Workbench capacity. PACKAGE_BYTES stops being a fixed guess on heap devices. | Unit (RuntimeMemory over fake sources, guards, FirmwareHeap over a fake allocator); assembly (package placed at the claimed base); PR 2: one full device run on the flipped device | frees ~850 KB of fixed RAM on the tight device | 1.5-2 days, medium-high |

Before RC2 and RC3 start: state payoff and confidence again with the RC1 results, and stop if they are weak.

### Status (for a restart)

- RESTART HERE (2026-12-01): read this section, then out/runs/agent-brief.md and out/runs/design-bar.md.
  - Done (merged): #789 key table; #791/#792 service skill + ARCHITECTURE; #793 harness; #794/#795/#806 gate selection by ownership; #800/#801 menu owner stage 1; #803 findings 161/162; #805 core/ui split; #811 RC-M runtime memory seam; #817 DT2 ARENA+PACKAGE from the firmware heap, digikit/debug heap monitor, `wb heavy-load` (Em's DT2 hardware run passed: heap min free 26.4 MB, largest block 16 MiB). #826 (fb5c0a45c) RC-M PR 3: on heap devices the PACKAGE block is sized from the system package's need (RuntimeMemory owns the source: MemorySource::claim(Block, bytes), StaticReserve, FirmwareHeap; PackagePlacer::begin takes &mut RuntimeMemory; refusal -> MemoryRefused core-only, logged); resident ABI 2.7 (DkrtBootInfo.package_block_bytes). #827 (61869812b) capacity and health display: CAPACITY kind HEAP on heap devices (from the health owner's heap sample: one walk at boot, `dkrt_heap_refresh` on display at most twice a second from the CAPACITY command and the menu MEMORY page; internal capacity callers never walk); HEAP_BAD latched by the health owner; menu MEMORY shows RAM, health page flags row MEM BAD DMG CUT; Workbench "Firmware heap", "Runtime memory", "Parameter rows", heap warning from HEALTH log flags; mock backend from device data; DkrtBootInfo.memory_on_heap and heap sample words. STAGE and DSP_VOICES stay (fit inputs). Device proof: heap-claim--dt2, capacity--dt2, capacity--dn2, debug-observers--dt2 (heap monitor). #831 (873a3b252) dk:dev reuses a kept daemon only when its digi-emud binary and SHARC core library match (key from file metadata, no cargo on the warm path; --stop stops every kept daemon of this checkout for the target). #832 (15849d20a) desktop live preview loads again (one shared tauri mock with Channel and convertFileSrc). #833 (6c06b06e6) test_devreload names devices without literals (#831 had raised the device-literal count; fixed). #835 (4e54462b7) PR C: Syntakt runtime_buffers = heap (arena and package from the firmware heap, ~850 KB RAM freed; heap-claim--st passed; Syntakt container +119,744 B headroom); runtimeAcceptance records select device halves by capability (`"devices": { "where": ..., "is": ... }`, resolved once by recordDevices in tools/nx/device-tests.mjs; agreed with the test-refactor session); rig options from device data in tests/regression/runtime/devices.ts (no SHARC DSP -> cold boot; no [acceptance] ready_dir -> the rig builds its own image with the emulator patch set). The Syntakt peer session merges main and drops its PACKAGE_BYTES stopgap. #845 (b726b335f) lifetime write-safety passes the runtime's claimed spans for every session kind (RuntimeClaims; fixed DT2 FX device tests); #846 (b1860eb20) Prettier fix (#845 had merged with fmt-check red; merges are now gated on CI's exit code); #848 (9995a0515) dkupload.wasm sysex-pieces test deterministic (no late-reply bug: DkClient matches seq/cmd); #849 (0bd2697e0) ProjectPanel names the outcome of a project load/save (ProjectRefusedError with popup text, ProjectEventMissingError, ProjectPopupUnreadableError) — the heavy-load 'PROJECT_LOADED missing' was a firmware refusal of CREATE NEW on a populated card; #850 (6da478046) a DSP take-down that completes after the guard still settles its closure (DspDown::Abandoned kept across a second wait; missing--dn2, reload--dn2 passed); #851 (ee83a0d88) E_CONTRACT refusals name the runtime word only when it fails the rule (one header decoder packages/dk-session/src/module-header.ts); the project-manager -48 was most likely a stale 0.13.x .dkm (unproven: the run names no file). #879 (2cee5994b) Syntakt parity stack: rigPlan(device, {dsp, patchSet}) in tests/regression/runtime/devices.ts is the single image/dsp/patch-set rule (the test-refactor session's runtimeRig delegates to it); packs follow module ports (tools/nx/module-manifests.mjs packDevices); record capability selectors gain a `contains` form; debug heap monitor runs on Syntakt; usb-bulk + usb-fast on Syntakt (cf.usb.value.qh_ep1_in via cf_sram_literal; core/usb-bulk in Syntakt's device set). [C] The project service on Syntakt (S2) was NOT in #879: a rebase put the usb-bulk branch on S1 directly, and the batch's project-boot--st 'pass' was nx run-many silently skipping a project without the target. #881 (f9d414b94) usb-bulk-audio on Syntakt (device set; Syntakt container +113,056 B headroom with both usb modules). #885 (82cfb2b1c) desktop preview samples mock answers usage(). #886 (11f583655) one rule for prebuilt device images = the device has an `[acceptance]` firmware cell (ready_dir only means a snapshot); CELLS from device data; Syntakt gets prebuilt images and every roots set (rootsOn drops roots without a port only on non-SHARC devices, throws on SHARC devices); clears digikit/remote--st and debug setup--st; device-proven heap-claim--st, remote--st, card-guard--st, debug-heap--st. #890 (bb25dcad2) Syntakt shortcuts (core/input key table, brain rule.st, Syntakt [ui] facts, full [input.keys] from the decoder table 0x401d7a48) and core/ui module screens + text input on Syntakt (five anchors verified V); device-proven shortcuts--st and sdk-ui-views-tests--st. #888 (84f167f0d, Syntakt peer session) Syntakt boots with a module selection again (PeerVoices built in place); Syntakt device set gains core/peer-audio + core/rows (+54,256 B headroom).
  - Corrections: the system package is one shared artifact, so patchkit keeps it within the smallest static reserve (DN2's PACKAGE_BYTES). Syntakt moves to the heap (PR C, Em decided); after that, raising PACKAGE_BYTES costs only DN2's reserve, which it can afford, so the Syntakt stopgap becomes an ordinary DN2 reserve bump. No DN2 heap move and no per-device packages needed.
  - Open / follow-ups: digikit_memory DT2 smoke golden changes with the RAM row (menu scenarios are a known xfail on main until they set up a debug log sink; re-record with Em's approval then); Syntakt hardware facts: core/health heap walk on st-1.42 (experimental) and the project-load peak on the 16 MiB heap; heap-claim--dt2 once took 52 min (queued behind other sessions' runs; check if it repeats); package-claim refusal has no reason code (too big vs heap refused); DkrtBootInfo carries the live heap sample (accepted; name it if a health view is added); heavy-load sample-pool step; ProjectPanel unit tests; project-manager E_CONTRACT -48; wb ping prefix; quiet-retry settle fix (fix/quiet-retry-settle) unmerged; heavy-project fixture (test/heavy-project). Syntakt: introblank has st anchors but no Syntakt-capable proof (its device test needs rows/dyndsp/bootscreen/SHARC; needs a hardware boot or a cold-boot test); shortcuts on Syntakt needs Syntakt [ui] facts (brain_ptr ~0x444e2334, anchor, list offsets) — parked with the UI review (Em, later); usb-bulk (3 anchors, medium), sdhc-large (easy, low value), ui module screens/text input (5 view/window anchors, hard); plusdrive-write and usb-bulk-audio not possible on Syntakt; samples needs a Syntakt sample-pool design (64 stock slots). Follow-up: derive a service's build targets from the firmwares whose ports resolve its anchors, and service availability from port resolution, so device filters and hand-written target keys go away. Why the firmware refuses CREATE NEW on a populated card (device repro with test/heavy-project). The default device set of a test file without `devices` grows with its module's ports (tools/nx/device-tests.mjs:228); the test-refactor session proposes the intersection of declared packs. dkprof call/return tracing (maybe on the dormant DIGI_TRACE spike). Derive service build targets/availability from port resolution (removes device filters and target keys). Syntakt peer session suggestion: a service allocate/free in CoreApi so peer payload copies are sized to need (fits with RC3 resource claims and menu stage 2 real free). Flash budget on every device (Em, 2026-12-01; not now): container headroom DT2 ~541 KB, DN2 ~130 KB, Syntakt ~53 KB; for every flashed platform module on each device (core/rows, core/peer-audio, dyndsp, dynfx, ui, input, sample-pool, usb-*, ...) check whether it must be wholly resident (interrupt/audio-path, pre-mount sites, boot-read table resizes) or could move bulk logic to the system package / card services with resident stubs only — a read-only per-module size + context scout, then agree with the module owners (the Syntakt session for its modules).
  - Next on the plan: (2) reload--dn2 capacity mismatch CLOSED as watch-only (no recorded failure; the test reads capacity only after phase 2; rerun output will name the row if it recurs). (3) RC3 resource claims PARKED: the ledger is wired into PackageManager but fed nothing; overfill and duplicate owners are already refused by admission.rs with the six SDK USES ids; service-declared pools need header table v4 (several days, medium confidence); revisit when a service needs a new resource kind. Platform tables PARKED with DSP hosts (Em, 2026-11-30): each table has one consumer today; their reload safety matters once DSP hosts unpark (machines/fx service reload is blocked on the DSP side); project events defer by the second-consumer rule; smallest piece if wanted: the PageTable descriptor. DSP hosts parked until SHOT plays on Syntakt. Remaining candidates: (4) menu owner stage 2; follow-ups below.
  - CURRENT MILESTONE — Syntakt parity. Merged: heap (#835), health/heap monitor, project service, fast USB (#879), usb-bulk-audio (#881). Merged: prebuilt images (#886), shortcuts + core/ui screens/text input (#890). MERGED since: #897 (56644bed9) menu owner stage 2 (reload-menus dn2/dt2 heap-return proven); #900 (a6efdabd3) Syntakt project service + ProjectPanel (project-boot--st proven; merged out of the cross-session merge order by accident). STILL PENDING: st/sdhc-large (head 181849d31, pushed; lane package-from-need): usb-fast-bench--st passes, but usb-fast--st, usb-fast-mode--st, usb-fast-power-cut--st and core/sdhc-large:test-device--st fail with "a bulk link is negotiated: expected undefined" (USB counters all zero on st) — likely usb-fast enables only in USB MIDI mode and Syntakt starts in another mode, or the emulator does not negotiate bulk for st; next: read-only scout of Syntakt default USB mode, usb-fast mode check, emulator bulk negotiation; merge slot after the test-architecture session's #896 (compare packages/test-support files first). Em (2026-12-01): Workbench on the DN2 emulator refuses to Load usb-fast with "A service the module needs is missing. Upload the module again" and no dep chip. Hypothesis (unverified, scout started): usb-fast needs the flashed platform module core/usb-bulk, which is only in each device's `device` patch set, not `emulator`; the same explains the usb-fast Syntakt test failures (emulator-set images, zero USB counters). Fix options: core/usb-bulk(+audio) in the emulator sets; Workbench names a missing platform module (not "upload again") and shows a dep chip for it; usb-fast tests request patchSet device. UPDATE: confirmed — usb-fast requires core/usb-bulk (device sets only, by design since 55a9185c0); fix 3e302f08a (branch st/sdhc-large-v2) adds core/usb-bulk(+audio) to every emulator set and Workbench names a missing firmware module on E_IMPORT with a firmware-module dep chip. Syntakt usb-fast still failed: root cause packages/dk-session/src/emu-bulk-link.ts hard-codes DT2/DN2 port-table pointer 0x40006c38 and stock connect 0x400044b8, so the emulator bulk connect never reaches the guest on st (core/usb-bulk itself enables fine on st); FIXED 74f27b75c (EmuBulkLink takes UsbPortAddresses from port data; new cf.usb.fn.midi_connect), all five st targets ✔ (b7); reviewed, review fixes f6b06b2ff (desktop reads status.cf; E_IMPORT prefers runtime-reported needs). MERGED #903 (0fb30114c, branch st/sdhc-large-v3; five st targets + gate-device-smoke passed). SYNTAKT PARITY items of this plan are DONE except Em's hardware check (checklist handed over 2026-12-01). Was: st/sdhc-large-v2 head f6b06b2ff waits for the merge slot after the test-architecture session's #896 ("your turn"); merge proof = the five st targets + the named smoke set (fan-out guard); PR text quotes out/runs/sdhc-large-plan.txt in lane package-from-need. Follow-up: pk_devreload (dk:dev live reload) rejects device st. Extensibility Phase 0/1a COMMITTED on ext/tables-core (5b1a58ecd docs, 126a5c933 Phase 1a, bfdbfbb68 test-support names), rebased on 11516d80d, pushed, no PR. Open: machine_types/param_rows reader facts (ObAutomation/ObRequest/ObRpc/MidiAsync/MIDI p7 read rows, unparked) — pointer-ownership pass + verification running; decision options: keep today's writers / pause entries / quarantine / rows point only at service-owned memory. Follow-up: flaky core/runtime rust-tests module_cmds sections test (shared fake state). Integration selection width is target inputs (core/runtime + test-support whole inputs), passed to the test-architecture session. EXTENSIBILITY PHASE 1 STARTED (2026-12-01): design signed off by Em and committed 41f571109 on ext/tables-core (docs/plans/extensibility.md + findings 182, 183). Running: O1 budgets (prebuilt-images lane, detached; Em then sets capacities E1), lane B step 1 = rework 1a to appendix A (package-from-need, ext/tables-core, uncommitted), lane A step 1 = v4 header/packer/readers/decoders (fx-safety, new branch ext/format from 41f571109, uncommitted), O5 gap-row check (read-only). Em decisions 2026-12-01 (phase 1): E1 capacities as per-device [limits] — machine rows DT2 16 / DN2 24 / ST 16, param rows 32/48/24, page rows DN2 16, lfo waves DT2 16 / DN2 32, key subscribers 16, providers 12, CAP_MAX 32, BOOT_TABLE_MAX 896, DN2 PACKAGE_BYTES 360448 (out/runs/extensibility/budgets.md); vacant rows = the image gap rows (O5: today's release differs — name EMPTY, pos never reset, ST permit, ST slot, fx template; out/runs/extensibility/o5-gap-rows.md), exit proof = equal to gap rows with differences explained; unloaded machine name shows blank. Strictly uncommitted until Em reviews the phase. Later Em approvals: DN2 PACKAGE_BYTES 393216 (system package grew to 363680 with v4+ledger); regenerate service golden-bytes tests limited to the record-header change; free rows built at boot from one stored row per run (container DT2 -16, DN2 +80, ST -6736 vs base); boot snapshots approved once as a combined diff after the lanes merge. Lane A (fx-safety, ext/format) steps 1-4 DONE: v4, runtime readers, 0.15.0, ledger admission, platform pools, local kinds, manifests, catalogue, CAPACITY v1 from ledger, PACKAGE_BYTES 393216 (pkg 363104), declaration check only for init pools, renames ([uses] keys → resource names, 15 builders, type=service → tool/lfo-shape), ST park facts in ports/fw/rtos.toml. Lane B (package-from-need, ext/tables-core) steps 1-6 DONE and reviewed by Em (gap rows: DN2 page strings static refcount -1, reserved rows pos 0xff by design, flaky module_cmds test takes test_lock). Phase 1 review-fix fold-in (Em 2026-12-01): rename crate dkneeds → dkheader (owner PackageHeader), split keys.rs (97 KB) one file per item kind (table, needs, uses, resources, labels, keys, records) — dkheader is the ONLY format implementation; Workbench decodes via patchkit.wasm (delete the three TS walkers; list platform needs); Python format decoding removed (dkmodule.py), pk_devreload.py calls patchkit JSON decode (porting pk_devreload to TS = follow-up; Python only for RE/firmware analysis); test fixtures packed at test time, not committed binaries; version-floor pure fn + unit test; header reader bounds checks; stale comments. PHASES 1+2 COMMITTED and pushed as origin/ext/phase2-rows (22+ commits over main incl. 40a688fea findings renumbered 184/185 and the ported reload-pointer regression test; fix/reload-row-pointers bd973bb93 SUPERSEDED, not merged); queued for the merge slot after #934 and #937 (test-architecture session digitakt2-3c tells us); proof = named phase 1+2 device set + gate-device-smoke + patchkit integration + host gate. PHASE 3 RUNNING: lane A fx-safety ext/phase3-central (generated central entries, folder proof), lane B prebuilt-images ext/phase3-capacity (CAPACITY v2, DkrtScan per-pool claims, menu/Workbench pools, Workbench fit from catalogue, old Needs fields deleted). Earlier: PHASE 1 COMMITTED (Em OK 2026-12-02) and rebased on main, pushed as origin/ext/tables-core-p1 (latest d423c20ad); open: rerun reader-grace dt2/dn2/st + task-hook-context st after their wait change (machine was busy) — run with phase 2's first device batch. Em 2026-12-02: project tick runs in the Tick part LAST phase (before module ticks; was after) — accepted (option b) pending a read-only check that nothing depends on same-pass handling; LFO store bound = [limits.max] lfo_waves 32 (shared .dks, ~19 KB bss), device table capacity sets the usable range. PHASE 2 STARTED: lane A fx-safety ext/phase2-services (shortcuts, lfo, samples, project onto the contract; old fit deleted at phase end), lane B package-from-need ext/phase2-rows (machines/fx rows via table verbs, list-getter hook, hook reduction, DT2 srcpage merge); both uncommitted, one merged review at phase end. Earlier: PHASE 1 READY FOR EM REVIEW (2026-12-02): merged + fold-in done in package-from-need (ext/tables-core, uncommitted vs 41f571109): gates green (out/runs/extensibility/phase1-gate-2.md), device batch 102 tasks ok + two reruns ok (phase1-device.md): O2 grace 4 holds, O3 frametype works as service hook, O7 gain_index st context corrected to interrupt. Was: PHASE 1 END running: lane A applied into lane B worktree (uncommitted), regen objects, combined boot snapshots for Em approval, then narrow gate + objdiff + scenarios + light review + device batch (O2 grace, O3 frametype, O7 st task hooks) + Em review (one diff in package-from-need vs 41f571109), then commit and rebase onto main. Lane B step 1 (1a rework) done; step 2 (MaskedRows, CoreApi table verbs, Query, local-ping) running; step 3 = descriptors with E1 + gap rows. Workers do not commit; phase end = narrow gate + objdiff + light review + Em look, then commits. Earlier: folded design reviewed (contradictions from patching) → a clean rewrite by one author is running (target ~500 lines; limits classification and Phase 0 facts move to docs/findings). Em decided: rule 4 covers limits a module/user meets, internal bounds stay documented; platform tables have one holder service except platform shared tables (pool capacity N); Phase 1 includes reworking Phase 1a code to the current design. Merging coordinated at the end (Em). Reload fix committed locally 19048a19e (+192 B boot snapshots approved), PR/device batch at the end. Commit policy (Em 2026-12-01): commit at phase end after narrow gate + objdiff + light review + Em look; commits grouped docs → rename-only → logic per owner, generated files with their source, review fixes folded in; one PR per phase; standalone bug fixes on their own branch/PR. Em 2026-12-01 also: capacity reply v2 back in scope (every pool (service, name, limit, used) to Workbench and the menu); hook sites and shared tables become platform pools in the same ledger (site = capacity 1); services keep manifest hooks (no runtime/firmware change), platform owns mechanism + one owner per site. Bug fix fix/reload-row-pointers (machines stop rewrites held-row and DN2 page-row pointers) committing with a small device batch and its own PR. Follow-up (2026-12-02, for the test-architecture owner): Nx cache bug — core/runtime:package restored a stale packed services set (machines.dks 93,840 B vs 95,752 B after phase 2 service changes), so core/runtime:test-assembly passed against stale fixtures; the package target cache key misses service sources / dks build objects. Phase 2 bypassed the cache once. Follow-ups after extensibility (Em 2026-12-02): (1) split devices/*.toml into logically grouped files (e.g. identity/capabilities, memory/limits, patch sets, ports/firmware cells, acceptance) so device data reads by concern; (2) a general refactor pass across runtime/services/packages — file naming and placement, owner-object naming, lifecycle tracing (one telemetry owner), state encapsulation, composability, separation of concerns and locality — using the extensibility owners list as the model, done in rename-only (objdiff identical) and logic steps. Backlog (Em 2026-12-01): generic module/file names in runtime/core — 54 items listed in out/runs/extensibility/generic-names.md (main tree); fix only those in code an extensibility phase touches, as rename-only changes proven by identical bytes (objdiff); the rest is one later cleanup. Follow-up (Em 2026-12-01, instrumentation plan, not extensibility): one general telemetry owner in the runtime core (Span/Events: begin, end, note, sink gating, event log) used by the lifecycle (today TracedSeam + Trace, LIFECYCLE events), PlatformTable, services and later DSP; dkprof call traces could read the same spans. Cross-session merge protocol: take the slot via the test-architecture session before the final rebase. Older pending list follows: (1) branch `st/project-panel` (head c164a4712, lane fx-safety) = S2 project service on Syntakt (rec_base port value via cf_imm, mmcfs rule.st, ListingLayout, project-boot test on prebuilt images; snapshots +16 B approved) + ProjectPanel on Syntakt ([st."1.42"] in project-flow.toml, port-held copies checked by gate workspace:project-flow-ports, inputs incl. ports/fw/*.toml; finding 181); reviewed; device proof needed: core/services/project-tests:test-device--project-boot--st (check its OWN ✔ line). (2) branch `st/sdhc-large` (head 0565791e5, lane package-from-need) = core/sdhc-large on Syntakt (anchors match DT2; +53,536 B headroom after #888) + usb-fast's tests selected by `patch_sets.device contains core/usb-bulk-audio` (adds Syntakt; the invented bulk_samples fact was removed); reviewed; device proof needed: core/sdhc-large:test-device--sdhc-large--st and digikit/usb-fast:test-device--{usb-fast,usb-fast-mode,usb-fast-power-cut,usb-fast-bench}--st. (3) DN2 menu-leak measurement: `mise run dk:dev -- emulator --store 'digikit/debug*,test/entry-demo*' --device dn2 --keys 'shot:main'`, then `node out/runs/menu-leak/menu-leak.mjs --device dn2 --out out/runs/menu-leak/dn2` (main tree, ignored path; script fixed to not wait for a new boot), then the same dk:dev command with `--stop`. NEXT STEPS: wait for the test-refactor session's P3c read-audit window to end (they message when done); run one batch of (1)+(2) targets with rig-preflight first; open the two PRs with CI-gated merges; then decide menu stage 2 (from the leak numbers) vs unparking platform tables / DSP hosts / RC3 (Syntakt machines now a second consumer). Hardware checks on a real Syntakt: Em does ONE session at the end of the milestone; the running checklist is in session memory (syntakt-hardware-check-at-end). Syntakt peer session owns: core/peer-audio + core/rows in the device set and flash fit, emulator timing (MAIN at IPL 5 holds the panel interrupt; our key-tap halves depend on it), SHOT/rig/type-store test gaps, block rate, their st boot fault (machines PeerVoices state on the task stack; arena fix), test_shot_playback.py[dt2]. Samples: Syntakt's Transfer already has its stock-slot adapter (slot-samples.ts); the runtime samples service matters only with machines (peer). Parked: Syntakt ready snapshot (1.5-3 days, small payoff: cold boot ~5 s; prebuilt images give the win). Deferred: menu leak measurement (script out/runs/menu-leak/menu-leak.mjs) deciding menu stage 2 (~1 day with dkprof/debug tooling); memory-page--dt2.
  - RESTART HERE (2026-12-03): EXTENSIBILITY. Design = docs/plans/extensibility.md (on the PR branch). Phases 0, 1a, 1, 2 DONE and in PR #944 (https://github.com/ElekLabs/digikit/pull/944, head ext/phase2-merge, CI green, Em reviewed + tested; Em approved merge 2026-12-03): v4 header via one crate dkheader (Workbench via patchkit.wasm, scripts via `patchkit decode --json`), ledger admission with platform pools (sites cap 1, tables cap N, core pools), PlatformTable rows for machines/fx/shortcuts/lfo (vacant = each row's boot value; service stop rewrites rows + grace 4 UI passes + retain), single machine-list getter hook, FX row claims measured by module:check, reload/live fit pre-check, old fit admission deleted (Needs kept for menu/hosts until Phase 3), boot fill of free rows (flash: DT2 +16 B, DN2 +128 B, ST -6,704 B vs main). MERGED 2026-12-03 as #948 (7f4e21b2f; #944 closed as superseded). fix/reload-row-pointers SUPERSEDED (regression test in #944).
  PHASE 3 STATE (2026-12-03, all uncommitted, all on origin/main after #952): lane A fx-safety ext/phase3-central-2 (patch backup jobs tmp lane-a.patch; kinds generic except KeysCopy::dsp_bound in runtime/core/abi/src/keys.rs — proposed fix: service manifest attribute dsp = "voice"|"fx" on [[service.record]], awaiting Em), lane B prebuilt-images ext/phase3-capacity-2 (lane-b.patch; gaps closed except voice-rows scale meaning, core.services/sites/patches/menus pools), Workbench package-from-need ext/phase3-workbench (Load installs needed services + port, exact refusal text per code, Files library lists .dks/.dkport; follow-up: live-load reply should carry the refusal detail instead of the LOG). Project service live start options: out/runs/extensibility/project-live-start-options.md — Em APPROVED A (2026-12-03), restore module list on live start, Syntakt boot-only until its slot byte is confirmed; DONE uncommitted in package-from-need (ext/phase3-workbench); Syntakt slot byte verified [V] so the gate is data-driven (slot_byte anchor resolves) and Syntakt may live-start too. DSP attribute DONE uncommitted in fx-safety (ext/phase3-central-2): KIND_DSP_VOICE/FX flags; runtime names no service; per new service only generated files + source_sha256 change. PHASE 3 MERGED (2026-12-04): #959 (73fc3af8b). Extensibility phases 0-3 done. AFTER PHASE 3 — ORDER AGREED WITH EM (2026-12-04):
  1. DONE #965 (c2226aae4): Machines State carry of the sticky number map + parked MISSING numbers across a machines service reload (correctness gap) + DN2 page rows onto PlatformTable (cleanup) — one small PR.
  >>> NEXT (2026-12-09): #1032 write-watch from heap claim queued. Syntakt peer voices: facts [V] (peer region 0x47d13800 64 KB via lowered peer stack; peer cache flush in runtime); Em chose to model it as the second variant of a DspHost owner (SHARC + Peer, chosen by dsp capability; same verbs place/free/swap; same dsp_area_bytes pool; peer region grown to 1 MB as device data; stack depth [O] -> hardware checklist). DspHost design: out/runs/extensibility/dsp-host-design.md; Em APPROVED all six calls (owner DspHost, SDK reader renamed DspHostTable; 1 MB by lowering the peer stack pending [V] of 0x47c20800..0x47d10800; silence between retire and install on reload; area-full refusal moves to plan; Syntakt machine_rows 8; both variants compiled everywhere). PRs: 1 SHARC move behind DspHost + DspArea (RUNNING, fx-safety refactor/dsp-host), 2 core.dsp_area pool + SHARC claims (goldens to Em), 3 Peer variant + wire v8 + 8 descriptors + device data, processor path and machines peer_voices deleted (one st batch, one reflash). #1032 MERGED (d64a44f47). >>> PART A DONE (2026-12-09): #1023 MERGED (bdbdf81ed) after a green --wide gate (host 329 ok, device 237 ok). Memory is the only module limit (REC_CEIL 64); reflash RESIDENT_MAJOR 4 broadcast. Next per the agreed order: write-watch ranges from the heap claim (remove dt2/dn2 xfails), peer voice slots memory-sized (Syntakt), device toml split, Em hardware session (Syntakt checklist + DN2 heap + one reflash for #1019/#1023), then smaller items, Python->TS, refactor; move this plan onto main and retire lane fx-route-policy. >>> STEP 6 PR #1023 (2026-12-08): ready at 0dfb6176b (RESIDENT_MAJOR 4, RecordMask in SVC_ABI, BootSummary v3; MODS/FREE rows approved; device proof one-at-a-time done). Queue: #955, #994, #1022, then #1023; gate = plain test:all -- --wide (#1018 groups halves 4 at once). At merge: broadcast reflash (RESIDENT_MAJOR 4) to all sessions; then Part A DONE; move this plan onto main and retire lane fx-route-policy. >>> REFLASH MERGED (2026-12-08): #1019 (67da8ae52) = #999 tree squashed; merged on the green parallel device run (134 halves) + green host phase, Em approved; reflash heads-up sent to all sessions. NOW step 6 finishing in prebuilt-images (one emulator at a time). >>> STEP 6 READY ON HOST (2026-12-08): prebuilt-images feat/module-limit-64 re-applied on #999 fa00df132, MODS two rows done, host checks green; Em APPROVED step 6 boot snapshot (provider recs 8-11 -> 64-67, machines.dks 93,728 -> 94,768, fx.dks 52,292 -> 52,532); TODO after #999 merges: merge main, write goldens, device: select-many dn2/dt2, select-long dn2, menu memory frame dn2/dt2 (show Em the MODS screenshot), capacity dn2/dt2; then PR + gate. >>> #999 STATE (2026-12-08): gate runs: (1) red host tier, fixed; (2) passing but stopped by my mistake at fx-pages--dt2; (3) red on a pre-existing load-flaky host test (shot peer-frame-host compiles peer-audio inside 5 s), owned by the queue keeper (4c) with 10 similar tests. Queue: train 3, then 4c's flake fix, then #999 re-gates --wide on main (train 3 re-keys device halves, so mostly fresh), then train 4. On green: replacement same-tree PR on the new main (squash for commitlint; check diff vs gated tree), merge, reflash heads-up to d5, d3, d2, a4, eb, 8c. >>> STEP 6 (2026-12-08): Em chose B: merge step 6 as built (REC_CEIL 64; per-row tables LOADER/HeaderTables ~57 KB, files::JOBS ~36 KB, RT ~20 KB stay fixed inside the 512 KB system-package heap block, 466 KB used; no extra heap claim). Optional follow-up only if memory gets tight: three stacked redesigns (HeaderTables per selection row into records + boot-plan block; SDK Broker per-record clients; Session/manifest/pool arrays), and raise the package block if headroom is needed. Step 6 is uncommitted in prebuilt-images feat/module-limit-64 (patch backup jobs tmp step6-wip.patch); TODO after the machine pause: rerun select-many/select-long (PAGED_LISTS fix in admin_cmds), MODS row: Em chose TWO rows in the page style ("MODS ........ N" and "FREE ........ 512 K"), recapture digikit_memory frames for Em; Em approves the snapshot diff, merge main after #999, gate, PR. >>> UPDATE 2026-12-07 late: reflash PR #999 OPEN and queued (7th: after #992, #981, fix/integration-timeouts, #996, benchlock-slots, #998). Fixes finished (4acf29d5d settle in fit, 8a0f2c865 boot settle reserve; block ids +1 in goldens, asked Em). ON MERGE: post heads-up to d5, d3, d2, a4, eb, 8c: "resident layout changed (RESIDENT_MAJOR 3): merge main, then reflash; older lanes boot core-only". Then step 6 (REC_CEIL 64). Earlier note: >>> RESUME HERE (2026-12-07, account switch): Part A reflash PR (steps 4+5) on branch feat/boot-list-and-records-reflash, lane /Users/em/src/digi/lanes/fx-safety, PUSHED, no PR yet. Commits: 5d04445af steps 1-3 (alloc_tail, DRAINING column, selection folder + Tail codec + paged API, SEL_CEIL 64; device-proven); 35b59b3e1 merge of main incl. #997; bac69f2cb WIP = steps 4-6 (ModuleEntry 192 B in ModuleRecord 212 B, DKRT_INDEX, Views {state,boot_info,index}, BootSummary v2, RESIDENT_MAJOR 3, DSP ranges column DKRT_DSP_RANGES, SettleCtx pointer+count, SVC_ABI bump, 7 .dks rebuilt, host tools two-step reads) + an UNFINISHED review fix round. Steps 4-6 passed all named device targets before the fix round. Em APPROVED the boot snapshot (module blocks +ModuleEntry ~176 B, machines.dks +16, later blocks shift, boot info v1->2, unloaded keep small record); goldens NOT yet written. TODO to finish: (1) check what the fix round finished (git diff bac69f2cb^ bac69f2cb for settle_block.rs/live.rs/fault.rs/host readers): settle E_NOMEM propagated + counted in fit + boot reserves settle block first; write_hang uses ModuleEntries::get; host readers derive entries from the index, not ENTRY_SYMBOLS (16 names); (2) confirm seq-phase0 constraints (DKRT_MEM cells unmoved, boot claim order unchanged, codes 9/10 unused); (3) UPDATE_GOLDENS (approved diff; report anything new, e.g. a boot settle block); (4) one clean gate (test:changed incl. earlier load timeouts, affected static, layers, literals, objects-check, test-assembly); (5) measure Syntakt/DT2/DN2 container headroom; (6) device: live-services, reload, service-reload dn2 (+ a hang attribution test if any); (7) squash-free: replace the wip commit with a proper Conventional commit via a new commit on top ("fix(runtime): ..." + "feat(runtime): ..." wording) or rebuild the branch without force-push (new branch name) since wip subjects pass commitlint but read poorly; (8) PR, slot, merge; tell digitakt2-03 (seq-phase0 rebases onto it). THEN step 6: raise REC_CEIL to 64 (LOADS v3, MODULES paging, menu, CAPACITY rows) with a fact-picked device batch. Follow-ups: write-watch ranges from heap claim (remove dt2/dn2 xfails); peer voice slots memory-sized; device toml split; Syntakt + DN2 hardware session.
  STEPS 4+5 PROGRESS (2026-12-07): steps 1-3 of the PR committed locally 5d04445af in fx-safety (alloc_tail, DRAINING column, selection folder + Tail codec + paged API, SEL_CEIL 64; device-proven); steps 4-6 BUILDING (fresh worker) with Em decisions A,A,A: unloaded/failed rows demote to image-less records (E_NOMEM fallback); DkrtBootInfo rows kept as the C view filled from entries; PLANNED/INIT in boot-loop local rows until the end. PART A STEP 3 DONE (#980, #983, #985). STEPS 4+5 (Em approved 2026-12-07; design out/runs/extensibility/boot-list-reflash-design.md; decisions: v1 head + tail ref in flags so old runtimes load the first 8 and keep the tail; >8 while REC_CEIL=8 loads 8 and logs; refused-record OOM shows E_NOMEM; old get gives 8+MORE, old set refuses MORE; stale tail slot stays; SEL_CEIL 64) BUILDING in fx-safety feat/boot-list-and-records-reflash: alloc_tail, DRAINING column, selection folder + Tail codec + draft/tail file/boot list + paged API, ModuleEntry in records + resident index (RESIDENT_MAJOR 3), SVC_ABI bump, host tools; one reflash. Keep seq-phase0 constraints: no DKRT_MEM cell moves, boot claim order unchanged, refusal codes 9/10 unused. Then step 6: raise to 64. PART A PROGRESS (2026-12-05): step 1 #976 (46908478f, limits named by meaning, objects identical) and step 2 #978 (769f4099e, project list uncapped + summary cache fix) MERGED; #974 memaudit full-set fix MERGED. STEP 3 (Em approved 2026-12-05): design out/runs/extensibility/module-records-design.md — owners ModuleRecord / ModuleIndex / RecordBlock in package/records/, record at the tail of the module's block, one release site, HeaderTables owner; no reflash (resident 178 B/module moves in step 5); 0 generics/traits/dyn; decisions: ui part (2.2 KB) only for modules importing dk_workbench_register, image-less record OOM keeps code drops detail, retained slot reusable, Workbench fit counts record_bytes. PR1 MERGED #980; PRs 2-4 MERGED #983 (9e8295144: release_record, ModuleRecord 24 B at the block tail, ModuleIndex, RecordBlock; ui part only for dk_workbench_register importers; package bss -16.6 KB; +32 B per block). NOW PRs 5+6 (fx-safety refactor/module-records-complete): image-less records created in one pass after the boot loop, survivor fields (outcome, reasons, processors, sel_of_rec, log_name) placed, HeaderTables owner. Em 2026-12-05 switched to fewer larger PRs: PR 2+3+4 as ONE (fx-safety refactor/one-release-site: one release site, ModuleRecord/ModuleIndex, records into the arena, one device batch, Em reviews at end of step 3); then 5+6 together; then steps 4+5 together (boot list store file + reflash, alloc_tail); then step 6 (raise to 64). Pure refactors merge on static proof without device runs or per-PR review. FOLLOW-UP (2026-12-05): write-watch ranges (pk_dkrt.watch_ranges, tests/patchkit/test_patchkit_cmodules.py c-demo) assume the static arena; dt2 xfail since 86d1a894a, dn2 xfail added by c8 after #967/#969. Fix: read the watch ranges from the runtime's heap claim, remove both xfails. PENDING: #974 memaudit full-set fix queued behind c8 0.17; Part A PR1 constant split (fx-safety refactor/module-limit-names, uncommitted, objdiff identical) waits for 0.17 merge-in + Em OK. STATUS 2026-12-04 night: part B MERGED #973 (65ed10563). NOW: memaudit full-tier dsp fix (prebuilt-images fix/memaudit-full-dsp, PR, standing small-fix approval); Part A PR1 constant split, no value change, objdiff identical (fx-safety refactor/module-limit-names, uncommitted for Em). Lesson: TS moves must run the code once (#968 broke wb via a value import of an interface; fixed by #972). Earlier: STATUS 2026-12-04 late: #967 (DN2 heap) and #969 (static path removed; one memory model) MERGED; #968 dktransfer split MERGED. Part B (load scratch) uncommitted in package-from-need feat/load-scratch for Em's look: goldens approved and updated (machines 93,712, fx 52,292, lfo +48); capacity test reads reported free memory; device ✔ conformance, service-reload, live-services, shot st, capacity. A scratch-sized gap can remain below a module's record block (sized after init); the next load reuses it; arena::alloc_tail (top placement) rides with Part A's reflash. Pre-existing on main: memaudit full-set (full tier) dn2/dt2 "machines.dks has a DSP part, but this card runs with dsp:'zero'" — small fix PR next.
  1b. DONE (Em 2026-12-04, "it should be standardised"): DN2 runtime buffers onto the firmware heap like DT2/Syntakt (lane fx-safety, feat/dn2-heap-buffers, uncommitted for Em). Found because part B overflowed DN2 static PACKAGE_BYTES (393,676 > 393,216). Then remove the static path if no device uses it (follow-up list from the worker).
  2. SEL_MAX 8-module limit + load scratch memory (part B built, uncommitted in package-from-need feat/load-scratch, paused until DN2 is on the heap; drop arena::alloc_tail to keep no reflash): design out/runs/extensibility/memory-sized-structures-design.md. Part B (load scratch: service declares bytes from the module header, runtime lends one arena block per module load and frees it at commit/abort; Records part v2; fit counts it; ~9 KiB saved; no reflash) — Em agreed the shape; awaiting go. Part A — Em said GO (2026-12-04): memory is the only limit; per-module bookkeeping (~3.5 KB: Module, path, names, Enrollment, Loader.tables...) moves into each module's own arena block; a fixed index of 64 (~8 KB) — Em accepted 64 (index could grow on demand later); boot selection beyond 8 via a store file (no free sectors beside sel_a/sel_b); also widen DRAINING (u16, asserts ≤16) and MAX_KEYS (tied to SEL_MAX); peer voice slots (Syntakt voice_types=4 is our own arena split) go memory-sized too. Measurement: out/runs/extensibility/module-limit-measure.md; peer plan: peer-voice-pool.md. Order after part B: (1) split constants, no value change; (2) project module list paged, no silent drop past 8; (3) per-module records into arena blocks + index; (4) selection store file; (5) resident/SVC ABI bump + one reflash; (6) wire formats, menu, CAPACITY; raise to 64 with a device batch. Earlier note: Part A (module count sized from memory: ~95/62 files, resident major + SVC_ABI bump, DKSL v2, one reflash; ~50% confidence) — measure first, then go/stop. Latent bug: project module list drops past 8 silently (fix before raising).
  3. Peer voice slots as a ledger pool (Syntakt parity) — before the Syntakt hardware session.
  4. Split devices/*.toml by feature.
  5. Em's Syntakt hardware session (checklist in memory syntakt-hardware-check-at-end).
  Lower: 6. smaller plan items (DspHost owner name, orphan service take-down, DT2 srcpage merge, telemetry spans, flash budget per device); 7. Python dev tools to TypeScript, gradually; 8. split dktransfer.ts (may fold into the refactor).
  Tail: 9. general refactor pass, scoped first.
  Done in phase 3: fx send slots as ledger claims. Proof rule learned: run the full device tier at most once per PR at the end; afterwards prove only the failing targets plus the selection for changes since that run (DIGI_GATE_BASE=<that commit>).
  MAIN FALLOUT DONE (2026-12-04): #954 (c0b6cbd9e) + #957 (9d684938b, records sized from pools) MERGED; no known #948/#952 device failures left on main. PHASE 3 (2026-12-04): Em reviewed; 12 commits on ext/phase3-workbench (package-from-need) incl. flaky-test fixes; NOW: merge origin/main in, combined goldens (Phase 3 deltas only), safety-net --full, PR, then slot + merge. Older: #954 MERGED (c0b6cbd9e) fixing 14/20; remaining capacity dn2/dt2 + memaudit full set dn2/dt2 fixed by fix/records-from-pools (lane fx-safety, stacked; MAX_RECORDS removed, fixed arrays sized from device pools, Em approved snapshot machines.dks 96996 / fx.dks 52936 and fixed arrays now — ARENA FOLLOW-UP only if RAM tight, saves ~7 KiB, needs a service alloc import); phase 3 also gained option A: MODULES lists running services (INFO cap SERVICE_LIST bit 24), Workbench skips uploading running services. upload--dt2 batch flake passed to 3c. Older: f3 wide gate found 20 device halves failing on main after #948/#952; triage out/runs/extensibility/main-device-fallout.md; Em approved fix PR on branch fix/main-device-fallout (lane prebuilt-images; lane B work saved in jobs tmp lane-b-final.patch, combined into W): S1 capacity ceiling, S2 test builder pages per machine, S3 split full-m (phase 3 removes per-module max_records), S4 SEND_SLOTS back to fx Describe::cap (phase 3: send route as ledger claim), S5 dynfx -78 pool, introblank/bootscreen diagnose; proof test:safety-net --full; then f3 #943 reruns. PHASE 3 END (2026-12-03): lanes A+B+W combined in package-from-need (ext/phase3-workbench, uncommitted); Em APPROVED the boot snapshot change (machines.dks 95912->95288, fini/tick shifts, word f00->1000); light reviews DONE and fixed (runtime overlay live-start gate removed per Em: the project service binds itself on a live first start via live_job().phase and fails its own start with E_MISSING if the slot is unreadable; no new ABI import; refusalWord log mark; fit_pools fails loudly; poolOf; same-hash skip; dsp_bound renamed; docs). Deep review RUNNING; Em reviews package-from-need (git diff --staged) in parallel. ROUTE TO MERGE (Em agreed 2026-12-03): after the fallout PR lands: git merge origin/main into W (no rebase), narrow gate, update approved boot snapshot, proof = mise run test:safety-net -- --full, commit by grouping, one PR, slot, merge; then Em approves combined boot snapshot; gate, light review, device batch (project-reload/project dn2+dt2, project-boot st, live-services, conformance, Syntakt shot peer, capacity/menu pool tests, device scenario), deep review of the whole PR, Em review, merge. Merged on main meanwhile: #952 (hot-load + #948 regressions), #953 (cave-bound test). Boot snapshots move in lanes A and B (sizes, version f00->1000): combined approval at phase end. Older notes: PHASE 3 (lanes paused until #944 merges; then rebase onto main): lane A fx-safety ext/phase3-central (generated [[service]]/kinds/rules crates, services/* glob, generic flag in the service header, folder-proof fixture tests/fixtures/services/local-count + user modules: runtime 566 fns/275 data and package identical; open: move KIND_EFFECT/KIND_MACHINE out of runtime abi/keys.rs). Lane B prebuilt-images ext/phase3-capacity (CAPACITY v2 paged with limit kind, DkrtScan per-pool claims, menu MEMORY page all pools F/P/B/S, Workbench fit-pools.ts, old Needs fields + fit-vectors deleted, runtime 0.16.0; open gaps: voice-rows scale not in catalogue, service pools no title, map_entries not reported, dead cap_<kind> info words, core pool set vs plan, dkproto.py LIMIT_KIND, reload contract tests lost capacity compare). FIRST PHASE 3 ITEM (Em 2026-12-03): MERGED #952 (5105282b7) — repairs two #948 regressions (pluck/freqshift conformance -73; Syntakt machines refused: types pool on machine_type_rows, voice_rows claimed only by SHARC packs) and makes live loads start their services; DONE (a) refusal detail rule<<24|package<<16|arg16 (refusal_detail.rs, dk-session refusalDetail) and (b) two plain bugs fixed — dsp::check now accepts a DSP section whose owner is a startable hard need, PackageManager::load runs services_up when it brings a service up; analog and shot live-load on DN2 (dk:dev). NEXT: device test "live load starts the machines service" (DN2, DT2), Workbench (d), then project overlay approach for Em. Original item: hot-loading a module's services must work — diagnosis out/runs/extensibility/live-load-diagnosis.md (main and PR identical): (a) LIFECYCLE check-end refusal detail names the refusing package/service/rule (now 0); (b) machines service cannot be started live on the device (E_MISSING -73 at check while machines is down; host fakes accept; device state not modelled) — trace Loader::live_check_load / Rt::check_fit on device and fix; (c) project service E_BOOT_ONLY -45 by design (live_brings_up_overlay, loader/live.rs:119) — make the settings-overlay hook live-safe; (d) Workbench: install a module's needed services with it, exact message per code (-73 vs -45; today both say "a service starts at boot"), Files tab library includes .dks/.dkport (transfer-backend.ts:127 skips them). Also Phase 3: machines State carry of sticky map + parked MISSING numbers across a service reload; DN2 page rows onto PlatformTable; then phase end (merge lanes, gate, light review, device scenario, deep review of the whole PR, Em review, merge) and Em's Syntakt hardware session.
  Working rules (memory review-each-phase-uncommitted): one merged review per phase, lanes uncommitted until Em OKs, narrow gate + objdiff + light review before Em; integration selection piece by piece; merge slot via digitakt2-3c; goldens need Em approval with diff summary.
- EXTENSIBILITY DESIGN (Em, 2026-12-01: active, design before code): Em's 3-layer model — runtime offers generic platform tables + claims ledger + planner and names no service; every service owns one concept, declares resources with limits from [limits], exposes ONE uniform shape (describe, claim/release, attach/detach, query, lifecycle+State); modules declare service deps and needs (platform requires in the same model); a new service needs no runtime change. Facts: out/runs/extensibility/facts-sites.md, facts-services.md (main tree, ignored). Architect (Fable) drafting out/runs/extensibility/design.md → docs/plans/extensibility.md after Em agrees; First draft reviewed (4 blocking: sticky/held rows, quiet-wait retry, task-read idle rules, additive-header premise). Em decisions 2026-12-01: v4 header (rc3-header-table-v4.md) + platform needs as the single format; (service, local kind) records, names from the catalogue; table logic in the system package; menus report-only; project-event/page tables at second consumer; Query part in the contract now (shortcuts list-bindings for a future shortcuts manager), module import later; switch user names outright (uses keys, builder pattern, type=service rename); scope through the new-service proof with platform needs early; fixture-first contract tests, real services migrated on host tests, one device batch at the end, ~3 PRs over 2 lanes. Revision 2 done and trimmed to core phases 0-3 by Em (deferred: DSP section v6/part v2, CAPACITY v2 wire, service live reload, project-event/page tables, ProcessorPart fold); out/runs/extensibility/design.md (600 lines). Second review done (est. ~30 working days, 22-46). Em review rule: stop after each phase, no commits, Em reviews the lane (package-from-need, branch ext/tables-core, uncommitted: design doc + Phase 1a dkrt-tables/Retiring + review fixes and owner map in progress). Phase 0 facts in out/runs/extensibility (readers verified 17V/3C/4O; open: ObRequest/ObRpc/ObAutomation workers + SampleLoader readers, DT2 second irq reader, st park facts draft needs [V]). Main changed: #905 — test-device-all--* targets gone (use test-device--<file>--<dev>, DIGIKIT_TIER=full). Then Em sign-off, commit as docs/plans/extensibility.md, phase 0 prep (fix stale dist/patchkit, 3-device size baseline), phase 1. Syntakt session to be asked about flash plans and resource needs (Em to name the session). Key facts: resource pools empty (manifest resources unused), fit hard-wired to 5 kinds in 4 places, services share Provider lifecycle but differ in public shape, platform requires checked only by patchkit, capacity has no single source.
  - MENU OWNER STAGE 2 (Em, 2026-12-01: started; extensibility revisited after). Design from a static firmware read [D] on dt2/dn2/st: core/ui drops its view reference through the firmware's own `cf.string.fn.shared_ptr.release` (DT2 0x40197d26 / DN2 0x401883ac / ST 0x4016dfac; arg &sp.ctl; use-- then dispose -> View deleting dtor via the +0x38 thunk; weak-- then destroy); the view manager's sweep (DT2 0x4011c36c, next UI tick after close or next key) releases through the same function, so either order is safe and the last drop frees the view. The view owns its MenuItems (shared_ptr vector freed by Menu::~Menu); core/ui never frees items. Plain allocations (dk_ui_menu m, panel pm, m->rows, pm->rows, m->sp) go back via `cf.mem.fn.free` (DT2 0x4011eb5a / DN2 0x401204ce / ST 0x401038d6); g_parent is shared and stays; m stays as a tombstone because core menus' submenu rows may still point at it. Owner verb `retire` replaces `leaked`: detach as today, queue pending; on each ui poll when use_count (ctl+4) == 1 release the view then free the plain allocations; a never-opened menu releases at once; no timeout; anchors optional with the leak fallback; core/ui added to both anchors' users. Branch ui/menu-retire (lane prebuilt-images; pushed; head 146408878; reviewed, review fixes in: leaked/stuck events, overflow test). Device targets: core/runtime-tests:test-device--reload-menus--dn2 and --dt2 (heap-return record: 3 opened cycles lose at most 3x64 B of tombstones, 3 never-opened cycles leave the heap equal; waits on heap-monitor samples). Device proof next window: heap returns after N reloads of an opened and a never-opened menu (debug heap monitor), no fault after the sweep for list and text pages, plus the DN2 menu-leak measurement before/after (out/runs/menu-leak/menu-leak.mjs).
  - Test levels on main (test-refactor session): `mise run test` unit, `mise run test:integration`, `mise run test:e2e`; `mise run test:all` is the merge gate; merges run device tests on DN2 only (#828; named targets keep every half); test files, docs and project.json are no build inputs (#821); CI installs rustfmt and wasm32 (#825).
  - Rules in force: propose before acting; device targets named in an approved brief are pre-approved (check no other device workload first); settle the design shape before a worker starts; one review per PR including test helpers; stack dependent PRs and batch device runs; fast-forward before scouting; run `mise run test` without built artifacts in mind (unit level must not read dist/); one device workload at a time; checks run in this session's lanes; device tests chosen by the facts a change must prove; every new branch or lane starts from the latest origin/main and open branches are rebased (or merged if already pushed) onto it before device runs and the PR; every brief runs `node tools/nx/device-literals.mjs`; harness changes also run `mise run test:integration` (#845 broke regression:test-host-integration); check the test-refactor session's open PRs before touching tests/regression/runtime or packages/test-support; run `node tools/nx/rig-preflight.mjs <targets>` before every device window; device runs as one batched nx run per window, coordinated with the test-refactor session; stacked work lands as one PR; standing approvals: firmware target-key literal +1, harness fix rounds our runs expose, small review fixes; merges only on CI's exit code; rebuild and commit runtime/service objects before merging source changes; before a PR run static checks of every affected project (`pnpm nx:pilot affected -t lint,typecheck,check,fmt-check`) — #886 broke @digi/web:check (fixed by the test-refactor session); after a batched device run confirm each named target's own ✔ line (nx run-many skips projects without the target); confirm every stack part is an ancestor of main before calling it merged.

- Em DECIDED (2026-11-28, simplest/fastest path): DSP through hosts PARKED after B1 (branch dsphost/b-voicehost pushed: Rust package part spike passes, host crate skeleton, VoiceHost 1.0 header; DT2 golden question parked with it); F1-F3 resume only after SHOT plays on Syntakt; F4 cut. fx/machines service FILES need a restart to update (RESTART TO LOAD); machine/effect MODULES load/unload/reload live as today. Limits done host-side (limits/device-data 88473c3b2: machine_types, machine_pages, shortcut_bindings in [limits.max] via patchkit gen; one selection size; 'Loaded modules' + 'Voices' rows); MAX_MODULES from [limits.max] too (no image word). Lane 1 stack targeted route: 19/20 pass (park-gate reload set 7/7, changed files 12/13, smoke); fx-track-route DN2 send-gain test fails (added_factor -0.475) after the batch 3 trim + second-send extension: fixing the test (lane 1). Stack MERGED as PR #782 (9f409bb9b; park gate owns the wait, quiet flag, device-suite batch 3 + consolidation; main green after merge). Open: two send effects on one bus change DN2's send-gain measurement (cause not isolated). Limits MERGED as PR #784 (39b6a1ec5; smoke 93/0, capacity DT2/DN2 pass; main green after merge). THIS PHASE DONE. Two send effects on one bus change DN2's send-gain measurement (not isolated). Remaining this phase was: merge lane 1's stack; one bounded device run for the debug+listen hang; limits as device data (+ capacity labels); then stop and reassess (platform tables, concept folders, RC-D = next phase, optional). Hand-offs for later: services/samples implements DspPart (needs the Payloads part when C2 lands); non-DSP peer-audio forks in machines (apply.rs:219, assign.rs:61, registry.rs:81) come with the machines switch.

Update this block whenever the state changes; keep it a current summary, not a log. Plan file: `/Users/em/src/digi/lanes/fx-route-policy/docs/plans/runtime-contract-and-lifecycle.md` (lane A worktree).

**Current state (2026-11-28).** Full history, with agent findings and run details: [logs/runtime-contract-history-2026-11.md](logs/runtime-contract-history-2026-11.md). Run artifacts live in `out/runs/` (design files named below).

**Merged (PR numbers)**

- RC line: RC2s #726, RC3 #728 (services on the provider contract, Owner guard), E2 #733, E1 #739, RC4 #740, RC5a #741 (+ slices #734, #737, #738, #735), RC5b #745 (ownership-based test selection), selection fix #742, fx-dt2 option A #746, design quick wins #749, device flake fix #750. RC6 closed; size numbers are in section 14 and the RC0 baseline.
- Hot reload slice 1 and live ops: task-parked installer + masked row shift + live service discovery #751, DSP take-down wedge fix #752, SETTINGS list rebuild #753, slice 1 (service reload with guard) #754, RC3m settings page #755, `dk_ui_choice_at` + batch A #758.
- Hot reload slice 2: State family (project and local-ping carry state across a live reload) #773; DSP-through-hosts part A (PAYLOADS tag, Payloads part, manager Pending, RtHost payload walk) #774; main fix after it #778.
- lfo redesign: core/lfo-table (FNTAB repoint, resident stubs, no IPL-5 service code), lfo 0.9.0, reloads live without guard #770.
- Transfer UI (live Load/Reload/Unload per row, storage bar, orphan warning) #761.
- Test infra and selection: Nx package-inputs fix #759, sdkgen index fix #760, menu stale fix #765, module-path split #766, batch 2 #769, LIFECYCLE events (stack A, slice 2 S1-S3) #767.
- Device-suite batches: batch 2 (#769) merged; batch 3 (fx-track-route, fx-kit fold, file-write-cut sweeps, usb-fast host C test) and phase 1 consolidation are done host-side, unrun on device.

**In flight (lane: branch: state)**

- lane 2, `fix/milestone-c`: fix batch part 1 (run.usb per-call hang guard, project-reload test, lfo host table per thread, HookRecord UnsafeCell): host done; device runs and the debug+listen lfo verdict pending.
- lane 3, `fix/park-owner`: fix batch part 2 (gate returns `Busy{task}`, one park-wait owner, quiet as an operation flag): host work, fixture `[targets]` removed.
- lane 1, `test/batch3`: batch 3 + phase 1 consolidation + lost-facts restore; one stacked gate with fix/park-owner after fix batch part 1's gate. One device workload at a time.

**Approved decisions that still govern**

- State part A1-A3 / P1-P3 (Em, 2026-11-27): A1 State part tag 7 + patch bump; A2 `import(None)` on mismatch, the service decides; A3 one log kind carried/dropped; P1 first live load of project keeps E_BOOT_ONLY; P2 stock path briefly during fx/machines swap; P3 unsaved project edits carried in RAM, never autosaved.
- lfo E1-E7: 15..127 stay RAND; empty/unloaded/reloading plays stock sine; N=8 `[limits] lfo_waves`; held value 0; old lfo.dks plays sine on a new image (release note); smoke golden re-record OK if frames equal.
- DSP-hosts H1-H8 as recommended (design: out/runs/hot-reload/dsp-hosts-design.md): dispatch moves to the host; host ColdFire code as a Rust package part (fallback flashed C, after a link spike); VoiceHost requested-type semantics; SVC_ABI change once at C2; CAPACITY layout kept; DSP modules repacked, no dual path; placeholders re-parked across a machines reload; FxHost 1.0 after reading the fx row code. Order F1 -> F3 -> F2. Lean plan: A, B ~1 d (hard checkpoint: byte-identical SHARC memory + test/sine reload), D ~0.5 d, C ~0.5 d.
- VoiceHost 1.0 and SampleStore v1 are agreed with the Syntakt session (their `syntakt/peer-dsp`; no host-held pointers into service/module memory after a call; retire may answer LOADING; machines voice.rs fills param ranges and `dsp_cost_voice` from records and `[uses]`, and `owner` = the consumer record id (appended to dk_voice_install; valid only while installed, dropped when retire returns OK; 0 reserved for the service's own silent types); SampleStore keys pools by owner). SampleStore is our F4. Agreed (2026-11-28): one [[info]] `dsp_host` table per device with versioned nullable parts (voices, samples, effects); services never branch on its `kind`; magic 0 until every offered part is ready; F1 looks up dsp_host.voices; the SHARC host publishes voices (later effects), samples NULL.
- Device suite: fixture matrix (one canonical fixture per contract feature x firmware fact; real modules keep only facts unique to their firmware path; logic down to unit/assembly; matrix.md, audit-2.md in out/runs/device-suite/). Deletion review rule: adversarial review of every deletion; Em decides objected ones. A device failure the host could have seen is a missing assembly case.
- One device workload at a time; gates in merge order; no routine `test:full`; stack each milestone into one gate; disk >= 55 GB free.
- Milestone review rule: a reviewer runs the design and test-layer review at every milestone merge before the next family. Design bar: every worker and reviewer brief points at `out/runs/design-bar.md`; agent brief template: `out/runs/agent-brief.md`.
- Extensibility (Em, 2026-11-27): no arbitrary per-service limits; the platform owns each firmware site once and dispatches through tables it owns. Order after DSP hosts: PLATFORM TABLES (one stack, one image change, one gate; static facts first, out/runs/design-audit/platform-tables-facts.md): TypeMap, PageTable, ProjectEvents/KeySubscribers; keys, PageTable, TypeMap, project events ranked HIGH to LOW and the last may drop; then limits as device data, concept folders, RC-D.
- Capacity displays read one source (CAPACITY / dkrt_capacity), never a copy. Fix in the "one capacity source" step: 'Modules' becomes 'Loaded modules' with the limit from `[limits] modules`; workbench and menu show the same row set; fold SELECTION_MAX, MAX_TYPES/MAX_PG, MAX_SHAPES, MAX_BINDINGS and stage bytes into `[limits]`.
- RC2c orphan take-down: a service stays up only while a loaded module needs it, at boot and live; discovery brings it back on a later load. Tests: graph unit test + one device test.
- Golden/snapshot approvals: a worker never updates goldens, snapshots or PCM pins without Em's approval (S4 incident); PCM pins come from a numeric report.
- Transfer design: services never rows (deps popover with per-service [Reload]); capacity hint only on right-pane [Load] rows; no "won't fit" on the install pane.
- Standing merge OK after a green gate and clean reviews, except pins, sound, ABI, objected deletions; lean review; workers Sonnet; never `git stash`, never `pkill`.

**Next (in order, rough agent time)**

1. Stacked gate: fix/milestone-c device runs, then fix/park-owner + test/batch3 (~1.5-5 h, load-bound), review of each, merge.
2. DSP through hosts part B: Rust-part link spike, then F1 SHARC voices via VoiceHost on test/sine (~1 d, checkpoint on byte-identical SHARC memory), runtime minor bump with B3.
3. Part D FxHost (~0.5 d), part C deletion of DspPart/DspSec/Job/package/dsp, SVC_ABI change, ledger fit (~0.5 d); RC2c orphan take-down; fx/machines then reload as normal closures.
4. Platform tables milestone; one capacity source; limits as device data; concept folders (8-10 h, image bytes change); RC-D.
5. Between milestones: device-suite reduction toward ~15-20 min full rerun (phase 2: shared boots); instrumentation stack (G1a-G4, SDK trace).

**Open items and bugs**

- debug module + `rt.listen()` hangs a closure reload; maybe the `run.usb` 30 s wall bound (fix batch part 1 has the per-call guard; verdict pending).
- 'taking down' is not reported in health or the boot record (STATE_UNLOADING never reported; protocol change; goes with the capacity/health step).
- shot-dn2-audio: DN2 level drop, pre-existing on main, parked (bisect for Em).
- owner-step device test failing (RC5b fixed it once; re-check on current main).
- gate-fx-dt2: stock-image oracle tf-br-22 snd[64]=38 vs 22 (not RC4/RC5a); fx-kit-persist DN2 PCM shift flaky under load; card-disk flaky under load (event waits).
- Backlog: lfo image_table dead code, project Pending cast, DF-S2 single outcome, exhaustive tick match (changes bytes), voice-start alignment for flake tolerance.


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

- Em ADOPTED gate policy B (2026-11-28): every change runs unit/assembly/host checks + the device tests of the touched runtime area (map in Nx) + smoke; the full device suite runs at each milestone merge. Area map being built (lane 2, nx/area-map): no full-suite fallback (Em): every runtime source file is classified as data: a firmware-facing area (mapped device tests) or host-proven (smoke only; proof = unit + test-assembly with fixtures); a check fails on an unclassified file; built (f46ed1b93: install.rs 36 -> 11 files + smoke); review: blocking hostProven leaks (build/**, abi device-layout files, include/**, sdk on-device paths, Cargo -> explicit whole-image area), first-match -> union, dangling check on the real graph, missing tests per area; fix round done (65872692c, 7b04738f2: profiles.rs moved to platform-seam); MERGED as PR #780 (824eb545c), main green after merge; until then the orchestrator names the targeted route per change. Speed/token rules: one worker per family (units in sequence), reviews per family + milestone, agent brief, short reports, batched plan updates.
