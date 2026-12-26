# Extensibility: finish RC3, one owner for rows, limits from real sources

Status: rewrite of 2026-12-01 for Em's approval; it replaces the patched revision of the same day. Lane `package-from-need` at `bfdbfbb68` (Phase 0 facts recorded, Phase 1a crates committed). Nothing was built or run for this revision.

Evidence: a plain `file:line` was re-read for this revision in the lane. **[D]** = carried from the previous revision or a fact file, not re-read. **[V]**, **[C]**, **[O]** as in `docs/findings/`. The Phase 0 facts and the classification of every limit are in two findings files ([184-extensibility-phase0-facts.md](../findings/184-extensibility-phase0-facts.md) and [185-extensibility-limits.md](../findings/185-extensibility-limits.md)); this plan cites them and does not repeat them.

This is not a new architecture. Packages (`.dks`, `.dkm`), the `Provider` lifecycle and its parts, manifest hooks with the generic installer and port data, records, and the planner all stay. The plan finishes the half-built RC3 work and removes duplication.

Payoff: a new service or resource costs no runtime, SDK-catalogue, patchkit or Workbench source edit. A stopped service cannot leave a row pointing into freed memory. Row writes become host-testable through one seam. Every limit a person meets is listed with its reason. Confidence: 60% for Phase 1, 50% for the whole (section 13). Stop points: after Phase 1 (contract proven on fixtures) and after Phase 2 (services migrated).

## Core rules

Stated once; later sections apply them.

1. **From the card, only a service hooks the platform.** A service declares hooks in its manifest on sites the port file lists. The generic installer applies them and restores them at unload. Nothing is flashed for a service; a new site is port data.
   - Exception: the platform's own flashed modules (the runtime entry hooks, core/input's key walker, core/ui, usb, storage) are the platform, not users of it [D, `facts-sites.md` 1a].
   - Exception: a flashed pass-through stub exists only where a site must work before the card is read or with no service. Today these are core/rows `dispatch`, Syntakt `gain_index` and `track_type_store`, and the DSP slot stubs. DN2 `frametype` is the one candidate (open item O3).
2. **Modules get resources only through services** (items and claims on a service's pools).
   - Exception: platform needs and imports (usb-fast requires core/usb-bulk).
   - Exception: the sample pool, reached by the `dk_sample_pool_*` calls, not by item and claim.
   - Exception: the core pools (memory, DSP time, module records).
   - Exception: menu and settings rows, owned by core/ui.
3. **Each resource type a module claims belongs to exactly one service.** A firmware table is owned by the platform and has one holder service.
   - Exception: a platform shared table (`key_subscribers`), whose rows several services claim. Modules never claim it.
4. **No arbitrary limit that a module or user meets.** Each such limit is a firmware data format, a physical limit, a device memory budget, or a firmware slot count that a platform shared table or a service hook replaces. Every pool reports which.
   - Exception (Em): internal implementation bounds (`PARKS_MAX`, `info_max`, loader tables and the like) stay documented constants with a reason. The limits findings file lists them.

## 1. What stays, what is finished, what duplication goes

| | Today | This plan |
| --- | --- | --- |
| Stays | Packages, `Provider` and parts (`runtime/core/abi/src/provider/contract.rs:9-42`, `parts.rs`), manifest hooks, installer, port files, records, planner, `PackageGraph`, reload as "closure down, closure up" | unchanged |
| Finished: ledger | `ResourceLedger` and its edges exist (`runtime/core/lifecycle/src/manager/resources.rs:30-171`) but the manifest gives no pools and no wants (`runtime/core/src/rs/src/package/lifecycle/manifest.rs:123-133`) | pools and claims from header tables; one admission path |
| Finished: resources | `[[service.resource]]` is parsed, not packed (`packages/patchkit/src/service_resource.rs:1-2`) | packed as RESOURCES; modules' USES derived |
| Finished: header | versions 1 to 3 picked by content (`packages/dkheader/src/keys.rs:6-14`) | v4 only, as approved (`docs/plans/rc3-header-table-v4.md:60-76`, `:119-126`) |
| Finished: platform needs | `CoreApis` meets every handle-service name, whether or not the image has the module (`manifest.rs:42-59`) | `PlatformSet` from the image |
| Finished: Query | part exists, no service adopts it [D, `facts-services.md` 1.2] | contract op `Q_LIST`; shortcuts first |
| Finished: catalogue | `sdk/sdk.toml` lists services, kinds, resources and capacity kinds by hand (`:2123-2196`) | generated from the manifests |
| Duplication: row owners | owner arrays in each service (`MACH_OWNER` (gone), `param_owner`, `page_owner`, the lfo shapes owner, the key slots) [D] | one `PlatformTable` |
| Duplication: capacity | three disagreeing copies per limit (image word, generated constant, service constant) [D, `facts-sites.md` 3] | one source per pool |
| Duplication: fit | `fit::Needs`, `take_fit`, `Reason::Fit(u8)` (`runtime/core/abi/src/plan.rs:20`) beside the ledger | ledger only |
| Duplication: site owner check | `Reason::DuplicateOwner` for a kind, slot or hook site (`plan.rs:15-16`, `:33-34`) | capacity-1 pools in the ledger |
| Duplication: machine list | 6 entries (DT2) and 5 (DN2) steer one private firmware build [V] | one hook on the list getter |
| Duplication: capacity report | `Describe::cap` per kind (`parts.rs:143`), `[capacity.kinds]`, `cap_*` image words | ledger report; CAPACITY v2 |

## 2. Decisions

| # | Decision | Reason and evidence | Changes if |
| --- | --- | --- | --- |
| A | Header table v4 is the only format, with three additions: NEEDS flag bit 1 (platform capability), RESOURCES `limit_src = 3` (table) with the limit kind in the reserved byte, tag 17 LABELS | Em's v4 decisions; no v4 item layout changes | the boot capture cannot hold the wider tables (`keys.rs:61`) |
| B | Everything a module brings to a service is an item keyed `(service hash, local kind)`: a record (DKRG v2), a payload (already so keyed, `keys.rs:39-41`), a DSP group (deferred, X1) | one identity and one claims rule | X1 is taken up |
| C | `Provider` and the parts stay. One SVC_ABI bump in Phase 1 carries the table verbs, `Query` with core access, and `declare` reporting only `init` pools | every `.dks` is rebuilt for v4 anyway | never |
| D | One owner, `PlatformTable` (crate `dkrt-tables`, in the system package), holds the life of every ColdFire platform-table row and performs every write. Services keep no owner arrays. **Exception:** DSP rows (`fx_slots`, `voice_rows`) stay on today's `DspPart` code (X1) | Em; DSP rows publish in steps after the code is acknowledged (`parts.rs:63-83`) | X1 is taken up |
| E | Holder rule: a table has one holder service; a table flagged shared is a pool of N rows that several services claim | Em, 2026-12-01 | never |
| F | A row points only at service or platform memory. Module load and unload therefore pause no task, and a module's rows are free at once | `facts-row-pointers.md` [D]: no row field points into module memory | a row field is found that points into module memory (case T5 refuses it) |
| G | Every row write is masked and published last, through the table | the MIDI input task (p7) and interrupt readers cannot be paused [V] | never |
| H | On service stop the table rewrites the service's rows to platform-owned vacant values (`remove_owner`). The service's memory is freed after a bounded grace of UI passes. A row that never settles retains the package. State `Retiring` | Em; a stopped machines service leaves dangling row pointers today [D] | never |
| I | Hooks stay in service manifests. A hook site and a slot are platform pools of capacity 1 in the one `ResourceLedger`. `DuplicateOwner` and `E_PLAN_OWNER` go; a second claimant gets `Short` naming the holder | Em; one refusal path | never |
| J | Narrow sites: one hook on the machine-list getter replaces the list entries; DT2 `srcpage` merges into `source_draw` | `hook-map-verify.md` [V] | the getter hook fails on a device (O4) |
| K | The fx page and kit-tail data is **not** a new platform table. The nine fx hooks stay service hooks over tables the fx service fills. Page tables wait for a second consumer (X3). No reflash in Phase 2 | fx is the one consumer; the data is several arrays of different shapes, not one row table [D, `hook-map.md` 4] | a second service needs effect pages |
| L | Ledger: pools `(owner, name)` in two layers (platform, service); limit sources `number`, `profile:`, `init`, `table:`; one planner pass; `Reason::Short(service, name)` | v4 section 3(b) | never |
| M | Rule 4 with one sizing story (4.4): table capacity is device data, reserved in the image; nothing is sized from the catalogue or from the set of services | folder proof: adding a service changes no system-package byte | measured budgets do not fit (O1) |
| N | A platform capability is named by its platform module id; the image lists the applied set in `platform_set`. `patchkit apply` keeps its own closure loop (`packages/patchkit/src/apply.rs:208-249`) and only writes the two new info entries | Em decision 1; the patch-time graph and ledger had no phase and no user | never |
| O | `patchkit gen` writes one catalogue from the manifests; binaries hold hashes; LABELS carries the 4-character device text | Em decision 2 | never |
| P | CAPACITY v2 in Phase 3: every pool, names from the catalogue, the limit kind. Phases 1 and 2 fill the v1 wire from the ledger through a generated kind-to-pool map | v4 decision 3 | never |
| Q | `Query` is in the contract now (`Q_LIST`, shortcuts list-bindings first). The module import `dk_service_query` is added when the first module needs it | Em decision 6 | never |
| R | User-facing renames (`[uses]` keys, builder and import names, `type`) land in Phase 1, so a module card breaks once | Em | never |
| S | Menus keep their own retire code and only report (4.5) | Em decision 4 | never |
| T | A retained package shows as unloaded with "memory retained until restart"; the MEMORY page counts its bytes as used | Em | never |

Deferred, each as-is meanwhile:

| # | Deferred | Meanwhile |
| --- | --- | --- |
| X1 | DSP section v6, DSP part v2, DSP rows in a table owner. When taken up: one `DspHost` owns placement, linking, quarantine and the idle rule, with thin per-kind adapters (voice, fx, Syntakt peer) | today's section, `DspPart` and `DspState.phase`; a closure with a DSP part refuses reload (`runtime/core/src/rs/src/package/lifecycle/reload.rs:34-41`, `:70-72`); a new service with SHARC entries needs a core edit |
| X2 | Done 2026-12-27: a service that nothing needs leaves at the end of a live change if it answers `can_leave` and `can_stop` ([ARCHITECTURE](../ARCHITECTURE.md) "Package lifecycle"); `machines` stays until it can tell that no kit of the project holds a type of ours, `fx` until the effect values it holds are kept with the project | `project`, `machines` and `fx` stay up |
| X3 | Project-event tables and page tables (fx page data, DT2 type-page data) | service hooks; built at the second consumer |
| X4 | Folding `ProcessorPart` (`parts.rs:191-212`) into `Payloads` | `ProcessorPart` stays |

Rejected, one line each:

- Additive header changes beside v3: a runtime MINOR refuses older files anyway.
- Global hashed kind ids: v4 keys records by service and local kind.
- A flashed C table component per platform module: about 1 KB per device, a C harness per table, and the lifecycle could not enforce the stop rule.
- Pausing every reader before a write: p7, interrupts, the Ob workers and MidiAsync cannot be parked usefully [V, C].
- Moving machine and fx hooks into flash: a new site would need a reflash and the card would not own its sites.
- A `fx_pages` platform table now: one consumer, and it would need a second reflash or more Phase 1 flash work.
- A fixed `ROWS_MAX` array per table in the system package: it caps a table below its format ceiling and costs bss in a nearly full block.
- Sizing runtime arrays from the catalogue: adding a service would change the system package and break the folder proof.
- `PackageGraph` and `ResourceLedger` inside `patchkit apply`: its closure loop already orders `requires`.
- Counting service-held rows in the ledger: they cache a sticky number; a claim would double-count at takeover.
- Porting `menu_owners` to `PlatformTable`: Em decision 4.

## 3. Layers and interfaces

```
 L4 modules (.dkm)   NEEDS, USES, KEYS; items; typed imports
        | A: items + imports + query          | P: header table -> planner verdict
 L3 services (.dks)  manifest: resources, items, exports, hooks, fills, requires
        | B: ProviderRow parts (runtime calls service)   C: CoreApi + table verbs (service calls runtime)
 L2 runtime core     PackageManager, PackageGraph, ResourceLedger, PlatformTables, MemoryFit, Installer, PlatformSet
        | T: table descriptors and platform_set through the image info table
 L1 platform         one descriptor per table; requires; [limits]
 L0 firmware
```

Free rows of the platform tables are built at boot in RAM from each table's gap row (section 4.3); the flash holds the descriptors, one gap row per run of identical rows and the info entries.

### 3.1 Header table v4 (P)

| Tag | v4 item | Note |
| --- | --- | --- |
| 1 NEEDS | 12: name hash, min version, flags (bit 0 hard, bit 1 platform capability) | addition: bit 1 |
| 2 USES | 12: owner hash, resource hash, count | v4; the owner is a service or `core` |
| 3 KEYS | group: service hash, local kind, n, keys | v4 |
| 4 KINDS | 12: local kind, length, handler entry | v4 |
| 5 to 7 | SLOTS 12, HOOKS 8, EXPORTS 8 as written today (hook word, `keys.rs:90-103`) | v4(c) is in code |
| 8 RESOURCES | 24: name hash; limit value; `limit_src` u8 (0 number, 1 profile key, 2 init, 3 table name); aggregate u8; `scale_src` u8; limit kind u8; scale; draws-from owner and resource hash | additions: value 3, the kind byte |
| 9 to 16 | PROVIDES, BIND, FW, FWNAMES, SITES, CALLBACK_ORDER, SERVICE_IMPORTS, PAYLOADS; each valid by role, not by version | tags at `keys.rs:64-81` |
| 17 LABELS | 8: name hash, 4 ASCII characters | addition |

`[limits.format] table_version = 4` (today 3, `sdk/sdk.toml:2239`); runtime 0.14.1 to 0.15.0 [D]. v4(d), the Settings part, is not adopted.

`Reason` (`plan.rs:8-21`) becomes `NeedVersion`, `NeedMissing(hash)`, `UnownedKind(service, kind)`, `DuplicateKey(service, key)` and `Short(service, name)`. `Short` replaces `Fit(u8)` and `DuplicateOwner`. Its two words are the pool's name hash and one service: the owner of a service pool, or the holder of a platform pool. Both mean "the service that has what you lack". `detail()` keeps two words (`plan.rs:46-60`), so LOADS v2 keeps its layout. The status stays `E_PLAN_FIT`.

### 3.2 Runtime and service (B, C)

In the one SVC_ABI bump of Phase 1:

- `Provider::declare` reports only pools with an `init` limit, and `declaration_matches` compares only those. Today it requires equal counts (`resources.rs:60-69`), so `MAX_RESOURCES = 8` (`runtime/core/abi/src/provider/declarations.rs:5`) would bound every pool of a service.
- `Query` gains core access like the other parts, and the contract op:

```rust
pub trait Query<C: CoreApi> { fn query(&self, core: &C, op: u32, req: &[u8], reply: &mut [u8]) -> Result<usize, Status>; }
pub const Q_LIST: u32 = 1;   // ops 1..=0xff belong to the contract; a service's own ops start at 0x100
// request: u16 local kind (0: every kind), u16 cursor (0: first)
// reply:   u16 next cursor (0xffff: end), u16 n, then n items:
//          u32 key, u16 local kind, u16 body bytes, u8 consumer (package id + 1; 0: held by the service), 3 reserved, body padded to 4
```

- `Describe::cap` (`parts.rs:143`) stays until Phase 3 for kinds that are not pools yet. `describe` and `table_check` stay.
- `DspPart` stays at version 1 (X1).
- `CoreApi` gains the table verbs below. The card imports `dkc_table_*` are generated from `sdk/sdk.toml`.

| Verb | Effect | Refusals |
| --- | --- | --- |
| `table(name)` | a handle for the calling provider; only inside `start_in`, and only when its admitted plan claims `table.<name>` | `E_MISSING` |
| `table_info` | capacity, first number, columns, leased, held | |
| `table_add(consumer, key, row)` | lease the first free row | `E_TABLE_FULL`, `E_EXISTS` |
| `table_add_at(at, consumer, key, row)` | lease row `at`: free, or held by the caller (taken over with no vacant state between) | `E_BUSY` |
| `table_hold(at, key, row)`, `table_hold_free(key, row)` | a service-owned row with no consumer (a placeholder for a saved number; a subscriber) | `E_BUSY`, `E_TABLE_FULL` |
| `table_park(at, row)` | a leased row becomes a held row with the service's bytes, at once | |
| `table_put(at, column, bytes)` | rewrite one column | |
| `table_release(at)` | vacate one row | |
| `table_row(key)`, `table_consumer(at)` | lookups; `table_consumer` is one byte and callable from any task | |

A service has no other path to a row. In host and debug builds a write refuses a row word that points into a module's memory (`E_PTR_RANGE`): names and descriptors are copied into service or platform memory at attach. A service no longer parses an info layout: `key_table.rs`, the `key_abi` copy, `services/lfo/dks/src/image_table.rs` and the `rows_info` capacity words go [D].

### 3.3 Platform to runtime (T)

```c
/* sdk/include/dk/platform/table.h */
#define DK_TABLE_MAGIC 0x444b5054u  /* 'DKPT' */
enum { DK_READ_TASK = 1, DK_READ_UI = 2, DK_READ_ABOVE_UI = 4, DK_READ_IRQ = 8 };   /* the CTX_* classes, keys.rs:127-141 */
enum { DK_TABLE_SHARED = 1 };
typedef struct dk_table_column { void *base; uint16_t stride; uint16_t vacant_row; uint32_t vacant_word; } dk_table_column;  /* 12 bytes */
typedef struct dk_table_desc {
    uint32_t magic;
    uint32_t name;       /* name hash, e.g. "key_subscribers" */
    uint16_t capacity;   /* rows: the device's [limits] value, written by patchkit */
    uint16_t first;      /* firmware number of row 0 */
    uint8_t  readers;    /* DK_READ_* */
    uint8_t  ncolumns;   /* fill writes the content, then publishes last (the columns backwards); vacate unpublishes first, then clears (the columns forwards) */
    uint8_t  flags;      /* DK_TABLE_SHARED */
    uint8_t  grace;      /* UI passes between remove_owner and the free of the service's memory; 0 with no task reader */
    int32_t (*fill)(uint32_t number, const void *bytes);   /* 0: copy the columns */
    void    (*vacate)(uint32_t number);                     /* 0: copy the vacant values */
    const dk_table_column *columns;
    void    *state;      /* capacity * 12 bytes of zeroed RAM for the row states, reserved by patchkit */
} dk_table_desc;         /* 32 bytes and 12 per column */
```

The committed parser reads the 28-byte form without `flags`, `grace` and `state` (`runtime/core/tables/src/table_desc.rs:19`, `:62-85`).

A platform module declares a table, and patchkit collects the descriptors into one info entry `tables`:

```toml
# runtime/platform/input/module.toml
[[table]]
name = "key_subscribers"
limit = "key_subscribers"      # a [limits] key; today `SLOTS` (runtime/platform/input/keys/src/subscribers.rs)
shared = true
readers = ["ui"]
columns = [{ symbol = "key_slots", bytes = 4 }]
```

The image also gains `platform_set`: `(name hash of the module id, version)` for each applied platform module. Both entries count against `info_max = 64` (`sdk/sdk.toml:2245`).

### 3.4 Service to module (A)

| Channel | Module side | Service side |
| --- | --- | --- |
| Declare | an item of a kind the service owns: a record through a typed builder or `dk_record_add(ctx, service, kind, bytes, len)`; a payload; a DSP group | `[[service.record]]`, `[[service.payload]]`, `[[service.section]]`; parts `Records`, `Payloads`, `DspPart` |
| Claim, release | none: the packer derives USES from the items and the measured `[uses]` | `[[service.resource]]`; the ledger claims at bring-up and releases at take-down |
| Attach, detach | none | `Provider::attach`, `detach` (idempotent) |
| Operate | typed functions named by the rule of section 11 | `[[export]]` |
| Query | `dk_service_query` when the first module needs it; resident apps use `dkrt_service_query` today [D] | `Query` with `Q_LIST` |

The three carriers stay separate parts because they differ in transport, not identity. A record is copied into the registry block. A payload stays in the staged file and installs over several UI passes (`parts.rs:97-122`). A DSP group is placed by the DSP loader.

## 4. The platform table owner

### 4.1 One owner

```rust
// runtime/core/tables/src/platform_table.rs (crate dkrt-tables, no_std, pure)
pub struct PlatformTable<'a> { desc: TableDesc, rows: &'a mut [Row] }           // row state lives in the image's reserve
enum RowState { Free, Leased, Held, Retiring, Stuck }                             // Retiring: only after remove_owner
struct Row { key: u32, since: u16, state: RowState, owner: u8, consumer: u8 }    // owner: the service that wrote it; since: the UI pass of the vacate
pub trait RowWriter { fn fill(..); fn vacate(..); fn settled(..) -> bool; }       // real: MaskedRows; test: FakeRows
pub trait ReaderClock { fn passes(&self) -> u32; }                                // UI passes; real: ui_passes; test: FakeClock
```

Verbs:

- Filling: `bind`, `add`, `add_at`, `hold`, `hold_free`, `park`, `put`, `release`.
- Taking: `vacate_consumer`, `remove_owner`, `sweep`, `quiet`, `abandon`.
- `report`.

`PlatformTables` holds the tables of the image and drives the same taking verbs over all of them.

Invariants:

1. **A vacate replaces every column of the row with its vacant value at once.** Vacant values are platform-owned (the image's gap, template or fallback row), never service memory. A row's vacant value is its own boot value in the image: stock gap rows hold pos 0xffffffff (not in the machine list), reserved rows pos 0xff so the list built at start includes them for later fills (machines `list.rs` treats only 0xffffffff as "none"); DN2 page-row gap strings are static reps (refcount -1).
2. **A module's rows are free at once.** `vacate_consumer` writes the vacant values and the rows are `Free`. Nothing waits, because no row holds a pointer into the module (decision F).
3. **Numbers are the service's policy.** The table never renumbers. `add_at` puts a saved number back, and a held row keeps a number with no consumer.
4. **`park` turns a leased row into a held row at once.** This is the sticky-reload path (`services/machines/src/module_records/unload.rs:92-100` [D]).
5. **Every write is masked and published last.** A fill writes every word and then makes the row visible (count, bound, row pointer). A vacate hides the row first. A reader above the UI task or at interrupt level never sees a half row.
6. **`remove_owner` leaves no pointer into the service.** The table writes the vacant values, not the service. Only those rows are `Retiring`. They are `Free`, and the service's memory is freed, after the grace of 4.2.
7. **The table holds no holder check.** Who may write a table is the ledger's fact (section 6); who wrote a row is the table's.

The committed Phase 1a code implements the superseded design; appendix A lists what Phase 1 changes.

### 4.2 Reader contexts: write and idle rules

Facts are in the Phase 0 findings. Readers of `param_rows` and `machine_types` include:

- the MIDI input task (p7, above the UI task) [V];
- `vector_191_handler` (IPL 5 on DT2 and DN2; reaches machine permit data, not `param_rows`) [V];
- the Ob workers, MidiAsync jobs, BgWorker, the console task, and DT2's SampleLoader [V, C].

None of these can be usefully paused, so no reader is paused.

| Reader context | Write | After a module's `vacate_consumer` | After a service's `remove_owner` |
| --- | --- | --- | --- |
| UI task (`CTX_UI`) | masked, published last | free at once: table calls and the lifecycle run in the UI task, never inside a reader | free at once (`grace = 0`) |
| Above the UI task or interrupt (`CTX_ABOVE_UI`, `CTX_IRQ`): p7 MIDI input, `vector_191_handler`, the DN2 `frametype` hook | masked at IPL 7; fill writes the content and publishes last, vacate unpublishes first and then clears | free at once: none is mid-read while the UI task runs (`keys.rs:136-141`) | free at once (`grace = 0`) |
| Task below the UI task (`CTX_TASK`): Ob workers, MidiAsync, BgWorker, console, DT2 SampleLoader | masked; pointer words last | free at once: the old row pointed at service memory, which stays | `Retiring` for `grace` UI passes, then free |

A `Retiring` row is idle when its vacate is settled and `grace` UI passes have gone by. A row whose vacate is not settled after 4096 passes is `Stuck`: it is never reused, its pool is lowered by one, and the package is retained (section 9). The bound is the menus' value (`runtime/platform/ui/src/menu_owners.h:46`).

With `MaskedRows` a vacate is settled when it returns. `Stuck` is therefore reachable only for a writer that defers; the fakes prove the path (K1).

The grace is a waiting period, not a proof that every reader has left. Its value comes from a device fact (O2).

A copy the firmware builds from rows (the machine list, the selection view) is not a reader context: the owning service rebuilds it. `E_BOOT_ONLY` stays for a reload of a service with a `CTX_IRQ` hook (`keys.rs:139-141`) and for a closure with a DSP part.

### 4.3 The tables

| Table | Platform module | Holder | Columns | Readers | Vacant | Grace | Numbering | Held rows |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `key_subscribers` | core/input | shared; shortcuts claims 1 row | routine pointer | UI | null | 0 | first free | the subscriber of a service |
| `lfo_waves` | core/lfo-table | lfo | the descriptor's functions `lfo_table_set`, `lfo_table_clear` [D] | above-UI or interrupt | the stock sine entry | 0 | `add_at`: the saved wave number [D] | none |
| `machine_types` | core/rows | machines | dispatch row, names, permission, per-type byte, page map, three RAM maps (eight columns, `runtime/core/tables/src/lib.rs:38-39`) | UI, p7, tasks, irq | the gap row of each column | from O2 | `add_at`: the sticky type | MISSING placeholder while a number is held |
| `machine_param_rows`, `fx_param_rows`, `send_param_rows` | core/rows | machines; fx; fx | one 60-byte row (52 on Syntakt) | UI, p7, tasks; no irq reader found [V, limits O] | the template row | from O2 | first free | none |
| `page_rows` (DN2) | core/rows | machines | one 0x2c row | UI [D]; others not enumerated, so treated as task [O] | the fallback row (platform-owned; replaces `empty_rep` in service memory) | from O2 | first free | none |

`machine_types` needs no flashed code if each column's gap row holds exactly what `type_tables::release` and `reset_machine_row` write today. A second agent checks this against image bytes in Phase 1 on all three devices (O5). If a gap row differs, patchkit writes it so.

**Free rows are built at boot, not flashed.** A table's free rows (a reservation's rows and the gap rows behind it) are identical bytes, so the image stores one row of each run of identical rows and a fill record in the expansion segment chain; the reset-path loader (`core/expansion`, `pk_loader`) zeroes the hole and copies that row over it before any reader runs: it runs before the caches, the interrupts and the first task, so no reader sees a half-built row and no repointing happens first. The descriptors already point at these RAM rows (`cf.expansion`); the flash keeps the descriptors, one row per run (the gap row) and the info entries. Equal strings of a registry share one pool entry, so rows that differ in nothing else are identical. Patchkit finds the runs from the built bytes (`boot_fill`), so the same rule covers the parameter table, the machine-type rows, the page rows and the registries' own tables on every device. RAM is unchanged: the rows were already in `cf.expansion`.

DT2 has one more interrupt-reached reader, `0x400da5ba`, of a 16-long table at `0x4020f0e8` that overlaps the last 2 bytes of the stock permit table [C]. It is indexed by permit bit, not machine type, so it is not a `machine_types` row. Phase 1 checks that our permit writes leave it consistent (O5).

### 4.4 Sizing: one story

1. **A table's capacity is device data.** It is a `devices/<dev>.toml [limits]` key, set from that device's memory budget and bounded by the format ceiling (the registry `max`). `patchkit apply` reserves the table's memory and its row-state block (12 B per row) in the image and writes both into the descriptor. Interrupt code reads these tables, so they are never allocated at run time. At boot `PlatformTables::bind_all` binds what the image holds.
2. **Runtime bookkeeping that a user can meet** (provider slots, ledger pools and claims, installer sites and patches) is one generated constant each from `sdk/sdk.toml`. Each is set from the tightest device's budget with its bytes per unit recorded, and each is a core pool with kind "memory budget". Running out is `Short(core, name)`.
3. **Nothing is sized from the catalogue or from the set of services.** The catalogue is a host-side listing of names and limits. Adding a service therefore changes neither the image nor the system package, which is the folder proof of Phase 3.
4. **Internal bounds** (`TABLES_MAX`, `COLUMNS_MAX`, `PARKS_MAX`, `info_max`, loader tables) are documented constants with a reason.

The capacities to flash in Phase 1 are Em's call (E1). The budgets are measured first (O1).

### 4.5 Not tables

| Site | Stays | Reason |
| --- | --- | --- |
| `[[slot]]` and `[[fill]]` | installer entries; each slot a capacity-1 pool | one fill per slot; the stub falls back to stock |
| Task-context hooks with one consumer | `[[hook]]` | the installer parks tasks for the write |
| Sample pool | `core/sample-pool` API | device-specific backing behind one interface |
| UI menus and settings rows | `menu_owners` with its own retire code (`menu_owners.h:24-43`, `:69-78`) | `cut` removes every module pointer at detach (`:28-29`), so a pending menu holds nothing of the freed module; the lifecycle does not wait on it; it reports capacity, used and pending as the core pool `core.menus` |
| `fx_slots`, `voice_rows` | `DspPart`, `DspState` | X1 |
| fx page and kit-tail data, project events, DT2 type-page data | service hooks and service statics | X3 |

Rule for later sites: fixed-size rows in a flashed array join `PlatformTable`; anything else keeps its own retire code and reports through the ledger.

## 5. Hook sites

A service declares its hooks in its manifest on sites the port file lists. A new site is a `ports/fw` rule and a card port file: no runtime change, no flash.

| Part | Owner | What it does |
| --- | --- | --- |
| Install and restore | `Installers`, `PackageInstaller` | applies each declared hook and patch from the port file, keeps the stock bytes, restores them at unload (`RestorePending` on busy) |
| Task parking | installer | parks the tasks of a `CTX_TASK` site while it writes (`runtime/core/src/rs/src/package/loader/install.rs:86-98`); `E_IMPORT` when the port file has no park facts |
| One owner per site or slot | ledger | the site is a pool of capacity 1; a second claimant is `Short` naming the holder |

**Pass-through rule.** A hook body with no loaded service, or with an unfilled row, continues the stock path. Every hook is installed by its service and removed at unload, so with no service the firmware runs stock code. The flashed stubs of rule 1 are the only code that runs with no service.

**Narrow sites** (counts [V]; DN2 "today" corrected [C]):

| Concept | Entries today | Sites today | Entries and sites after | What narrows |
| --- | --- | --- | --- | --- |
| Machines, DT2 | 13 (8 hooks, 5 patches) | 11 | 7 | `alloc`, the three patches of one 16-byte site, `copy` and `rank` (6 entries, 4 sites) become one hook on the list getter `0x40052a08`; `srcpage` merges into `source_draw` |
| Machines, DN2 | 16 (12 hooks, 4 patches) | 14 | 12 | `alloc`, the three patches of one site and `copy_call` (5 entries, 3 sites) become one hook on the getter `0x4004d8b6` |
| FX, DT2 and DN2 | 9 hooks, 2 DSP fills | 9 | 9 | nothing |
| Syntakt | 0 service hooks | 0 | 0 | nothing |

- **One hook on the list getter.**
  - Shape [V]: both devices have 3 callers and a private static vector built once from the stock table. A caller frees the returned copy with the firmware's operator delete, so the hook returns a buffer from the firmware allocator (operator new thunk `0x4011e954` on DT2, `0x401202c8` on DN2).
  - Order [V]: only DT2 sorts, so on DT2 the returned order must already be the rank order that `list::build` computes. DN2 returns the stock order plus the service's rows.
  - Result: the service's list state (`DKRT_MF_LIST`, `DKRT_MF_RANK`, `DKRT_MF_RANKN`) goes; the order is built from the rows.
  - Not byte-proven: the boot-time constructor call, the allocation-failure path, and DT2's neighbour stepping in the helper (O4).
  - Built (Phase 2 lane B): `cf.machine.hook.list.getter` on `cf.machine.fn.list.entry` replaces the whole function on both devices (`mf_list_getter` in `hooks-common.s` hands the returned vector's pointer to `dks_list_getter`, Rust, which builds the list from `LIST_STOCK` and the rows' positions and leaves out the reserved rows with no name, in a buffer of `cf.mem.fn.new`: the allocator `0x4011e954` and `0x401202c8`, the same anchor on both). The getter is stock until the service loads; the allocation-failure path returns an empty vector. Built files: the Digitone II has 12 entries (all hooks), the Digitakt II 8 until the `srcpage` merge. A device run per device for the picker settles the open items above.
- **Seven rows-only hooks** [V]: DT2 `clone.5`, `param_code.args`; DN2 `group`, `type_reader.load`, `owner_type_load`, `frametype`, `param_code.map`. They read only the core/rows registry words. They stay service hooks and hold no service state.
- **Hooks that call service code:** the four `source_*` page hooks on both devices, DN2 `type_page.count` and `type_page.desc`, and the new getter hook. The two `type_page` hooks take row-backed pages from `page_rows` and native pages from the service. They bypass the firmware's five-entry type-page table and are not table readers only.
- **FX** [C]: none of the nine hooks calls service code. Eight call nothing; `page_desc` calls the stock accessor for the send row. They read tables the fx service fills in its own memory and stay as they are (decision K). Whether a view keeps the list pointer of `fx_view_list.load` after the hook is restored is open (O6).
- **`frametype`** (DN2) [V] sits inside `vector_191_handler` and reads rows unmasked. The port file gives it context `above_ui`. It stays a service hook; the masked, publish-last write covers its reads. `ports/fw/README.md:74` says a service hook at an interrupt entry makes a reload `E_BOOT_ONLY` [D]. The Phase 1 device batch settles which reading holds (O3).
- **Syntakt park facts** [V]: the BgWorker and console facts go into `ports/fw/rtos.toml` in Phase 1 (add `st` to the two BgWorker rules; one `st` rule each for the console TCB and queue). They are for the installer's task-context hook writes only, not for row reuse. Whether Syntakt's two task-context hooks run in those tasks is a fact of the Phase 1 device batch (O7).

## 6. Resources: the one ledger

### 6.1 Declaring

```toml
# services/fx/dks/module.toml
[[service.resource]]
name = "slots"                  # the pool fx.slots
limit = "profile:fx_slots"
limit_kind = "format"           # format, physical, budget or slots
label = "FX"                    # LABELS item, at most 4 characters

[[service.resource]]
name = "cost"
aggregate = "sum"
draws_from = "core.dsp_cost"

[[service.record]]
name = "effect"
kind = 1                        # local to fx
len = 0x1a4
claims = { slots = 1 }
```

The parser exists (`service_resource.rs:28-41`). Phase 1 adds `table:`, `label`, `limit_kind`, `claims`, `[[service.payload]]` and `[[service.section]]`. The packer writes RESOURCES for the first time.

### 6.2 Two layers, one ledger, one planner pass

| Layer | Pools | Declared by | Claimed by | Capacity |
| --- | --- | --- | --- | --- |
| Platform | `site.<port name>`, `slot.<name>` | the planner, when the first service that names the site or slot is planned; removed with its claim | the service, at `Claimed`, before install | 1 |
| Platform | `table.<name>` | the runtime at boot, from the descriptors | the holder (1 of 1) or, for a shared table, each service for the rows it uses | 1, or N for a shared table |
| Platform | core pools (6.4) | `Manifest::core_resources` (empty today, `manifest.rs:123-125`) | services and modules | budget, physical or format |
| Service | `<service>.<noun>` | the service manifest | modules, through items and `claims` | the limit source below |

| Limit form | Authoring source | Run-time value |
| --- | --- | --- |
| `table:<name>` | the `[limits]` key that the platform `[[table]]` names | the descriptor's `capacity` in the flashed image |
| number | the service manifest | the packed number |
| `profile:<key>` | `devices/*.toml` (`fx_slots`, `send_slots`, `dsp_voices`) | resolved by hash from the generated profile (v4 decision 5) |
| `init` | service code | `Provider::declare` |

- A service's pool over its table (`machines.types`, limit `table:machine_types`) is the layer above its hold on `table.machine_types`. Modules claim from the service pool only.
- The packer derives a service's platform claims: one per HOOKS and SLOTS item, one hold per `table:` limit, and the rows of a shared table from `[[service.uses]]`.
- The image word decides for anything flashed, so a card package newer than the image cannot disagree with it.
- Held rows are not claims. A stuck row lowers its pool by one until restart (`ResourceLedger::lower`; `TablePools::retain` in `runtime/core/lifecycle/src/table_pools.rs` follows the tables' stuck count). `TablePools::declare` makes each table the core pool `table.<name>` of its capacity at boot, `TablePools::hold` is the holder's claim at load (a second claimant is `Short`, naming the holder); `runtime/core/scenarios/src/table_pool_scenarios.rs` runs both.
- The port file's unclaimed sites are not listed. The ledger also needs `retire` for one pool; `withdraw` removes all pools of an owner (`runtime/core/fit/src/ledger.rs:170`).

### 6.3 Limit kinds

| Kind | Meaning | How it is set or lifted |
| --- | --- | --- |
| `format` | a number saved in projects, kits or records (machine type, LFO wave, selection paths) | stays; lifting needs per-project remapping, a deliberate later choice per concept |
| `physical` | DSP voices and time | shared by the ledger; the planner refuses what does not fit |
| `budget` | device memory: a table we reserve, an arena, a service's array | device or manifest data, set against the measured budget (4.4) |
| `slots` | a firmware slot count | replaced by a platform shared table or bypassed by a service hook, so a module never meets it |

The limits findings file classifies every limit and lists the internal bounds.

### 6.4 Core pools, admission, capacity

- **Core pools.** Phase 1 declares `core.modules`, `core.selection`, `core.services`, `core.sites`, `core.patches`, `core.arena`, `core.stage`, `core.dsp_area` and `core.dsp_cost`. Phase 3 adds `core.store`, `core.settings`, `core.package`, `core.heap`, `core.map_entries` and `core.menus`; then `Describe::cap` goes. Record bytes are a claim on `core.arena`. `MemoryFit` keeps the largest-block and alignment rule the ledger cannot express [D].
- **DSP rule.** `machines.voice_cost` is `aggregate = "max"`, `scale = "profile:dsp_voices"`, `draws_from = "core.dsp_cost"`. `fx.cost` is `sum` with the same parent. Phase 1 moves only the DSP cost accounting out of the `fits_now` DSP arm into the `core.dsp_cost` pool; `DspPart`, `DspState` and the DSP code path stay as today (X1).
- **Admission, one path in bring-up order:** graph (needs, versions, cycles, platform capabilities), keys, `MemoryFit`, then `ResourceLedger::fits_with` through `plan_fit` (`resources.rs:99-171`), platform claims and service claims in one pass. A shortage is `Short`.
- **Ledger bounds.** `MAX_POOLS` is tied to the v1 reply size (`ledger.rs:12`) and `MAX_CLAIMS` is consumers times pools (`ledger.rs:17`). Phase 1 gives each its own budget value (O1).
- **On the device.** The DIGIKIT menu reads `ResourceLedger::report` in process: one line per pool with the LABELS text or the hash, used, limit and the kind.
- **CAPACITY v2 (Phase 3).** A new command with its own capability bit, paged by start index. The reply is `u16 total`, `u16 start`, `u16 n`, then `n` entries of 24 bytes: `u32 owner hash`, `u32 name hash`, `u32 limit`, `u32 used`, `u32 largest`, `u8 limit kind`, 3 reserved. One reply holds 36 entries at `REPLY_BODY_MAX = 880` [D]. Names come from the catalogue; an unknown hash shows in hex.
- **Retired with v2.** The v1 reply by kind byte, `[capacity.kinds]` (`sdk/sdk.toml:2123-2142`), `CAP_MAX` and the kind-to-pool map. The repo's hosts move in the same phase.
- **Catalogue.** `patchkit gen` writes `sdk/gen/catalogue.json` and `packages/workbench-core/src/gen_resources.ts` from `devices/*.toml [limits]`, every platform `[[table]]` and `requires`, every service manifest and the core pools. `patchkit gen --check` is the freshness gate.

### 6.5 What replaces what

| Hard-wired today | Replaced by | Phase |
| --- | --- | --- |
| `[records.kinds]`, `[records.resources]` (`sdk/sdk.toml:2177-2196`) | local kinds and pools in the service manifests | 1 |
| `fit::Needs`, `needs_of_uses`, `take_fit`, `Reason::Fit` | USES items and the ledger. Phase 1 added the ledger path beside the old fit; Phase 2 deleted the old fit's admission side (`take_fit`, `needs_of_uses`, `Reason::Fit`, the `caps` parameters). `dkheader::Needs` stays for the menu and the hosts until Phase 3 (CAPACITY v2) | 2, 3 |
| module `[uses.<dev>]` fixed keys | measured pools only, keyed by pool name; counted pools derived from items | 1 |
| `Reason::DuplicateOwner`, `E_PLAN_OWNER` | site, slot and table pools | 1 |
| owner arrays and capacity constants in services | `PlatformTable` and `table:` limits | 2 |
| `[[service]]` rows (`sdk/sdk.toml:2146-2169`), `record_rules.rs` lines | generated from the manifests | 3 |
| CAPACITY by kind id, `Describe::cap`, `CAP_CEILING`, `cap_*` info words | Phases 1 and 2: the same wire from the ledger; Phase 3: CAPACITY v2 | 1, 3 |
| `pk_needs` 11 fields, `fit.ts` fixed fields [D] | `Wants = { pool, units }[]`, labels from the catalogue | 3 |

## 7. The uniform service contract

Four rules for every service, existing and new:

- (a) **Copy, do not reference.** Data the firmware reads is copied into service or platform memory at attach.
- (b) **Row writes only through the table.**
- (c) **Platform cleanup on stop.** The table rewrites every row the service owns to platform-owned vacant values. The service writes no vacant value itself.
- (d) **The contract suite proves it.** After stop, no row field points into the service's memory.

| Part | Form | Suite check |
| --- | --- | --- |
| Identity | `[module] role = "service"`, `service`, `version`, `callback_order`, `requires` | `patchkit service-check` |
| Lifecycle | `Provider` | attach, idempotent detach, stop |
| Resources | `[[service.resource]]` with a limit source and kind; none is allowed, stated | R1, R3 |
| Items | `[[service.record]]`, `[[service.payload]]`, `[[service.section]]` with `claims` | the existing 15 cases [D] |
| Platform use | table handles, `[[hook]]`, `[[fill]]`, each a claimed pool | R2, R3, T3, T5, T6 |
| Operations | `[[export]]` named by section 11 | `service-check` |
| Query | `Q_LIST` for every item kind it owns | Q1 |
| State carry | `State` only for what neither settings nor re-applied items rebuild | S1 |
| Statuses | the generic set; detail in the detail words | no new global `E_*` |

| Service | Pools | Tables | Must change (Phase 2 unless noted) |
| --- | --- | --- | --- |
| shortcuts | `bindings` (budget, 16 today [D]) | 1 row of `key_subscribers` | handle and `hold_free` replace `key_table.rs`, `key_abi`, subscribe and unsubscribe; `Q_LIST` lists the bindings |
| lfo | `shapes` = `table:lfo_waves` | `lfo_waves` | `add_at` from the sticky map; drop `MAX_SHAPES` and the owner array; builder `dk_lfo_shape_add`; `Q_LIST` |
| fx | `slots`, `send_slots` (`profile:`), `param_rows` (`table:`), `cost` | `fx_param_rows`, `send_param_rows` | rows through table verbs; the start-time image refusal becomes a platform need; hooks unchanged; `Q_LIST` |
| machines | `types`, `param_rows`, `page_rows` (`table:`), `voice_rows` (`profile:`), `voice_cost` | `machine_types`, `machine_param_rows`, `page_rows` | owner arrays, `forget_descriptor_strings` and `type_tables::release` become table verbs; MISSING rows through `park` and `hold`; one "max types" value; `Describe` reads `table_consumer`; the getter hook and the `srcpage` merge; `Q_LIST` |
| samples | `tracks` [O: the unit a track-table group claims] | none | a pool; the track table stays on the DSP section (X1) |
| project | none | none | `tick = glue::tick` becomes the `Tick` part [D]; it is the `State` reference |

`services/rows` and `services/bitmap` stay build-time libraries.

Where a resource belongs:

- a capacity of a firmware table family goes to the service that holds the table;
- memory, DSP time and record slots common to all go to a core pool;
- a new service only for a new table family, a new closed list, or a shared facility with a policy and no owner.

Adding a service, end to end:

| File | Today | After Phase 3 |
| --- | --- | --- |
| `services/<name>/` (crate, `dks/`, tests, README) | yes | yes |
| `Cargo.toml` workspace member | one line | `"services/*"` glob |
| `sdk/sdk.toml` `[[service]]`, `[records.kinds]`, `[records.resources]`, `[capacity.kinds]` | edits | generated or deleted |
| `packages/patchkit/src/record_rules.rs` | one line | generated; a service outside the repo is validated at load |
| `runtime/core/src/rs/Cargo.toml`, `handlers/dks_decls.rs`, `fit.ts` | one line each or new fields [D] | none |
| `ports/fw/*.toml` | when it hooks a new site | the same |

No runtime change is needed when the service uses only tables in the image's list, existing slots, hook sites the port file can declare, the existing parts and the core pools. A new table, slot or `[limits]` key is a platform extension (flashed; Em decides). A relay site is port data, not a platform extension: it needs no flash once the relay is in the core. A new service with SHARC entries needs a core edit until X1.

## 8. Module needs

One list of needs per package, three kinds, one graph.

| Need | Written by hand | Packed as | Met by | Refusal |
| --- | --- | --- | --- | --- |
| Service API | nothing for SDK imports; `[[service_import]]` for a local API | NEEDS (hash, min version, hard) | a loaded provider | `NeedMissing`, `NeedVersion` |
| Resource | nothing for counted pools; `[uses.<dev>]` for measured ones | USES (owner, pool, units) | the ledger | `Short` |
| Platform capability | `requires = ["core/usb-bulk"]` | NEEDS with bit 1 | the image's `platform_set` | `NeedMissing` |

- The capability name is the platform module id; the hash is `name_hash("core/usb-bulk")`.
- `PlatformSet` replaces `CoreApis` (`manifest.rs:42-59`): `runtime` at the runtime version, plus the entries of `platform_set`.
- `[handle] services` loses `ui`, `input`, `usb_bulk`, `dsp_link`, `sdhc_large` [D]. An import's `requires` is its need.
- Hardness does not change behaviour: an explicit `requires` is hard; a need derived from an import with an `absent` stub is soft.
- A service's `requires` and each `table:` limit pack as hard platform needs, so the planner refuses the file before anything is placed.
- The packer derives NEEDS from imports, from the service of each item and from `requires`. It derives USES from items times `claims` and from `[uses]`. KEYS are unchanged.
- Platform needs add to a package's need count; `MAX_NEEDS = 8` [D] is checked against the largest module in Phase 1 (O8).
- Workbench, from the catalogue and the header: dependency chips per module, each green or with the refusal reason; one fit row per pool; "image lacks core/usb-bulk: flash a set that has it" for a platform refusal.

## 9. Lifecycle

States are those of `runtime/core/lifecycle/src/state.rs:7-31`; `Retiring` is last. Take-down of one package (`manager/take_down.rs:140-205`, `manager/free_when_idle.rs:26-54`):

1. `detach` in reverse callback order. `Pending` keeps `Detaching`. A service parks or orders rows here.
2. `PackageCode::vacate(p)`: for a module `vacate_consumer` (its rows are free at once); for a service `remove_owner` (its rows hold vacant values and are `Retiring`). Idempotent.
3. Deactivate. Ledger release and withdraw; a service's site, slot and table claims go here. Installer restore; busy keeps `RestorePending`, and nothing else runs while it is pending.
4. `export_state` for a reload; `stop`; set `Retiring`.
5. `free_when_idle`, by `PackageCode::quiet(p)`:
   - `Yes` (a module always; a service after its grace): unbind, free, remove.
   - `Wait`: `LifecycleError::Busy`. A retry that finds `Retiring` runs this step alone, so release, restore, export and stop run once.
   - `Stuck`: `PackageMemory::retain(p)`, unbind, remove from the live set, `OperationReport::retained` names the package, and each stuck row lowers its pool by one.

`PlatformTables::sweep` runs once per UI pass before the manager's `step`. It is not wired yet: `RtPackageCode` implements neither `vacate` nor `quiet` (`runtime/core/src/rs/src/package/lifecycle/package_code.rs:39-153`; defaults at `runtime/core/lifecycle/src/package/code.rs:62`, `:69-71`).

Reload is one generic operation over the closure: order, fit with the closure's pools returned, `can_stop`, take down, bring up. Reloading a service reloads its consumers. The service's stop follows steps 1 to 5: its rows are rewritten to platform-owned vacant values, `grace` passes go by before its memory is freed, and a row that stays stuck retains the package.

Honest limits:

- A closure with SHARC entries is not reloaded.
- A saved number is safe only where stock readers accept the vacant or placeholder row.
- A reload is not atomic: a failed bring-up leaves vacant or MISSING rows, not the old version.
- The runtime's own tables and the port file change only at restart.
- "Retained" here means memory kept until restart; the DSP phase `PH_RETAINED` is a different state.

## 10. Owners

| Owner | File | State it owns | Verbs |
| --- | --- | --- | --- |
| `PackageManager` | `runtime/core/lifecycle/src/manager.rs`, `manager/*.rs` | graph, ledger, live set, progress, pending take-down, the five seams | `boot`, `load`, `unload`, `reload`, `step`, `retry_pending`, `check_stop`, `take_down_closure` |
| `PackageGraph` | `lifecycle/src/graph.rs` | nodes: provided API, needs, pin | `from_nodes`, `init_from_tables`; reads `services_of`, `consumers_of` |
| `State` in `Progress` | `lifecycle/src/state.rs`, `manager/progress.rs` | one state per package, attached, waited | `set`, `set_attached`, `remove` (manager only) |
| `ResourceLedger` | `runtime/core/fit/src/ledger.rs` | pools (platform, service), claims | `declare`, `fits_with`, `claim`, `release`, `withdraw`, `report`; new `lower`, `retire` |
| `PlatformTable` | `runtime/core/tables/src/platform_table.rs` | descriptor, row states (owner, consumer, key) | filling and taking verbs of 4.1 |
| `PlatformTables` | `runtime/core/tables/src/platform_tables.rs` | the tables of the image | `bind_all`, `table`, `vacate_consumer`, `remove_owner`, `sweep`, `quiet`, `abandon`, `report` |
| `MaskedRows` (a `RowWriter`) | system package `tables/masked_rows.rs` (new) | none | `fill`, `vacate`, `settled` |
| `PackageMemory` | `lifecycle/src/package/memory.rs` | the block of each placed package | `place`, `free`, `retain` |
| `PackageCode` | `lifecycle/src/package/code.rs` | the package's own object | `start`, `activate`, `attach`, `detach`, `vacate`, `stop`, `quiet`, `export_state`, `import_state` |
| `Installers` | `lifecycle/src/install/installers.rs` | the entries put into firmware, per owner | `install`, `restore` |
| `PlatformSet` | `package/lifecycle/platform_set.rs` (new) | the capabilities of the image | `read`, `apis` |
| `Catalogue` | `packages/patchkit/src/catalogue.rs` (new) | generated names and limits | `collect`, `write`, `check` |

`PlatformTable` keeps only the life of a row and the writing of its columns. A service keeps the meaning and the policy: the registry, descriptor strings and saved numbers (machines), the wave data and sticky numbers (lfo), the bindings (shortcuts), slot and route state (fx).

One module load and unload, owner and verb at each step:

```text
load(id)                                     PackageManager::load
  refuse_while_pending                       PackageManager
  plan                                       PackageGraph::services_of, ResourceLedger::fits_with
  place        State::Placed                 PackageMemory::place
  link         State::Linked                 Linker::link
  start        State::Started                PackageCode::start         (init)
  claim        State::Claimed                ResourceLedger::claim
  install      State::Installed              PackageInstaller::install
  activate     State::Activated, LiveSet     PackageCode::activate
  attach       State::Attaching/Active       PackageCode::attach        (per service: records, payloads, table_add)
unload(id)                                   PackageManager::unload
  can_stop                                   PackageCode::can_stop
  detach       State::Detaching              PackageCode::detach        (a service may park a row)
  vacate                                     PackageCode::vacate -> PlatformTables::vacate_consumer   (rows Free at once)
  release      State::RestorePending         PackageCode::deactivate, ResourceLedger::release, PackageInstaller::restore
  stop         State::Retiring               PackageCode::stop          (fini)
  free                                       PackageCode::quiet = Yes -> Linker::unbind, PackageMemory::free
```

A service stop differs in two steps. `vacate` runs `remove_owner`, and the free waits for the grace, or retains on `Stuck`.

## 11. Names

User-facing names switch outright in Phase 1.

- **Resources:** `<service>.<plural noun>` for counted rows, `<service>.<noun>_cost` for measured load. The set is `machines.types`, `machines.param_rows`, `machines.page_rows`, `machines.voice_rows`, `machines.voice_cost`, `fx.slots`, `fx.send_slots`, `fx.param_rows`, `fx.cost`, `lfo.shapes`, `shortcuts.bindings`, `core.arena`. `[uses.<dev>]` holds only measured pools, by these names.
- **SDK builders:** a name starts with the noun of the handle it acts on. Root `dk_<noun>_add`; child `dk_<parent>_add_<child>`; property `dk_<noun>_set_<property>`; callback `dk_<noun>_on_<event>`.

| Today [D] | After |
| --- | --- |
| `dk_module_ctx_add_machine`, `dk_module_ctx_add_fx` | `dk_machine_add`, `dk_fx_add` |
| `dk_page_add_param`, `dk_page_add_fx_param` | `dk_machine_page_add_param`, `dk_fx_page_add_param` |
| `dk_param_range`, `_glyph`, `_latched`, `_on_click` | `dk_machine_param_set_range`, `_set_row`, `_set_latched`, `_on_click` |
| `dk_page_canvas`, `_bind`, `_bind_local` | `dk_machine_page_set_canvas`, `_bind`, `_bind_local` |
| `dk_param_get`, `dk_param_set` | `dk_machine_param_get`, `_set` |
| `dk_fx_routes`, `dk_fx_mix` | `dk_fx_set_routes`, `dk_fx_set_mix` |
| `dk_record_add(ctx, kind, ...)` for an LFO shape | `dk_lfo_shape_add`; the generic call takes the service |
| `dk_machine_add_page`, `dk_fx_add_page`, `dk_shortcut_add`, `dk_sample_pool_*`, `dk_project_*` | unchanged |

- **`type`:** a content module's `type` is its kind folder name: usb-fast becomes `tool`, the LFO shape pack `lfo-shape` [D]. `service` is valid only with `role = "service"`. The list of types patchkit accepts was not read (O9).
- No new type is called `Table`; `dkheader::keys::Table` keeps its name.

## 12. Tests

Contract first, on fixtures. Phase 1 extends `local-ping` and `local-ping-user` and adds a test-only platform module with one RAM table whose reader class a test sets. The suite's existing 15 cases stay [D]. Each assertion sits at the lowest level that can see it.

| Case | Proves |
| --- | --- |
| R1 | declared pools equal the manifest; a claim over the limit is `Short`; used is 0 after detach |
| R2 | for a table-backed pool, a consumer's leases equal its claim after attach |
| R3 | a site and a slot are pools of capacity 1; a second claimant is `Short` naming the holder; a shared table admits two services up to its capacity; every pool reports limit, used and kind |
| R4 | CAPACITY v2 round trip over a fake: every pool of both layers, paged (Phase 3) |
| T1 | `add` to full; `add_at` keeps the number over unload and load |
| T2 | a held row survives consumer removal, is taken over by the same key with no vacant state between, and `release` frees it |
| T3 | after stop (`remove_owner`) no row field points into the owner's memory, including a MISSING row and a free row whose vacant value was once service memory |
| T4 | a module's rows are free at once and its memory is freed with no wait; a service's memory is not freed before the grace (fake clock) |
| T5 | a write whose word points into a module's memory is refused in a host or debug build |
| T6 | every row write goes through the table, masked; a fill writes the content and publishes last, a vacate unpublishes first and then clears (`FakeRows` records each write and the mask state) |
| Q1 | `Q_LIST` gives each attached item with its consumer; after a detach only the others |
| S1 | reload with `State`: export, import, `import(None)` |
| L1 | `Busy` at step 5, then a retry: release, restore, export and stop are not called again |
| K1 | a row that never settles: the package is retained, a later load and unload run, the pool is one lower, the report shows it |

**Where the new test code lives.** New fakes go into small crates of one concept each, not into `dkrt-test-support`: `runtime/core/table-fakes` (`dkrt-table-fakes`: `FakeRows`, `FakeClock` and the table contract cases; `FakeCore` uses it) and `runtime/core/scenarios` (`dkrt-scenarios`: the scenario fixtures, `World`, and the scenario tests). A fake that only table or lifecycle tests use is not added to the hub.

**Integration tests per changed seam, in the phase that changes it.**

| Phase | Seam | Test |
| --- | --- | --- |
| 1 | header v4 and the other formats | a round trip across Rust and patchkit.wasm (pack, read back, equal); the TypeScript and Python tools decode through patchkit (`pk_decode_header`, `patchkit decode --json`), they have no reader of their own |
| 1 | descriptor binding | the image's `tables` entry binds on the built image of each device, and a fill and a vacate through `MaskedRows` leave the gap rows the stock writers leave (byte equality on the built image) |
| 1 | the service file | `local-ping` as a real `.dks` in the assembly harness: its RAM table, its resource, its query |
| 3 | the catalogue | `patchkit gen` and the catalogue read in `patchkit.wasm` (`@digi/web:test-wasm`) |

**The scenario suite** (`core/scenarios:rust-tests`, assembly level, no firmware, in CI) loads several fixture packages and checks the contract across them: ledger claims and a refusal when short, a module reload and a service reload (rows back to the vacant values, the grace, no row pointing into freed memory), and the `Query` results. Phase 1 starts it with `local-ping` and its RAM table; Phase 2 adds machine-like, fx-like and shortcut-like fixtures to `World`; Phase 3 adds the folder-proof service. A small device version of the same scenarios runs at the end of Phase 3, one fact each.

| Owner | Unit (fakes) | Assembly (packed files, host) | Device (one fact each) |
| --- | --- | --- | --- |
| `PlatformTable`, `PlatformTables` | states, verbs, shared and exclusive, `remove_owner`, grace, stuck, bad descriptor; fill and vacate byte-equal to today's writers | the image's `tables` entry binds on each device's address map; one row filled and vacated through `MaskedRows` | per table: the firmware acts on a filled row and on a vacated row |
| `ResourceLedger`, planner | `lower`, `retire`, `Short`, platform need, site, slot and table pools, kinds | `local-ping` with a pool of 2 and a greedy consumer; a module refused for a missing capability | usb-fast refused on an image without core/usb-bulk |
| Lifecycle | L1, K1, step order | a reload of a packed consumer with a held row; a reload of a service with a held row | consumer reload and service reload once per device |
| Each service | the suite over `FakeRows` | boot-effects snapshot, every changed line explained | the firmware facts it already owns |
| Header v4, catalogue | parse and write vectors | `@digi/web:test-wasm` for `pk_fit` | none |

Device batch (end of Phase 3): the e2e set, then per table:

- key subscribers: a shortcut fires; the stock walker runs after unload;
- LFO waves: the number is kept over reload; sine when vacated;
- machine types: a service stop leaves no row pointing into freed memory; number kept; MISSING while held; gap row after release;
- parameter and page rows: names shown; template after unload;
- the folder-proof service;
- one Syntakt hardware session.

## 13. Phases, estimate, risks

**Done.**
- Phase 0: reader, row-pointer, park and hook-map facts; the `patchkit size` baseline.
- Phase 1a: `dkrt-tables`, the `Retiring` step, the table contract on fakes (commits `126a5c933`, `bfdbfbb68`), built to the superseded design.

**Phase 1: format and contract on fixtures. One PR, the only reflash.**
- First: measure `BOOT_TABLE_MAX`, the package block and each device's free expansion bytes (O1); Em sets the capacities (E1).
- Rework the 1a code to this design (appendix A).
- Lane A, format:
  - `dkheader` v4 and `sdkgen`; packer and readers; DKRG v2; TS and Python decoders.
  - RESOURCES, USES and claims derivation; NEEDS bit 1 and `PlatformSet`; LABELS.
  - Admission onto the ledger, `Reason::Short`; platform pools (sites, slots, tables, core).
  - The ledger bounds as budget values; `provider_max = 12`.
  - CAPACITY v1 filled from the ledger; `patchkit gen` catalogue.
  - Six services to local kinds with resources in their manifests.
  - The user-facing renames across modules, templates, SDK and docs.
  - Syntakt park facts in `ports/fw`.
- Lane B, tables:
  - `[[table]]`, descriptors and row-state reserve for the ColdFire tables on three devices; `tables` and `platform_set` info entries from `patchkit apply`.
  - `MaskedRows`, `ui_passes`; `CoreApi` table verbs and `dkc_table_*`.
  - `vacate`, `quiet`, `retain` and the `sweep` call wired.
  - `Query` with core access and `Q_LIST`; the `local-ping` fixture and the test-only RAM table.
- The image keeps the old info tables; services read them until Phase 2. Their removal rides a later reflash made for another reason.
- Exit proof:
  - R1 to R3, T1 to T6, Q1, S1, L1, K1 on the fixture at unit and assembly level.
  - Host byte-equivalence of descriptor fill and vacate against today's writers.
  - The gap-row check by a second agent (O5).
  - Boot sanity on each device; `objdiff`; test ledger; one `test:all`.
  - Phase 1 device batch, one run, one fact each: (a) the grace in UI passes for the table with a task reader, and the observation that would refute it (O2); (b) a service hook inside `vector_191_handler` runs as `frametype` needs, or the flashed pass-through stub is chosen (O3); (c) which task runs Syntakt's two task-context hooks, BgWorker or console (O7, or the Syntakt session if no emulator check settles it).

**Phase 2: services onto the contract. One PR, no reflash.**
- Lane A: shortcuts, lfo, samples, project onto the suite. The old fit's admission side (`take_fit`, `needs_of_uses`, `Reason::Fit`, the `caps` parameters) is deleted here, after lane B's services are on the ledger; `fit::Needs` stays for the menu and the hosts until Phase 3.
- Lane B: machines rows and fx parameter rows through table verbs, with sticky numbers and MISSING placeholders. The list getter hook (one device run per device for the picker). The DT2 `srcpage` merge.
- Exit proof: each service passes the suite over `FakeRows`; boot-effects snapshot explained; the gate's selected device tests; machine entry and site counts match section 5 in the built files.

**Phase 3: no central edit, Workbench, CAPACITY v2, folder proof, device batch. One PR.**
- Generated `[[service]]`, kinds and patchkit rules.
- The old fit's last users go with CAPACITY v2: `Needs` row and DSP-cost fields, `DkrtScan` `need_*`, the menu's `dkrt_fit` and the host fit read per-pool claims (section 14, "The remaining old-fit use"); `MemoryFit` stays for the memory rule.
- Workbench needs and fit from the catalogue.
- CAPACITY v2 across the hosts, the menu and Workbench pool pages; the v1 reply and its tables deleted.
- A fixture service added in its folder only, with `patchkit objdiff` showing the resident object and system package unchanged.
- The device batch and one Syntakt hardware session.

Each PR text states the tests added per layer (unit, assembly, device).

| Phase | Working days left | Range | Confidence |
| --- | --- | --- | --- |
| 1 (with the 1a rework) | 12 | 9 to 17 | 60% |
| 2 | 9 | 7 to 14 | 55% |
| 3 | 11 | 8 to 18 | 45% |
| Total | 32 | 24 to 49 | 50% |

The estimate is this revision's, not reviewed. It is the second review's figures plus the hook, pool and CAPACITY v2 additions and the 1a rework, less the dropped `fx_pages` table and patch-time graph. Assumptions: two lanes; wide gates of 2 to 4 hours with 2 to 4 attempts; a shared merge slot.

Flash: free rows are built at boot in RAM from one row per run of identical rows, so the flash holds only the descriptors, one gap row per run, the fill records and the info entries. Measured against the Phase 0 base (stored container, `patchkit size`): DT2 -16 B, DN2 +80 B, Syntakt -6,736 B [D, `out/runs/extensibility/flash-cost.md` before the change: +640, +1,072, +3,184 B]; container headroom 541 KB (DT2), 130 KB (DN2) and 53 KB (Syntakt) [D, `size-baseline.md`]. Raised capacities cost RAM in `cf.expansion`, which is tight on DT2 [D, finding 161].

| Risk | Mitigation |
| --- | --- |
| One device batch at the end hides a wrong vacant or grace rule | the row seam makes writes host-visible; the Phase 1 device batch (O2, O3, O7) and boot sanity per device; a `dk:dev` boot by eye at each merge (not a proof) |
| `BOOT_TABLE_MAX` and the boot frame do not hold v4 tables | measured first; LABELS only for pools the menu shows |
| A gap row differs from what `release` writes | checked against image bytes in Phase 1; patchkit writes the gap row |
| A below-UI reader holds a service string pointer longer than the grace | rule (c) limits the exposure to a service stop; the grace comes from the Phase 1 device batch (O2) |
| p7 or an interrupt reads a row mid-write | masked, publish-last writes; host test of the order (T6) |
| The list-getter hook fails on a device | one device run per device before the list entries go; the getter is stock until the service loads |
| `frametype` may not be a service hook | the Phase 1 device batch (O3); the fallback is a flashed pass-through stub |
| Raised capacities do not fit DT2's RAM | measured first; per-device `[limits]` |
| A 32-bit name hash collides | patchkit and admission refuse a second owner; the catalogue check refuses it at build |
| Committed objects change hash when a shared crate changes | `patchkit objdiff` per phase; the PR states each differing function |

## 14. Open items and Em's calls

Open items (each listed once):

| # | Open | Settled by |
| --- | --- | --- |
| O1 | Budgets: package block headroom after `dkrt-tables`, free `cf.expansion` per device, bytes per provider, pool and claim, the v4 table sizes against `BOOT_TABLE_MAX` | first step of Phase 1 |
| O2 | **Settled [D].** Grace 4 holds. Longest below-UI reader preemption in UI passes: DN2 3 to 4, DT2 2, Syntakt 1 (BgWorker under load; DT2 SampleLoader also 2). Only BgWorker and the DT2 SampleLoader were measurable: the Ob workers, MidiAsync and the console never ran under a load the emulator could drive. The masked, publish-last write covers torn reads; the risk for those tables is accepted | Phase 1 device batch, `runtime/core/tests/ext-facts/reader-grace.device.test.ts` |
| O3 | **Settled [D].** DN2 `frametype` works as a service hook at IPL 5 (38,640 hits, none at task level; the TX frame word carries the run-time machine's type). No flashed stub | Phase 1 device batch, `runtime/core/tests/machines/frametype-hook.device.test.ts` |
| O4 | List getter: the boot-time constructor call, the allocation-failure path, DT2 neighbour stepping | Phase 2 device runs |
| O5 | Gap rows equal today's release writes on three devices; DT2's `0x4020f0e8` reader stays consistent | a second agent against image bytes, Phase 1 |
| O6 | Whether a view keeps the `fx_view_list.load` list pointer after the hook is restored | static read in Phase 2 |
| O7 | **Settled [D].** `track_type_store` runs in BgWorker at task level (12 hits, project load). `gain_index` runs at IPL 5 only (92,903 hits, none at task level): its declaration in `ports/fw/machine.toml` is corrected from `task` to `interrupt`. The console task ran neither hook | Phase 1 device batch, `services/machines/tests/ext-facts/site-task-context.device.test.ts` |
| O8 | `MAX_NEEDS = 8` against the largest module once platform needs are packed; `FOREIGN_MAX = 24` against a full selection | Phase 1 measurement |
| O9 | The list of `type` values patchkit accepts | read in Phase 1 |
| O10 | The unit a `samples.tracks` claim counts; reader contexts of `page_rows` beyond the UI task; Syntakt's IPL for vector 191 | Phase 2 reads |
| O11 | Tasks classified by an entry-only proof (engine, intro, progress, the other p5 tasks) are not parked or traced. Section 4.2's reader table and the `grace = 0` rows for the UI and above-UI contexts rest on it | Phase 1 device batch (O2) for the below-UI tasks it observes; the rest stay open until a reader sweep, and the masked, publish-last write covers them meanwhile |
| O12 | Interrupt handlers installed through variables, and the indirect calls of the `vector_191_handler`, may add readers. Rests on: the reader list of section 4.2 and the `frametype` row (O3) | Phase 1 device batch (O3) for `frametype`; a static pointer scan in Phase 2 |
| O13 | Sites outside Ghidra functions are unclassified (DT2 `0x4005da60`, `0x400183ee`, `0x40104344`; DN2 `0x400dc4e2`, `0x4002db2c`; Syntakt `0x400a6724`, `0x400a6422`), and the Syntakt pair is assumed interrupt-reachable. Rests on: the Syntakt machine hook contexts in section 5 | Phase 2 reads; Syntakt hardware session |
| O14 | Who posts to the MIDI input task (p7). Rests on: section 4.2's claim that p7 reads rows above the UI task and the masked write that covers it | Phase 2 reads; the masked, publish-last write holds either way |
| O15 | Peer voice slots as a ledger pool: `machines.voice_rows` counts SHARC voice rows only, so a machine packed for a peer-CPU device makes no `voice_rows` claim and the peer path keeps its own runtime check; a pool for the peer voice slots would put that check in the plan | when a second peer-CPU machine needs the slots |

Em's calls (product or behaviour):

| # | Choice | Options | Recommendation |
| --- | --- | --- | --- |
| E1 | The capacities flashed in Phase 1 (machine, parameter and page rows, LFO waves, key subscribers, provider slots) | keep today's values; raise to the format ceiling where the budget allows; per-device values in between | measure first (O1), then per-device values: generous on DN2 and Syntakt, what `cf.expansion` allows on DT2 |
| E2 | The text for each limit kind in the menu and Workbench | one letter and a reason text per kind | "saved-file format", "DSP time or voices", "device memory", "firmware slots" |
| E3 | Whether unclaimed hook sites are listed as pools | list all; list only claimed | only claimed |
| E4 | Whether every service with item kinds must answer `Q_LIST` in Phase 2, or shortcuts only | all four (machines, fx, lfo, shortcuts); shortcuts only | all four: the suite case is the same |

Follow-ups (decided, not in Phase 2):

- **G3: the DT2 source-page merge is deferred (Em).** DT2 stays at 8 machine sites (DN2 has 12 after the list-getter hook replaces the four list sites). The open problem: for an added machine type that has native pages, with page index `1 <= index < n`, a merged draw hook cannot force the knob page without clearing `0x90`, so the DT2 source-page hooks stay separate until that is solved.

- **DN2 page rows onto `PlatformTable`.** The DN2 page rows are not table rows yet: on a service stop `pagerows::forget_strings` points their name and title back at the stock row's strings by hand. As table rows the table's `remove_owner` would rewrite them to their boot values like the machine rows. A held MISSING machine row is vacated on a service stop (no owner holds it while the service is down); the machines service now carries its sticky map and the rows that read MISSING across a service reload (`State`, version 1: `services/machines/src/type_numbers/carry.rs`): the next copy plans its numbers from the carried map and holds those rows again at its start; a refused or absent carry starts as a first start.

- **The remaining old-fit use (Em, 2026-12-02).** Phase 2 deleted `take_fit`, `needs_of_uses`, `Reason::Fit` and the `caps` parameters of boot, live load and reload: counted resources are judged by the ledger (`plan_fit`), and CAPACITY's `DSP_COST` reads the pool `core.dsp_cost` (largest: the largest claim of `machines.voice_cost`). `dkheader::Needs` keeps its row and DSP-cost fields and `DkrtScan` its `need_*` words for the DIGIKIT menu's `dkrt_fit` and the hosts (`patchkit fit`, `fit-vectors.json`, `fit.ts`, `memory-core.ts`, `dktransfer`): a scan entry has no per-pool claims, so they judge a file's counted needs against CAPACITY by kind. Phase 3 replaces them together with CAPACITY v2 (the scan entry then carries per-pool claims, an ABI change), and `fits_now` keeps only the memory rule (`MemoryFit`: file size, arena, DSP area, alignment). A live load and a module reload do judge the fit in their check: `Rt::live_check_load` and `Rt::reload_check` put the new file's table where the manager reads it and ask the ledger (`check_load_fit`, `check_reload_fit_of`) before anything is touched, and a service closure reload checks the same before its take-down.

## Appendix A. Phase 1a code to rework in Phase 1

| Committed (superseded design) | Change |
| --- | --- |
| `vacate_holder` vacates every row and names a leaving package (`runtime/core/tables/src/platform_table.rs:284-299`; `platform_tables.rs:52-59`) | `remove_owner(owner)`: only the rows that service wrote; they are `Retiring` |
| `holder` field and the `Held` refusal in `open` (`platform_table.rs:15`, `:35-43`) | no holder check in the table; a row records its `owner`; a shared table has several |
| `vacate_consumer` leaves rows `Retiring` (`platform_table.rs:271-281`, `:375-384`) | module rows are `Free` at once |
| `park` keeps the leaving consumer and `add_at` answers `Waiting` (`platform_table.rs:173-191`, `:120-122`) | held at once; `TableError::Waiting` goes |
| `Row.leaving`, `polls` (`row.rs:21-22`) | `owner`, `since` |
| `ReaderClock::tasks_parked` and the idle rule on it (`reader_clock.rs:4`; `platform_table.rs:310-311`); `FakeClock::park` (`runtime/core/test-support/src/park_clock.rs`) | `passes()`; idle after the descriptor's grace; the fake counts passes and its file is renamed |
| `ROWS_MAX = 32` arrays and the capacity check against it (`lib.rs:35`; `platform_table.rs:16`; `table_desc.rs:41`) | row state from the descriptor's `state` block; descriptor fields `flags`, `grace`, `state` |
| `RowWriter` has no pointer check (`row_writer.rs:4-14`) | the module-range check in host and debug builds (T5) |
| Contract cases on parked tasks and leaving consumers (`test-support/src/table_contract/retire.rs:40-96`, `:183-195`; `lease.rs:30-49`) | rewritten to T3, T4 and K1 of section 12 |
| `PackageCode::vacate` and `quiet` documentation (`lifecycle/src/package/code.rs:60-71`) | names `remove_owner`. `free_when_idle.rs:26-54` needs no logic change: a module's `quiet` is always `Yes` |

## Appendix B. Stale statements in other documents (fix when touched)

- `tools/nx/layercheck/de-naming.mjs:15` says the runtime links the service crates; they are dev-dependencies [D].
- `docs/ARCHITECTURE.md:342` (menus are never freed, so a module with menus is never unloaded): core/ui detaches and retires them (`menu_owners.h:5-13`).
- `docs/ARCHITECTURE.md:101`, `:110` (no service uses the provider contract; parts up to describe 6): six services use it and there are nine part tags [D].
- `docs/ARCHITECTURE.md:168` says the LFO tick reads its table in the engine task; `keys.rs:139` says an interrupt handler.
- `packages/dkheader/src/keys.rs:6` and `sdk/sdk.toml:2216-2227` describe versions 1 to 3 and omit tags 14 to 16.
- `sdk/sdk.toml:2144` ("a new service is a row here") is removed by Phase 3.
- `docs/plans/digikit-hot-reload.md:38` (load the new part beside the old) conflicts with the closure reload [D].
- `hook-map.md` section 0 counts DN2 machine sites as 13; the verification corrects it to 14.
