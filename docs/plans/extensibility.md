# Extensibility: runtime tables, service contract, module needs

Status: agreed by Em 2026-12-01 (scope trimmed; two reviews). Base: main `3afb6eefc`. Static read only; nothing built or run. Target path `docs/plans/extensibility.md`.

Evidence marks: plain `file:line` = read in code this session. **[D]** = taken from `out/runs/extensibility/facts-*.md`, not re-read. **[O]** = open. Nothing is [V]. Byte figures are estimates: `patchkit size` fails on main [D, facts-sites section 4].

Payoff: a new service or resource costs no runtime, SDK-catalogue, patchkit or Workbench source edit; unload leaves no pointer into freed memory by construction; machine and effect row writes become host-testable through one seam (today only device tests reach them, `docs/ARCHITECTURE.md:61`). Scope trimmed by Em 2026-12-01 (named exceptions, section 1); estimate in section 10 (a prep phase, a pure-crates pre-PR and three PRs; about 30 working days, 50% confidence for the whole, higher for Phase 1). Stop points: after Phase 1a (pure crates), after Phase 1 (contract proven on fixtures) and after Phase 2 (services migrated).

## 1. Decisions in one table

| #   | Decision                                                                                                                                                                                                            | Reason                                                                       | Changes if                                                             |
| --- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------- | ---------------------------------------------------------------------- |
| A   | Header table v4 (`docs/plans/rc3-header-table-v4.md:60-76`) is the only format. Three extensions: NEEDS flag bit 1 (platform capability), RESOURCES `limit_src = 3` (table), tag 17 LABELS                          | Em decision 1. No item layout of v4 changes                                  | The boot capture cannot hold the wider tables (`keys.rs:61`)           |
| B   | Everything a module brings to a service is an item keyed `(service hash, local kind)`: a record (DKRG v2), a payload (`keys.rs:39-41`, already so keyed) or a DSP group (DSP section v6, deferred: exception 1)     | One identity, one claims rule, one listing for three carriers                | Exception 1 is taken up                                                |
| C   | `Provider` and its parts stay. Changes: `Query` gets core access and a contract op `Q_LIST`; `Describe::cap` stays for non-pool kinds only; DSP part v2 and the `ProcessorPart` fold are deferred (exceptions 1, 5) | Contract and suite exist (`contract.rs:9-42`, `parts.rs`)                    | Exceptions 1 and 5 are taken up                                        |
| D   | One owner `PlatformTable` in the system package; flash holds a descriptor per table (columns, optional fill and vacate functions). `fx_slots` and `voice_rows` stay out for now (exception 6)                       | Em decision 3 and Em's call of 2026-12-01                                    | A table must be filled at the core-only level; exception 6 is taken up |
| E   | Row verbs `add`, `add_at`, `hold`, `hold_free`, `park`, `put`, `release`; the lifecycle vacates a consumer's leased rows itself; a parked row keeps its leaving consumer until idle                                 | B1: sticky numbers and placeholders exist (`lfo.rs:148`, `unload.rs:92-100`) | never                                                                  |
| F   | Each table declares its reader classes; write, idle and stuck rules follow from the class                                                                                                                           | B3: a preempted task may hold a loaded pointer (`keys.rs:131-133`)           | A reader class with no observable idle point                           |
| G   | New lifecycle state `Retiring`, entered after `stop`; a retry runs only the quiet check; a bounded stuck rule retains memory and frees the manager                                                                  | B2 (`take_down.rs:154-176`)                                                  | never                                                                  |
| H   | One owner per fact: the ledger holds promises, `PlatformTable` holds rows, services hold no owner arrays                                                                                                            | N8 (`registry.rs:11`)                                                        | never                                                                  |
| I   | `ResourceLedger` wired; pools `(service, name)`; limits `number`, `profile:`, `init`, `table:`; `core.arena` and `core.dsp_area` are pools and `MemoryFit` adds the block rule                                      | v4 section 3(b); edges exist (`resources.rs:30-56`, `manifest.rs:123-133`)   | never                                                                  |
| J   | A platform capability is named by its platform module id; the image lists them in `platform_set`; one graph for patch time and load time                                                                            | N7, Em decision 1                                                            | never                                                                  |
| K   | Runtime limits a new service can hit become declared data (section 5.4)                                                                                                                                             | N5                                                                           | RAM of the wider arrays does not fit [O]                               |
| L   | `patchkit gen` writes one catalogue from the manifests; binaries hold hashes; LABELS carries the 4-character device text                                                                                            | Em decision 2                                                                | never                                                                  |
| M   | `[uses]` keys, SDK builder and import names and the `type` field switch outright, in Phase 1, so a module card breaks once (section 8)                                                                              | Em decision 7 and Em's call of 2026-12-01                                    | never                                                                  |
| N   | Reload stays "closure down, closure up" (`reload.rs:21-37`); service live reload is deferred (exception 3)                                                                                                          | N9 (`docs/ARCHITECTURE.md:85`)                                               | never                                                                  |

Named exceptions (deferred by Em 2026-12-01; each stays as-is meanwhile):

| #   | Exception                                                                                               | Stays as-is meanwhile, and why                                                                                                                                                                                                                                                                                                                                                                                            |
| --- | ------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1   | DSP section v6 and DSP part v2                                                                          | The DSP code path keeps today's section, `DspPart` and their writers untouched; it belongs with the parked DSP-hosts work. When unparked, ONE `DspHost` owns DSP code placement, linking, quarantine and the two-confirmed-blocks idle rule, with thin per-kind adapters (voice, fx, Syntakt peer) chosen by device capability, instead of separate `VoiceHost` and `FxHost`                                                                                                                                                                                                                                                                                                 |
| 2   | CAPACITY v2 wire change                                                                                 | Today's CAPACITY reply is filled from the ledger; the wire change touches every host and the foundation does not need it                                                                                                                                                                                                                                                                                                  |
| 3   | Service live reload, provider search at live load, orphans (RC2c)                                       | Service replacement needs a restart; this follows the foundation                                                                                                                                                                                                                                                                                                                                                          |
| 4   | Project-event and page tables                                                                           | Hooks; built at the second consumer (Em decision 5)                                                                                                                                                                                                                                                                                                                                                                       |
| 5   | Folding `ProcessorPart` into `Payloads`                                                                 | `ProcessorPart` stays; do it with the Syntakt session                                                                                                                                                                                                                                                                                                                                                                     |
| 6   | `fx_slots` and `voice_rows` in the platform table component (a named exception like menus, section 3.4) | DSP rows publish in steps after the code is acknowledged (`runtime/core/abi/src/provider/parts.rs:63-83`: `clear`, `row_step`, `loaded`); quarantine and retained states already belong to `DspState.phase` (`runtime/core/abi/src/dsp.rs:88-94`); a closure reload refuses DSP (`runtime/core/src/rs/src/package/lifecycle/reload.rs:34-41`, `:70-72`). Their limits use `profile:` sources (section 4.2). No `LinkRows` |

Rejected, one line each:

- Additive header changes beside v3: a runtime MINOR refuses older files anyway (Em).
- Global hashed kind ids: v4 keys records by service and local kind (Em decision 2).
- A flashed C table component per platform module: about 1 KB per device, a C harness per table, and the lifecycle could not enforce vacate.
- A flashed vacate function for machine types: columns express it as data.
- The quiet wait under `Detaching`: a retry would rerun release, restore, export and stop.
- Deferring only `PackageMemory::free` to a background list: a reload needs the memory and the row numbers before it brings the closure up.
- Counting service-held rows in the ledger: they are evictable caches of a sticky number; a claim would double-count on takeover.
- A `rows` service owning the claim policy: each table has one writing service.
- Porting `menu_owners` to `PlatformTable`: Em decision 4.
- A `LinkRows` writer for DSP rows: exception 6 keeps them on today's code.

## 2. Layers and the interface between each pair

```
 L4 modules (.dkm)   NEEDS, USES, KEYS; items (records, payloads, DSP groups); typed imports
        | A: items + imports + query          | P: header table -> planner verdict
 L3 services (.dks)  manifest: resources, items, exports, hooks, fills, requires
        | B: ProviderRow parts (runtime calls service)
        | C: CoreApi + TableHandle (service calls runtime)
 L2 runtime core     PackageManager, PackageGraph, ResourceLedger, PlatformTables, MemoryFit, Installer, PlatformSet
        | T: table descriptors and platform_set through the image info table
 L1 platform         one descriptor per table; requires; [limits]
 L0 firmware
```

### 2.1 Runtime to service (B) and service to runtime (C)

B changes, all at the one SVC_ABI bump of Phase 1 (every `.dks` is rebuilt for v4 anyway):

- `Provider::declare` reports only pools with an `init` limit. `declaration_matches` compares only those (today it requires equal counts, `resources.rs:60-69`), so `MAX_RESOURCES = 8` (`declarations.rs:5`) no longer bounds a service's pools.
- `Describe::cap` (`parts.rs:143`) stays for the kinds that are not pools (`MAP_ENTRIES` and `DSP_COST` are the largest: `sdk/sdk.toml:2135`, `:2139`); pool kinds are answered from the ledger. A new service's pools are not on the CAPACITY wire until CAPACITY v2 (exception 2); the Workbench reads them from the catalogue and the ledger report. `describe` and `table_check` stay (they run on another task, `parts.rs:151-154`).
- `Query` (`parts.rs:135-138`) becomes `query(&self, core: &dyn CoreApi, op: u32, req: &[u8], reply: &mut [u8])` and gains the contract op `Q_LIST` (section 2.3). The core argument lets a service read `table_consumer` and `table_row` while it answers. This is part of the one ABI bump.
- `DspPart` stays at version 1 (exception 1) and keeps its own row writers. The v2 form (service adds DSP rows through its handle, the ledger checks capacity, `check_types` becomes `check_bindings`) is recorded for the DSP-hosts work.

C gains the table handle:

```rust
// runtime/core/abi/src/table.rs (new; SVC_ABI file)
#[derive(Clone, Copy)] pub struct TableHandle(u8);          // opaque; one holder per table
#[derive(Clone, Copy, PartialEq, Eq)] pub struct RowId(pub u16);   // firmware number = info.first + row
pub struct TableInfo { pub capacity: u16, pub first: u16, pub columns: u8, pub leased: u16, pub held: u16 }

pub trait CoreApi {            // additions only
    /// Bind the calling provider as the holder of platform table `name` (a name hash). Only inside `start_in`.
    /// `E_MISSING`: the image has no such table. `E_PLAN_OWNER`: another provider holds it.
    fn table(&self, name: u32) -> Result<TableHandle, Status>;
    fn table_info(&self, t: TableHandle) -> TableInfo;
    /// Lease the first free row to `consumer` under `key`. `E_TABLE_FULL`, `E_EXISTS` (the key has a row).
    fn table_add(&self, t: TableHandle, consumer: ConsumerId, key: u32, row: &[u8]) -> Result<RowId, Status>;
    /// Lease row `at`: it is free, or held by the service (the placeholder is taken over, never vacated between). `E_BUSY` otherwise.
    fn table_add_at(&self, t: TableHandle, at: RowId, consumer: ConsumerId, key: u32, row: &[u8]) -> Result<(), Status>;
    /// A service-held row with no consumer (a placeholder for a saved number). Consumer removal does not vacate it.
    fn table_hold(&self, t: TableHandle, at: RowId, key: u32, row: &[u8]) -> Result<(), Status>;
    /// The same on the first free row, as the key subscriber scan picks one (`key_subscribers.c:19-33`): for a table with no saved numbers.
    fn table_hold_free(&self, t: TableHandle, key: u32, row: &[u8]) -> Result<RowId, Status>;
    /// Turn a consumer's leased row into a service-held row with `row` as its bytes (in `detach`). The leaving consumer stays recorded on the row until the table is idle for it (3.1).
    fn table_park(&self, t: TableHandle, at: RowId, row: &[u8]) -> Result<(), Status>;
    /// Rewrite one column of a leased or held row.
    fn table_put(&self, t: TableHandle, at: RowId, column: u8, bytes: &[u8]) -> Result<(), Status>;
    /// Vacate a held row (or a leased one before its consumer goes).
    fn table_release(&self, t: TableHandle, at: RowId) -> Result<(), Status>;
    fn table_row(&self, t: TableHandle, key: u32) -> Option<RowId>;
    /// The consumer of a row (0: free or held). One byte: callable from any task (for `Describe::describe`).
    fn table_consumer(&self, t: TableHandle, at: RowId) -> u8;
}
```

The card imports `dkc_table_open`, `_info`, `_add`, `_add_at`, `_hold`, `_hold_free`, `_park`, `_put`, `_release`, `_row`, `_consumer` are generated from `sdk/sdk.toml` like the other `dkc_*`. A service no longer parses an info layout: `key_table.rs` and the `key_abi` copy of shortcuts, `services/lfo/dks/src/image_table.rs` and the `rows_info` capacity words go [D].

### 2.2 Platform to runtime (T)

```c
/* sdk/include/dk/platform/table.h */
#define DK_TABLE_MAGIC 0x444b5054u  /* 'DKPT' */
enum { DK_READ_TASK = 1, DK_READ_UI = 2, DK_READ_ABOVE_UI = 4, DK_READ_IRQ = 8 };  /* the CTX_* classes of keys.rs:127-141 */
typedef struct dk_table_column {
    void    *base;        /* row 0 of this column */
    uint16_t stride;      /* bytes of one row of the column */
    uint16_t vacant_row;  /* the row of this column whose bytes are the vacant value (a gap row); 0xffff = `vacant_word` repeated */
    uint32_t vacant_word;
} dk_table_column;        /* 12 bytes */
typedef struct dk_table_desc {
    uint32_t magic;
    uint32_t name;        /* name hash, e.g. "key_subscribers" */
    uint16_t capacity;    /* rows the image reserves: devices/*.toml [limits] through patchkit */
    uint16_t first;       /* firmware number of row 0 (machine type, wave number) */
    uint8_t  readers;     /* DK_READ_* bits */
    uint8_t  ncolumns;    /* vacate walks the columns in order (hide first); fill walks them backwards (publish last) */
    uint16_t reserved;
    int32_t (*fill)(uint32_t number, const void *bytes);   /* 0: copy the columns */
    void    (*vacate)(uint32_t number);                     /* 0: copy the vacant values */
    const dk_table_column *columns;
} dk_table_desc;          /* 28 bytes and 12 per column */
```

A platform module declares it; patchkit fills `capacity` from the device file and collects the descriptors into one info entry `tables` (one of `info_max = 64`, `sdk/sdk.toml:2245`):

```toml
# runtime/platform/input/module.toml
[[table]]
name = "key_subscribers"
limit = "key_subscribers"      # a [limits] key; today a #define 4 [D, key_subscribers.h:18]
readers = ["ui"]
columns = [{ symbol = "key_slots", bytes = 4 }]
```

The image also gains the info entry `platform_set`: `(name hash of the module id, version)` for each applied platform module (section 6).

### 2.3 Service to module (A)

Every service offers the same five channels and nothing else:

| Channel        | Module side                                                                                                                                                                                                  | Service side                                                                                               |
| -------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ---------------------------------------------------------------------------------------------------------- |
| Declare        | an item of a kind the service owns: a record through a typed builder or `dk_record_add(ctx, service, kind, bytes, len)` (today without the service argument, `sdk/sdk.toml:824-829`); a payload; a DSP group | `[[service.record]]`, `[[service.payload]]`, `[[service.section]]`; parts `Records`, `Payloads`, `DspPart` |
| Claim, release | none: the packer derives USES from the items and the measured `[uses]`                                                                                                                                       | `[[service.resource]]`; the ledger claims at bring-up and releases at take-down                            |
| Attach, detach | none                                                                                                                                                                                                         | `Provider::attach`, `detach` (idempotent)                                                                  |
| Operate        | typed functions named by the rule of section 8                                                                                                                                                               | `[[export]]`                                                                                               |
| Query          | `dk_service_query` (the import is added when the first module needs it, Em decision 6); resident apps use `dkrt_service_query` today (`resident_query.rs:19-27`)                                             | `Query` part with core access and `Q_LIST`                                                                 |

The three carriers stay separate parts because they differ in transport, not in identity:

| Carrier   | In the file                                                                                                                      | Reaches the service as                            | Why a carrier of its own                                                 |
| --------- | -------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------- | ------------------------------------------------------------------------ |
| Record    | DKRG v2: `u32 service hash, u16 local kind, u16 len`                                                                             | `Records::apply`                                  | small, copied into the registry block                                    |
| Payload   | PAYLOADS item (`keys.rs:39-41`)                                                                                                  | `Payloads::install`, `retire` (`parts.rs:97-122`) | a body that stays in the staged file and installs over several UI passes |
| DSP group | DSP section v6 group (deferred, exception 1; today's section until then) `(service hash, u16 local kind, u16 stride, offset, n)` | `DspPart::check_sections`                         | entries the core's DSP loader places in SHARC memory                     |

A processor program (`ProcessorPart`, `parts.rs:191-212`) has the shape of a payload (check, staged install, stepped activation, stepped retire). Folding it into `Payloads` is deferred (exception 5): `ProcessorPart` and `PART_PROCESSOR` (`row.rs:34`) stay with the same key and claims. Condition [O] for the later fold: the consumer's `init` must not need the staged program, because a payload installs in the attach walk (`seams/package_code.rs:32-34`).

The contract op of `Query`:

```rust
// runtime/core/abi/src/provider/query_ops.rs
pub const Q_LIST: u32 = 1;      // ops 1..=0xff belong to the contract; a service's own ops start at 0x100
// request: u16 local kind (0: every kind), u16 cursor (0: first)
// reply:   u16 next cursor (0xffff: end), u16 n, then n items:
//          u32 key, u8 consumer (package id + 1; 0: held by the service), u16 local kind, u16 body bytes, body padded to 4
```

Worked example: shortcuts answers `Q_LIST` with one item per binding; the body is the id (16 bytes), the label (24), the two logical keys and the `disabled` and `inactive` flags (`bindings.rs:16-31`). A shortcuts manager reads every default binding and resolves each consumer to a module name with `dkrt_record_name` (`docs/ARCHITECTURE.md:338`). The body layout of each kind is in the service's public header. Queries run in the UI task, read without blocking and do not recurse (`resident_query.rs:28-40`). The local kind is a u16 in the request and in each item, like the record's (`u16 local kind`, 2.3).

### 2.4 Runtime to module (P): the planner

Input is header tables only. One verdict per package.

| Tag                         | v4 item                                                                                                                                                                                      | Note                                                                      |
| --------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------- |
| 1 NEEDS                     | 12: name hash, min version, flags (bit 0 hard, bit 1 platform capability)                                                                                                                    | extension: bit 1                                                          |
| 2 USES                      | 12: service hash, resource hash, count                                                                                                                                                       | v4                                                                        |
| 3 KEYS                      | group: service hash, local kind, n, keys                                                                                                                                                     | v4                                                                        |
| 4 KINDS                     | 12: local kind, length, handler entry                                                                                                                                                        | v4                                                                        |
| 5 SLOTS, 6 HOOKS, 7 EXPORTS | 12, 8, 8, as written today (hook word of 0.14, `keys.rs:90-103`)                                                                                                                             | v4(c) is already in code (`keys.rs:91-92`)                                |
| 8 RESOURCES                 | 24: name hash; limit value; `limit_src` u8 (0 number, 1 profile key, 2 init, 3 table name); aggregate u8; `scale_src` u8; reserved; scale; draws-from service hash; draws-from resource hash | extension: value 3                                                        |
| 9 to 16                     | PROVIDES, BIND, FW, FWNAMES, SITES, CALLBACK_ORDER, SERVICE_IMPORTS, PAYLOADS unchanged; each valid by role, not by version                                                                  | `valid_tag` and `Table::version` (`keys.rs:190-200`, `:371-384`) collapse |
| 17 LABELS                   | 8: name hash, 4 ASCII characters                                                                                                                                                             | extension: device text for a hash the menu shows                          |

`[limits.format] table_version = 4` (today 3, `sdk/sdk.toml:2239`); runtime 0.14.1 to 0.15.0 (`sdk/sdk.toml:8`, `:14`). v4(d), the Settings part, is not adopted (`docs/ARCHITECTURE.md:102`).

```rust
// runtime/core/abi/src/plan.rs
pub enum Reason {
    NeedVersion,
    NeedMissing(u32),         // a service or a platform capability (name hash)
    UnownedKind(u32, u32),    // service hash, local kind
    DuplicateOwner(u32),
    DuplicateKey(u32, u32),   // service hash, key
    Short(u32, u32),          // pool owner hash, pool name hash; replaces Fit(u8) (plan.rs:20)
}
```

`Reason::detail()` keeps two words (`plan.rs:44-60`), so LOADS v2 keeps its layout.

## 3. The platform table component

### 3.1 One owner

```rust
// runtime/core/tables/src/platform_table.rs (crate dkrt-tables, no_std, pure)
pub struct PlatformTable { desc: TableDesc, holder: Option<PackageId>, rows: [Row; ROWS_MAX] }
enum RowState { Free, Leased, Held, Retiring, Stuck }
struct Row { state: RowState, consumer: u8, leaving: u8, polls: u16, key: u32 }   // 8 bytes; `leaving`: a parked row's old consumer until idle

impl PlatformTable {
    pub fn bind(desc: TableDesc) -> Result<Self, TableError>;
    pub fn open(&mut self, holder: PackageId) -> Result<(), TableError>;      // one holder
    pub fn add / add_at / hold / hold_free / park / put / release              // as in 2.1, each over `&mut impl RowWriter`
    pub fn vacate_consumer(&mut self, w: &mut impl RowWriter, c: ConsumerId) -> u32;   // Leased rows of c -> Retiring
    pub fn vacate_holder(&mut self, w: &mut impl RowWriter) -> u32;            // every Leased and Held row -> Retiring; holder = None
    pub fn sweep(&mut self, clock: &impl ReaderClock) -> u32;                  // Retiring -> Free where idle, and a parked row's `leaving` -> 0; counts polls; -> Stuck at the limit
    pub fn quiet(&self, p: PackageId) -> Quiet;                                // Wait while any row of p is Retiring or names p as `leaving`; Stuck at the limit; else Yes
    pub fn report(&self) -> TableReport;                                       // name, capacity, leased, held, retiring, stuck
}
pub trait RowWriter { fn fill(&mut self, d: &TableDesc, row: u16, column: u8, bytes: &[u8]) -> Result<(), TableError>;
                      fn vacate(&mut self, d: &TableDesc, row: u16); fn settled(&mut self, d: &TableDesc, row: u16) -> bool; }
pub trait ReaderClock { fn tasks_parked(&self) -> bool; fn blocks(&self) -> u32; }
// runtime/core/tables/src/platform_tables.rs
pub struct PlatformTables { tables: [Option<PlatformTable>; TABLES_MAX] }      // bind_all, open, vacate_consumer, vacate_holder, sweep, quiet, report
```

Writers in the system package: `MaskedRows` (ColdFire memory). `FakeRows` in test support. DSP rows keep today's code (exception 6). About 3 KB of state at `TABLES_MAX = 12`, `ROWS_MAX = 32`.

Invariants:

1. **Vacate replaces every column of the row with its vacant value at once.** New readers see no pointer into package memory.
2. **A row is not reused, and the memory its bytes pointed into is not freed, until the row is idle for every reader class of the table** (3.2).
3. **Numbers are the service's policy.** The component never renumbers: `add_at` puts a saved number back, a held row keeps a number with no consumer, and a takeover of a held row writes the new bytes without a vacant state between.
4. **A parked row keeps its leaving consumer until idle.** `park` turns a Leased row into a Held row at once (a new reader sees the service's bytes), but the old consumer stays recorded as `leaving`, so `quiet(p)` stays `Wait` and the memory of p is not freed while a task-read reader may still hold a pointer from before the park. This is the path of the sticky reload (`services/machines/src/unload.rs:92-100`). `sweep` clears `leaving` when the table is idle for the row's readers.
5. **Consumer removal is generic.** The lifecycle calls `vacate_consumer`; a service writes `detach` code for rows only to park one or to order a teardown. A row the consumer still leases after `detach` is vacated, not reported as a fault.

### 3.2 Reader classes: write, idle and stuck rules

| Reader class                                               | Write                                                                                                                                                                                                                                       | Idle after a vacate                                                                                                                                                                                             | Stuck                                                    |
| ---------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------- |
| UI task (`CTX_UI`)                                         | plain copy; table calls and the lifecycle run in the UI task, never inside a reader (as `shortcuts.rs:254-256` argues for the key walk)                                                                                                     | at once                                                                                                                                                                                                         | never                                                    |
| Above the UI task or interrupt (`CTX_ABOVE_UI`, `CTX_IRQ`) | every column under one interrupt mask, or the descriptor's function, which masks (`lfo-table.h:33-38`); `machine_types`: count, bound and row pointer under one IPL 7 mask, row published last, vacated in reverse (Phase 0 findings below) | at once: neither can be inside a read while the UI task runs (`keys.rs:136-141`)                                                                                                                                | never                                                    |
| Task below the UI task (`CTX_TASK`)                        | pointer words last on fill; vacate under the mask                                                                                                                                                                                           | when every task of the port file's park list is parked, observed under the mask after the vacate: the installer's `Gate` (`runtime/core/src/rs/src/package/loader/install.rs:70-86`, `PARKS_MAX` 4; `:137-148`) | after 4096 sweeps (the menus' value, `menu_owners.h:46`) |

A table with several classes waits for all of them. SHARC readers are not a class here: DSP rows stay on today's code (exception 6). A copy the firmware builds from rows (the machine list, the selection view) is not a reader class: the owning service rebuilds it, as machines does in `stop` (`machines.rs:301-312`). Without park facts in the port file a task-read row is never idle. The idle rule depends on that park list, so Phase 0 collects static firmware evidence (section 10) that every below-UI reader of `param_rows` and `machine_types` runs in a parked task, on DT2, DN2 and Syntakt, and that Syntakt's port has park facts. Fallback if it does not hold for a table: that table's rows stay with today's writers until it is proven. Machine unload is never turned into `E_BOOT_ONLY` for this.

Phase 0 findings (static, one agent, all [D]; `out/runs/extensibility/facts-readers.md`; a second agent is verifying against image bytes):

- DT2 and DN2: every below-UI reader of `param_rows` and `machine_types` (BgWorker jobs, the console task for `#PLAY_PATTERN`) runs in a task on the port file's park list (BgWorker p2, console p2; 2 of `PARKS_MAX` 4). No other task below the UI task (p6) reaches a reader, so the task-read idle rule holds there.
- Syntakt: the same two readers exist, but the st port has no park facts (the four `cf.rtos.value.*` rows are `devices = ["dt2","dn2"]`), so `Gate.parks` is `None` and a task write answers `E_IMPORT`. **"Syntakt park facts in `ports/fw`" is a Phase 1 prerequisite**: the four rows standardised with dt2 and dn2 through the firmware-query skill (facts being gathered in `out/runs/extensibility/st-park-facts.md`). Fallback until present: Syntakt's machine and param rows keep today's writers, and machine unload is never `E_BOOT_ONLY`.
- Interrupt level, all three devices: `vector_191_handler` (IPL 5 on DT2 and DN2; Syntakt's IPL not checked [O]) reaches the machine permit reader (dt2 0x400da514, dn2 0x400dc2fe, st 0x400a64f2), and on DN2 the `mf_frametype` hook (`services/machines/dks/src/hooks-dn2.s`) reads the registry rows (`T_FIRST`, `T_COUNT`, `T_ROWS`, `O_OWN`, `O_CLONE`) at interrupt level, unmasked. No interrupt reader of `param_rows` was found. These readers cannot be parked.
- **Rule for `machine_types`**: the writer writes the count, the bound and the row pointer under one IPL 7 mask, and publishes the row last: a fill writes every word of the row first and only then makes it visible; a vacate runs in reverse (hide the row first, then change its words). An interrupt reader never sees a half-written row. `param_rows` need no interrupt discipline. Exit proof: a host test of the write order over `FakeRows` (the fake records each write and the mask state; publish is last, vacate reverse) in Phase 1, and one device fact in the end batch (section 9).

`E_BOOT_ONLY` stays only for a service with a `CTX_IRQ` hook (`keys.rs:139-141`). A site that an interrupt reads is live-reloadable only as a table row.

### 3.3 The tables

| Table                                             | Platform module | Columns                                                                                                     | Readers                          | Numbering                                                  | Held rows                                                         | Vacant                                                  |
| ------------------------------------------------- | --------------- | ----------------------------------------------------------------------------------------------------------- | -------------------------------- | ---------------------------------------------------------- | ----------------------------------------------------------------- | ------------------------------------------------------- |
| `key_subscribers`                                 | core/input      | routine pointer, 4 rows (`key_subscribers.c:11`)                                                            | UI                               | first free                                                 | none                                                              | null                                                    |
| `lfo_waves`                                       | core/lfo-table  | functions `lfo_table_set`, `lfo_table_clear` (`lfo-table.h:33-38`), 8 rows from 7                           | above-UI or interrupt            | `add_at`: the saved wave number (`lfo.rs:148`, `:159-194`) | none                                                              | the stock sine entry                                    |
| `machine_types`                                   | core/rows       | dispatch row, names, permission, per-type byte, page map, three RAM maps (`type_tables.rs:15-19`, `:22-59`) | UI, task, above-UI [D]           | `add_at`: the sticky type (`docs/ARCHITECTURE.md:52`)      | MISSING placeholder while the number is held (`unload.rs:92-100`) | the gap row of each column (`rows/module.toml:641-646`) |
| `param_rows.machine`, `.fx`, `.send`              | core/rows       | 60-byte row [D]                                                                                             | UI, task (about 110 readers [D]) | first free                                                 | none                                                              | the template row                                        |
| `page_rows` (Digitone II; `digitone-ii.toml:215`) | core/rows       | 0x2c row [D]                                                                                                | UI                               | first free                                                 | none                                                              | the fallback row                                        |

The table owner covers the ColdFire-memory tables only. `machine_types` needs no flashed code: what `type_tables::release` and `reset_machine_row` write (`type_tables.rs:170-189`, `unload.rs:16-73`) is the gap row of each column. [O] to verify against image bytes by a second agent in Phase 1: that each per-type table's gap row holds exactly those bytes on DT2, DN2 and Syntakt. If one does not, patchkit writes it so; a flashed function is the fallback (about 200 B per device).

Not tables:

| Site                                                      | Stays                                    | Reason                                                                                                                             |
| --------------------------------------------------------- | ---------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------- |
| `[[slot]]` and `[[fill]]`                                 | Installer entries                        | one fill per slot; the installer restores it                                                                                       |
| Task-context hooks with one consumer (33 hooks [D])       | `[[hook]]`                               | `docs/ARCHITECTURE.md:132-136`; the installer parks tasks                                                                          |
| Sample pool                                               | `core/sample-pool` API                   | device-specific backing behind one interface                                                                                       |
| UI menus and settings rows                                | `menu_owners`                            | 3.4                                                                                                                                |
| `fx_slots`, `voice_rows` (DSP rows)                       | today's DSP code (`DspPart`, `DspState`) | exception 6: stepped publish after acknowledgement, quarantine and retained phases in `DspState.phase`, DSP closures refuse reload |
| Project events, page descriptor table, DT2 type-page data | hooks                                    | built at the second consumer (Em decision 5)                                                                                       |

### 3.4 Menus

`menu_owners` keeps its retire code (`menu_owners.h:24-43`, `:71-72`). It reports through `TableReport` as the row `core/ui.menus`: capacity `UI_MENU_SLOTS`, leased `ui_menu_owners_used`, retiring `ui_menu_owners_pending` (`menu_owners.h:19`, `:75-78`), stuck from its `stuck` op. The lifecycle does not wait on it. This is safe because `cut` removes every module pointer at detach (`menu_owners.h:28-29`), so a pending menu holds nothing of the freed module. Rule for later sites: fixed-size rows in a flashed array join `PlatformTable`; anything else keeps its own retire code and reports through the same shape.

## 4. Resources and the claims ledger

### 4.1 Declaring a resource

```toml
# services/fx/dks/module.toml
[[service.resource]]
name = "slots"                  # the pool fx.slots
limit = "profile:fx_slots"      # a device profile key (exception 6: not a table)
label = "FX"                    # LABELS item; device text, at most 4 characters

[[service.resource]]
name = "cost"
aggregate = "sum"
draws_from = "core.dsp_cost"

[[service.record]]
name = "effect"
kind = 1                        # local to fx
len = 0x1a4
claims = { slots = 1 }

[[service.section]]             # a DSP group of the DSP section
name = "effect"
kind = 1
```

The parser exists (`packages/patchkit/src/service_resource.rs:28-41`); `table:` (for the ColdFire tables of 3.3), `label`, `claims`, `[[service.payload]]` and `[[service.section]]` are added, and the packer writes RESOURCES for the first time (`service_resource.rs:1-2`).

### 4.2 One capacity source, one owner per fact

| Limit form      | Authoring source                                                                   | Run-time value                                              |
| --------------- | ---------------------------------------------------------------------------------- | ----------------------------------------------------------- |
| `table:<name>`  | the `[limits]` key the platform `[[table]]` names (ColdFire tables only)           | the descriptor's `capacity` in the flashed image            |
| number          | the service manifest                                                               | the packed number                                           |
| `profile:<key>` | `devices/*.toml` (`fx_slots`, `send_slots`, `dsp_voices` and the other DSP limits) | resolved by hash from the generated profile (v4 decision 5) |
| `init`          | service code                                                                       | `Provider::declare`                                         |

The image word decides for anything flashed, so a card package newer than the image cannot disagree with it. This removes the three disagreeing copies [D, facts-sites section 3]: `lfo_waves`, key slots, machine types.

| Fact                                                              | Owner                                                   | No longer kept by                                                                                                                                             |
| ----------------------------------------------------------------- | ------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| How many units of a pool a consumer may take (promise, from USES) | `ResourceLedger`                                        | `fit::Needs`, `take_fit` (`admission.rs:51-108`)                                                                                                              |
| Which row a consumer has, which rows the service holds            | `PlatformTable`                                         | `MACH_OWNER` (`registry.rs:8-11`), `param_owner`, `page_owner` (`unload.rs:108-131`), the shapes owner (`lfo.rs:144`), the key slots (`key_subscribers.c:11`) |
| Capacity shown to a person                                        | `ResourceLedger::report` joined with `TableReport`      | `Describe::cap` for pool kinds, `CAP_CEILING`, the `cap_*` image words [D]                                                                                    |
| The number a saved project names                                  | the service's sticky map in settings (`lfo.rs:159-194`) | unchanged; the table stores the row, not the policy                                                                                                           |

Held rows are not claims: they cache a number for an absent module and the service evicts them for a consumer. A stuck row lowers its pool's limit by one until restart (`ResourceLedger::lower`, new), so admission never promises a row the table cannot give. The suite asserts, for a table-backed pool, that a consumer's leases equal its claim after attach.

### 4.3 Core pools and the DSP rule

Declared by `Manifest::core_resources` (empty today, `manifest.rs:123-125`; declared at init, `manager.rs:115-120`): `core.modules`, `core.selection`, `core.services` (the provider slots), `core.arena`, `core.stage`, `core.dsp_area`, `core.dsp_cost`. Record bytes are a claim on `core.arena` (v4 section 3(b)). The ledger counts bytes; `MemoryFit` keeps the largest-block and alignment rule the ledger cannot express [D, `fit/src/lib.rs:118-134`].

`machines.voice_rows` and `fx.slots` use `profile:` limits. `machines.voice_cost`: `aggregate = "max"`, `scale = "profile:dsp_voices"`, `draws_from = "core.dsp_cost"`. `fx.cost`: `sum`, same parent. The DSP arm of `fits_now` goes.

### 4.4 Admission

One path in bring-up order: graph (needs, versions, cycles, platform capabilities), owners and keys (`admission.rs`, the fit code removed), `MemoryFit`, then `ResourceLedger::fits_with` through `plan_fit` (`resources.rs:99-171`). A shortage is `Reason::Short(owner, name)`.

### 4.5 What replaces what

| Hard-wired today                                                                   | Replaced by                                                                                                                                         | Phase |
| ---------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------- | ----- |
| `[records.kinds]`, `[records.resources]` (`sdk/sdk.toml:2177-2196`)                | local kinds and pools in the service manifests                                                                                                      | 1     |
| `fit::Needs` domain fields (`fit/src/lib.rs:285-299`), `needs_of_uses`, `take_fit` | USES items and the ledger                                                                                                                           | 1     |
| module `[uses.<dev>]` fixed keys                                                   | measured pools only, keyed by pool name; counted pools are derived from items                                                                       | 1     |
| CAPACITY reply by kind id (`sdk/sdk.toml:2123-2142`)                               | the same wire, filled from the ledger through a generated kind-to-pool map (v4 decision 3); CAPACITY v2 is deferred (exception 2), so the map stays | 1     |
| `Describe::cap` for pool kinds, `CAP_CEILING`, `cap_*` info words                  | ledger and table reports; `cap` stays for non-pool kinds                                                                                            | 1, 2  |
| `pk_needs` 11 fields, `fit.ts` fixed fields, `KIND_NAMES` [D]                      | `Wants = { pool, units }[]`, labels from the catalogue                                                                                              | 3     |

### 4.6 The single generated source

`patchkit gen` writes `sdk/gen/catalogue.json` and `packages/workbench-core/src/gen_resources.ts` from `devices/*.toml [limits]`, every platform `[[table]]` and `requires`, every service manifest (service, version, resources, items, requires) and the core pools. Consumers: patchkit pack and fit, patchkit.wasm, Workbench, `dk-session` (names for hashes), docs. `patchkit gen --check` is the freshness gate. A hash the catalogue does not know is shown as hex with its LABELS text if the file has one.

## 5. The uniform service contract

### 5.1 What every service has

| Part         | Form                                                                                                | Suite check                                                       |
| ------------ | --------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------- |
| Identity     | `[module] role = "service"`, `service`, `version`, `callback_order`, `requires`                     | `patchkit service-check`                                          |
| Lifecycle    | `Provider` (`contract.rs:9-42`)                                                                     | attach, detach idempotent, stop                                   |
| Resources    | `[[service.resource]]`; none is allowed, stated                                                     | a claim over the limit is `Short`; used returns to 0 after detach |
| Items        | `[[service.record]]`, `[[service.payload]]`, `[[service.section]]` with `claims`; a free `validate` | the existing 15 cases (`test-support/src/contract.rs:1110-1129`)  |
| Platform use | table handles, `[[hook]]`, `[[fill]]`; no info parsing                                              | after stop, no row of the holder is leased or held                |
| Operations   | `[[export]]`, named by the rule of section 8                                                        | `service-check`                                                   |
| Query        | `Q_LIST` for every item kind it owns; own ops from 0x100                                            | the list equals the attached items with their consumers           |
| State carry  | `State` only for state that neither settings nor re-applied items rebuild                           | export, import, `import(None)`                                    |
| Statuses     | the generic set; detail in the detail words                                                         | no new global `E_*` for a service                                 |
| Owner type   | the concept noun; no `Owner` alias in `dks/`                                                        | layout check                                                      |

### 5.2 Existing services against it

| Service   | Pools                                                          | Tables                                                                                             | Must change                                                                                                                                                                                                                                                                                                                                                 |
| --------- | -------------------------------------------------------------- | -------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| shortcuts | `bindings` = 16 (`bindings.rs:9`)                              | `key_subscribers`                                                                                  | handle replaces `key_table.rs`, `key_abi`, subscribe and unsubscribe in `start_in` and `stop` (`shortcuts.rs:245-259`); `Q_LIST`                                                                                                                                                                                                                            |
| lfo       | `shapes` = `table:lfo_waves`                                   | `lfo_waves`                                                                                        | `add_at` from the sticky map; drop `MAX_SHAPES` and the owner array; typed builder `dk_lfo_shape_add`; `Q_LIST`                                                                                                                                                                                                                                             |
| fx        | `slots`, `send_slots`, `param_rows`, `cost`                    | `param_rows.fx`, `.send` (`fx_slots` on today's DSP code, exception 6)                             | start-time image refusal (`docs/ARCHITECTURE.md:118`) becomes a platform need; `Q_LIST`                                                                                                                                                                                                                                                                     |
| machines  | `types`, `param_rows`, `page_rows`, `voice_rows`, `voice_cost` | `machine_types`, `param_rows.machine`, `page_rows` (`voice_rows` on today's DSP code, exception 6) | owner arrays, `forget_descriptor_strings` (`registry.rs:120-129`) and `type_tables::release` become table calls; MISSING rows through `park` and `hold`; the info tables stay in the Phase 1 image and the service reads them until Phase 2 (`services/machines/src/registry.rs:52-72`); one "max types" value; `Describe` reads `table_consumer`; `Q_LIST` |
| samples   | `tracks` [O: the unit a track-table group claims]              | none                                                                                               | pool; the track table stays on today's DSP section (exception 1); `Q_LIST`                                                                                                                                                                                                                                                                                  |
| project   | none                                                           | none                                                                                               | `tick = glue::tick` becomes the `Tick` part [D]; `Q_LIST` over its slots; it is the `State` reference                                                                                                                                                                                                                                                       |

`services/rows` and `services/bitmap` stay build-time libraries (`docs/ARCHITECTURE.md:36`).

### 5.3 Where a resource belongs

1. A capacity of a firmware table family: the service that holds the table. A second writer is refused; others go through the holder's API.
2. Memory, DSP time, card or record slots common to all: a core pool.
3. A new service only for a new table family, a new closed list, or a shared run-time facility with a policy and no owner.
4. A request that fits none of these is a design question, not a default new service.

### 5.4 Runtime limits a new service meets (N5)

| Limit today                                                                                                                      | Decision                                                                                                                                                                                                                                      | What stays, and why                                                                                                      |
| -------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------ |
| `provider_max = 8`: six services and the port file use seven (`sdk/sdk.toml:2240`, `docs/ARCHITECTURE.md:85`)                    | The port file leaves the provider count; the bound rises to `provider_max = 12` in Phase 1 and is the pool `core.services`, so running out is `Short(core.services)`                                                                          | A bound stays: it sizes static arrays (`dsp.rs:156-160`, `ledger.rs:14`). RAM cost [O], measured in Phase 1              |
| `MAX_RESOURCES = 8` per service (`declarations.rs:5`)                                                                            | Bounds only `init` pools (2.1)                                                                                                                                                                                                                | The header item count bounds the rest                                                                                    |
| `MAX_POOLS = CAP_MAX` = 20 (`runtime/core/fit/src/ledger.rs:12`, `runtime/core/sdk/src/gen_abi.rs:28`)                           | Phase 1 decouples the ledger's pool bound from `CAP_MAX` (the CAPACITY reply stays at 20 until CAPACITY v2, exception 2) and sizes it as data from the catalogue; claims get a bound of their own, not consumers times pools (`ledger.rs:17`) | Fixed-size ledger                                                                                                        |
| The runtime crate names service crates (`de-naming.mjs:14-18`)                                                                   | They are `[dev-dependencies]` of its host tests (`runtime/core/src/rs/Cargo.toml:24-41`). A new service adds none: its proof is its own crate's suite and the device batch. `dks_decls.rs` moves to `patchkit service-check` [D]              | The six shipped crates stay for the boot-effects snapshot (`docs/ARCHITECTURE.md:104`), which runs service code natively |
| The DSP section names voices, effects and the track table (`dsp.rs:26-35`, `:168-191`; `dsp/mod.rs:278-290`, `:311-315`, `:342`) | Deferred (exceptions 1 and 6): today's section and rows stay; the core routes by kind                                                                                                                                                         | A new service with SHARC entries needs a core edit until the DSP-hosts work                                              |
| `[[service]]`, kinds, `record_rules.rs:14-22`, `fit.ts`                                                                          | Generated or deleted (section 5.5)                                                                                                                                                                                                            | none                                                                                                                     |
| `BOOT_TABLE_MAX = 640` (`keys.rs:61`)                                                                                            | Measured in Phase 1; machines needs about 700 bytes with six pools                                                                                                                                                                            | A capture bound stays                                                                                                    |

No runtime change is then needed when the service uses only tables in the image's list, existing slots, hook sites the port file lists, the existing parts and the core pools. A new table, slot or `[limits]` key is a platform extension (flashed; Em decides). A new hook site alone is port data on the card (`docs/ARCHITECTURE.md:67`).

### 5.5 Adding a service end to end

| File                                                                                       | Today                     | After                                                                                           |
| ------------------------------------------------------------------------------------------ | ------------------------- | ----------------------------------------------------------------------------------------------- |
| `services/<name>/` (crate, `dks/`, tests, README)                                          | yes                       | yes                                                                                             |
| `Cargo.toml` workspace member                                                              | one line                  | `"services/*"` glob                                                                             |
| `sdk/sdk.toml` `[[service]]`, `[records.kinds]`, `[records.resources]`, `[capacity.kinds]` | edits                     | generated from the manifest or deleted                                                          |
| `packages/patchkit/src/record_rules.rs` and its dependency                                 | one line each             | generated crate `packages/patchkit/rules`; a service outside the repo is validated at load only |
| `runtime/core/src/rs/Cargo.toml`, `handlers/dks_decls.rs`                                  | one line each [D]         | none                                                                                            |
| `packages/workbench-core/src/modules/fit.ts`                                               | fields for a new resource | none                                                                                            |
| `ports/fw/*.toml`                                                                          | when it hooks a new site  | the same                                                                                        |

Acceptance (Phase 3): a fixture service added in its folder only, with `patchkit objdiff` showing the resident object and the system package unchanged.

## 6. The module needs model

One list of needs per package, three kinds, one graph. It is the same for a content module, a service and a flashed platform module.

| Need                | Written by hand                                                                                     | Packed as                       | Met by                     | Refusal                      |
| ------------------- | --------------------------------------------------------------------------------------------------- | ------------------------------- | -------------------------- | ---------------------------- |
| Service API         | nothing for SDK imports; `[[service_import]]` for a local API (`local-ping-user/module.toml:17-20`) | NEEDS (hash, min version, hard) | a loaded provider          | `NeedMissing`, `NeedVersion` |
| Resource            | nothing for counted pools; `[uses.<dev>]` for measured ones                                         | USES (service, pool, units)     | the ledger                 | `Short`                      |
| Platform capability | `requires = ["core/usb-bulk"]` (`usb-fast/module.toml:14`)                                          | NEEDS with bit 1                | the image's `platform_set` | `NeedMissing`                |

One naming for capabilities (N7): the name is the platform module id, the hash is `name_hash("core/usb-bulk")`.

- `[handle] services` (`sdk/sdk.toml:38`) loses `ui`, `input`, `usb_bulk`, `dsp_link`, `sdhc_large`. An import's `requires = "core/ui"` (`sdk/sdk.toml:230-232`) is its need; `service =` on an import names only `runtime` or a `.dks` service.
- `CoreApis` (`manifest.rs:38-59`) is replaced by `PlatformSet`: `runtime` at the runtime version and the entries of `platform_set`. Today a need named `usb_bulk` is always met, whether or not the image has the module.
- Hardness does not change behaviour: an explicit `requires` is hard; a need derived from an import is soft when the import has an `absent` stub, so a UI module still loads on an image without core/ui (`docs/ARCHITECTURE.md:334`).
- A service's `requires` (fx: core/rows, core/dynfx [D]) and each `table:` limit pack as hard platform needs. The planner refuses the file before anything is placed.

Platform modules use the same model at patch time: `patchkit apply` builds the `PackageGraph` from their `requires` (its own closure loop, `apply.rs:208-249`, goes) and checks image pools in a `ResourceLedger`: `image.info` (64 entries), the bytes of each region, each `[[table]]` capacity against `[limits.max]`. It writes `platform_set` from the applied set. A refusal has the planner's shape and `patchkit explain` prints it.

What the packer derives: NEEDS from imports, from the service of each item, from `requires`; USES from items times `claims` and from `[uses]`; KEYS from `<module id>:<local id>`, unchanged.

Workbench, from the catalogue and the header: dependency chips per module (services with version, capabilities marked "flashed"), each green or with the refusal reason; a source module shows its needs before compile [D, `compatibility.ts:88-91`]; one fit row per pool; "image lacks core/usb-bulk: flash a set that has it" for a platform refusal.

## 7. Lifecycle and hot reload

States are those of `state.rs:6-28` plus one, last in the order: `Retiring` (detached, vacated, released, restored, exported, stopped; its rows wait for the firmware).

Take-down of one package (`take_down.rs:132-184`), additions in bold:

Contexts of the readers (Phase 0 [D], 3.2): task readers (BgWorker, console) are parked by the installer's `Gate`; the interrupt readers of `machine_types` (`vector_191_handler`, IPL 5, and the DN2 `mf_frametype` hook) cannot be parked, so every `machine_types` write in steps 1 to 2 runs under one IPL 7 mask with the row pointer published last and vacated in reverse. Syntakt has no park facts until the Phase 1 prerequisite lands: its machine and param rows keep today's writers.

1. `detach` in reverse callback order; `Pending` keeps `Detaching` (unchanged, `take_down.rs:141-151`). A service parks or orders rows here; a parked row keeps its leaving consumer (3.1).
2. **`PackageCode::vacate(p)`**: `PlatformTables::vacate_consumer(p)`, and for a service `vacate_holder(p)`. Idempotent, so a retry from `Detaching` or `RestorePending` may repeat it.
3. Deactivate; ledger release and withdraw; installer restore (`RestorePending` on busy; a retry starts here, unchanged). `RestorePending` is the state before `stop`: entries are not yet restored. `Retiring` is the state after `stop`: every step ran and only the idle wait is left.
4. `export_state` for a reload; `stop`.
5. **Set `Retiring`. Then `PackageCode::quiet(p)`:**
   - `Yes`: unbind, free, remove.
   - `Wait` (a Retiring row, or a parked row that still names p as its leaving consumer): `LifecycleError::Busy`; the take-down stays pending. **A retry that finds `Retiring` runs step 5 only**, so release, restore, export and stop run once.
   - `Stuck`: `PackageMemory::retain(p)` (new: the block stays claimed until restart and counts as used), unbind, remove from the live set, `OperationReport::retained` names the package (the one meaning of "retained" in this plan: memory kept until restart; the existing DSP phase `PH_RETAINED`, `dsp.rs:91-94`, is a different, DSP-only state and is called by that name), the log gets one event, each stuck row lowers its pool by one. The pending take-down goes on.

The code change is a split of `take_down_package` into `wind_down` (steps 1 to 4) and `free_when_idle` (step 5). The wait is bounded by the stuck limits of 3.2, so `refuse_while_pending` (`manager.rs:158-159`) cannot wedge later operations. After a retained package a reload brings its closure up if the arena still fits; otherwise the module is refused with `Short(core.arena)` and the manager is free.

`PlatformTables::sweep` runs once per UI pass before the manager's `step`. `Loader::package_retire_ready` (`docs/ARCHITECTURE.md:79`) keeps its file, I/O and DSP-rows checks: DSP rows are not in `PlatformTable` (exception 6).

Reload is one generic operation over the closure (`reload.rs:21-37`): order, fit with the closure's pools returned (`:41-63`), `can_stop`, take down, bring up, `services_up` numbering. Reloading a service reloads its consumers. Bring-up is unchanged; `import_state` precedes install (`seams/package_code.rs:53-57`).

Service live reload, provider search at a live load and orphan services are deferred (exception 3); until then service replacement needs a restart (`docs/ARCHITECTURE.md:85`, `:89`). `State` carry stays in the contract.

Refusals, one order and one shape (`reload/refusal.rs:54-75`): safe mode, damaged memory, transport, open upload, card busy, the module's open DIGIKIT settings page; then `E_BOOT_ONLY` for a `CTX_IRQ` hook or a task-read table without park facts; then graph and fit of the new closure; then each `can_stop`.

Honest limits:

- A closure with SHARC entries is not reloaded: the job refuses it with `E_BOOT_ONLY` (`runtime/core/src/rs/src/package/lifecycle/reload.rs:34-41`, `:70-72`). DSP unload is a take-down on today's DSP path (stepped rows after acknowledgement, `DspState.phase`), not a reload. No in-place DSP code swap.
- A saved number is safe only where stock readers accept the vacant or placeholder row.
- A reload is not atomic: a failed bring-up leaves vacant or MISSING rows, not the old version.
- The runtime's own tables and the port file change only at restart.

## 8. Naming and layout

| Concept                        | Owner noun                          | File                                                                                        | Verbs                                                                                                                                          |
| ------------------------------ | ----------------------------------- | ------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------- |
| One platform table at run time | `PlatformTable`                     | `runtime/core/tables/src/platform_table.rs`; tests in `platform_table/tests.rs` | `bind`, `open`, `add`, `add_at`, `hold`, `hold_free`, `park`, `put`, `release`, `vacate_consumer`, `vacate_holder`, `sweep`, `quiet`, `report` |
| All tables of the image        | `PlatformTables`                    | `platform_tables.rs`                                                                        | `bind_all`, `open`, `vacate_consumer`, `vacate_holder`, `sweep`, `quiet`, `report`                                                             |
| The flashed description        | `TableDesc`                         | `table_desc.rs`; C `sdk/include/dk/platform/table.h`                                        | `parse`                                                                                                                                        |
| How a row is written           | `RowWriter`                         | `row_writer.rs`; package `tables/masked_rows.rs`; test support `fake_rows.rs`               | `fill`, `vacate`, `settled`                                                                                                                    |
| When readers are idle          | `ReaderClock`                       | `reader_clock.rs`; package `tables/task_parks.rs`                                           | `tasks_parked`, `blocks`                                                                                                                       |
| The service's view             | `TableHandle`, `RowId`, `TableInfo` | `runtime/core/abi/src/table.rs`                                                             |                                                                                                                                                |
| Counted capacity               | `ResourceLedger`, `Pool`, `Want`    | `runtime/core/fit/src/ledger*` (exist)                                                      | adds `lower`                                                                                                                                   |
| Byte capacity                  | `MemoryFit`                         | `runtime/core/fit/src/memory_fit.rs`                                                        | `fits`, `take`                                                                                                                                 |
| Capabilities of the image      | `PlatformSet`                       | `package/lifecycle/platform_set.rs`                                                         | `read`, `apis`                                                                                                                                 |
| The generated catalogue        | `Catalogue`                         | `packages/patchkit/src/catalogue.rs`                                                        | `collect`, `write`, `check`                                                                                                                    |
| Workbench needs and fit        | `ModuleNeeds`, `PoolFit`            | `packages/workbench-core/src/modules/needs.ts`, `fit.ts`                                    | `ofManifest`, `ofHeader`, `fit`                                                                                                                |

`dkneeds::keys::Table` (`keys.rs:343`) keeps its name; no new type is called `Table`.

User-facing names (Em decision 7), switched outright in Phase 1 (Em's call of 2026-12-01: `[uses]` keys, import and builder names and `type = "service"` move with the format change, so a module card breaks once, not twice):

- **Resources:** `<service>.<plural noun>` for counted rows, `<service>.<noun>_cost` for measured load; the service name is never repeated. `machines.types`, `machines.param_rows`, `machines.page_rows`, `machines.voice_rows`, `machines.voice_cost`, `fx.slots`, `fx.send_slots`, `fx.param_rows`, `fx.cost`, `lfo.shapes`, `shortcuts.bindings`, `core.arena`. `[uses.<dev>]` holds only measured pools, by these names.
- **SDK builders:** every name starts with the noun of the handle it acts on, and that noun starts with its service. Root: `dk_<noun>_add(ctx, ...)` returns the handle. Child: `dk_<parent>_add_<child>`. Property: `dk_<noun>_set_<property>`. Callback: `dk_<noun>_on_<event>`. Read: `dk_<noun>_get`, `_list`, `_read`.

| Today [D]                                             | After                                                                   |
| ----------------------------------------------------- | ----------------------------------------------------------------------- |
| `dk_module_ctx_add_machine`, `dk_module_ctx_add_fx`   | `dk_machine_add`, `dk_fx_add`                                           |
| `dk_machine_add_page`, `dk_fx_add_page`               | unchanged; they return `dk_machine_page`, `dk_fx_page`                  |
| `dk_page_add_param`, `dk_page_add_fx_param`           | `dk_machine_page_add_param`, `dk_fx_page_add_param`                     |
| `dk_param_range`, `_glyph`, `_latched`, `_on_click`   | `dk_machine_param_set_range`, `_set_glyph`, `_set_latched`, `_on_click` |
| `dk_page_canvas`, `_bind`, `_bind_local`              | `dk_machine_page_set_canvas`, `_bind`, `_bind_local`                    |
| `dk_param_get`, `dk_param_set`                        | `dk_machine_param_get`, `_set`                                          |
| `dk_fx_routes`, `dk_fx_mix`                           | `dk_fx_set_routes`, `dk_fx_set_mix`                                     |
| `dk_record_add(ctx, kind, ...)` for an LFO shape      | `dk_lfo_shape_add`; the generic call takes the service                  |
| `dk_shortcut_add`, `dk_sample_pool_*`, `dk_project_*` | unchanged (they fit)                                                    |

- **`type`:** a content module's `type` is its kind folder name (`modules/<kind>/...`): usb-fast becomes `tool` (`usb-fast/module.toml:6`), the LFO shape pack `lfo-shape` [D]. `service` is valid only with `role = "service"`. [O: the list of types patchkit accepts was not read.]

### 8.1 Owners: who owns what

Built from the code of Phase 1a (`runtime/core/lifecycle`, `runtime/core/tables`, `runtime/core/fit`, `runtime/core/src/rs/src/package/lifecycle`). "Not yet" marks a caller that Phase 1b adds. A package is a service `.dks` or a module `.dkm`; `SystemPackage` is the runtime's own package.

| Owner (noun) | File | State it owns (fields) | Lifecycle / states | Verbs that change it | Called by |
| --- | --- | --- | --- | --- | --- |
| `PackageManager<M, P, L, I, H>` | `lifecycle/src/manager.rs` and `manager/{bring_up,take_down,free_when_idle,reload,attach,resources}.rs` | `graph`, `ledger`, `live`, `progress`, `pending_take_down`, `attach_limit`, and the five seams `manifest`, `placer` (`PackageMemory`), `linker`, `installer`, `host` (`PackageCode`) | one operation at a time; `refuse_while_pending` while a take-down waits | `boot`, `load`, `unload`, `reload`, `step`, `retry_pending`, `check_stop`, `take_down_closure`, `cancel_attach`; internal `bring_up_package`, `take_down_package`, `wind_down`, `free_when_idle` | `Rt` (`package/lifecycle/rt.rs`): the boot, the live job, the UI pass |
| Package graph, `PackageGraph` of `Node` | `lifecycle/src/graph.rs`, `node.rs` | `nodes: [Node; MAX_PACKAGES]`, `len`; a `Node` holds id, provided `Api`, `Need`s, pinned | built once from the header tables; never changes while the image runs | `from_nodes`, `init_from_tables`; reads `node`, `services_of`, `hard_services_of`, `dependencies_of`, `consumers_of` | `PackageManager` (order of a bring-up and a take-down) |
| `State` (one per package) | `lifecycle/src/state.rs`; held in `Progress` (`manager/progress.rs`) | `Progress.slots[p]`: `state`, `attached`, `waited`, `failed` | `Placed`, `Linked`, `Started`, `Claimed`, `Installed`, `Activated`, `Attaching`, `Active`, then take-down: `Detaching`, `RestorePending`, `Retiring` | `Progress::set`, `set_attached`, `wait_one_more`, `set_attach_failed`, `remove` | `PackageManager` only (private to the crate) |
| `LiveSet` | `lifecycle/src/live.rs` | `ids`, `len` | a package enters at `Activated`, leaves at the end of its take-down (also when retained) | `insert`, `remove` | `PackageManager`; read by `PackageCode::services_up` |
| `ResourceLedger` | `fit/src/ledger.rs` | `pools`, `claims` (counted capacity promises, not rows) | a service declares pools at `Started`; a consumer claims at `Claimed`; both released at take-down | `declare`, `fits`, `fits_with`, `claim`, `release`, `withdraw`, `report` | `PackageManager` (`manager/resources.rs`) |
| `PlatformTable` | `tables/src/platform_table.rs` | `desc` (`TableDesc`), `holder`, `rows: [Row; ROWS_MAX]`; a `Row` holds `state`, `consumer`, `leaving`, `polls`, `key` | row: `Free`, `Leased`, `Held`, `Retiring`, `Stuck` (`FREE` again when idle) | filling: `bind`, `open`, `add`, `add_at`, `hold`, `hold_free`, `park`, `put`, `release`; taking: `vacate_consumer`, `vacate_holder`, `sweep`, `quiet`, `abandon`; `report` | `PlatformTables`; services through their `TableHandle` (not yet: Phase 1b) |
| `PlatformTables` | `tables/src/platform_tables.rs` | `tables: [Option<PlatformTable>; TABLES_MAX]` | bound once from the flashed descriptors | `bind_all`, `open`, `table`, `table_mut`, `vacate_consumer`, `vacate_holder`, `sweep`, `quiet`, `abandon`, `report` | the runtime's `PackageCode` impl for `vacate` and `quiet`, the UI pass for `sweep` (not yet: Phase 1b) |
| `PackageMemory` (seam trait; real: `RtPackageMemory`) | `lifecycle/src/package/memory.rs`; `package/lifecycle/package_memory.rs` | the block of each placed package (in the loader and `MemoryFit`) | `place` first step of a bring-up; `free` or `retain` last step of a take-down | `place`, `free`, `retain` | `PackageManager` (`bring_up_package`, `free_when_idle`) |
| `Linker` (seam; real: `RtLinker`) | `lifecycle/src/package/linker.rs`; `package/lifecycle/linker.rs` | the import bindings of a package into live services | bound at `Linked`, unbound at the end of a take-down | `link`, `unbind` | `PackageManager` |
| `PackageCode` (seam; real: `RtPackageCode`) | `lifecycle/src/package/code.rs`; `package/lifecycle/package_code.rs` | none in the manager; the package's own object (service parts, module `init` and `fini`) | `start` to `stop`, attach and detach per consumer | `start`, `activate`, `deactivate`, `attach`, `detach`, `can_stop`, `export_state`, `import_state`, `vacate`, `stop`, `quiet`, `services_up`, `start_dsp` | `PackageManager` |
| `Installers` / `PackageInstaller` | `lifecycle/src/install/installers.rs`; seam `package/installer.rs`; backends `RtColdFire`, `RtSharc` | the entries each CPU backend put into firmware, per owner | installed at `Installed`, restored in take-down (`Busy` keeps `RestorePending`) | `install`, `restore` | `PackageManager` |
| `TracedSeam<S, T>` | `lifecycle/src/traced_seam.rs` and `traced_seam/{memory,linker,code,installer}.rs` | the wrapped seam `inner` and the `Trace` | none | `run` (announces `Begin` and `End` around each seam call) | `Rt` builds the manager over wrapped seams |
| `OperationReport` | `lifecycle/src/manager/operation_report.rs` | `brought_up`, `taken_down`, `refused`, `pending`, `dsp_pending`, `attaching`, `retained` | one per operation; a value, not kept | built by the manager's operations; read `brought_up`, `taken_down`, `refused`, `retained`, `pending` | `Rt` (boot report, retry, reload end), tests |
| Test recording | `lifecycle/src/fake/probe.rs`: `Probe`, `SeamCall`; `test-support`: `ServiceCall`; `rs/src/fake_platform.rs`: `PlatformCall` | the call log of the seams; of a service's core; of the installer's platform | test only | `Probe::record`, `fail`, `calls` | unit tests over fakes |

**What a service keeps and what `PlatformTable` keeps.** `PlatformTable` keeps only the life of a row: its state, its consumer, the leaving consumer, the sweep count, its key, and the writing of its columns. A service keeps the meaning and the policy:

- machines: the machine-type registry, descriptor strings, the saved numbers of absent modules (`add_at`, `hold`), the voice rows (exception 6);
- fx: slot and send state and routes, the fx slots (exception 6);
- lfo: the wave data and the sticky number of each shape;
- shortcuts: the bindings and the key subscribers;
- samples: the pool and store, the track table (exception 1);
- project: the project events and slots, and the `State` it carries across a reload.

A service keeps no owner array of a row; it asks the table (decision H).

**One module load and unload**, owner and verb at each step:

```text
load(id)                                     PackageManager::load       (Rt, live job)
  refuse_while_pending                       PackageManager
  attach_order / admit_order                 PackageGraph::services_of, ResourceLedger::fits_with
  place        State::Placed                 PackageMemory::place       (RtPackageMemory)
  link         State::Linked                 Linker::link               (RtLinker)
  start        State::Started                PackageCode::start         (init; declares pools)
  claim        State::Claimed                ResourceLedger::claim
  install      State::Installed              PackageInstaller::install  (Installers -> RtColdFire, RtSharc)
  activate     State::Activated, LiveSet     PackageCode::activate; LiveSet::insert
  attach       State::Attaching/Active       PackageCode::attach        (per service, in rank order)
  report                                       OperationReport (brought_up, refused, attaching)

unload(id)                                   PackageManager::unload
  can_stop                                   PackageCode::can_stop
  wind_down (State::Detaching)               PackageCode::detach, then PackageCode::vacate
                                               -> PlatformTables::vacate_consumer / vacate_holder
  release      State::RestorePending         PackageCode::deactivate, ResourceLedger::release,
                                               PackageInstaller::restore
  stop                                       PackageCode::export_state (reload), PackageCode::stop
  free_when_idle  State::Retiring            PackageCode::quiet -> PlatformTables::quiet
     Yes    Linker::unbind, PackageMemory::free
     Wait   LifecycleError::Busy; retry_pending runs this step alone
     Stuck  Linker::unbind, PackageMemory::retain; OperationReport::retained
  LiveSet::remove, Progress::remove          PackageManager
  (each UI pass, before step)                PlatformTables::sweep      (Rt; not yet: Phase 1b)
```

## 9. Tests per owner

Contract first, on fixtures. `local-ping` already has lifecycle, tick, query and state (`tests/fixtures/modules/local-ping/src/lib.rs:57-127`); its record kind and resource waited for v4 (`lib.rs:3-4`). Phase 1 extends it and `local-ping-user`, and adds a test-only platform module with one RAM table whose reader class a test sets. The suite today describes DSP entries as voices and effects (`test-support/src/contract.rs:20-24`, `:80-87`); version 2 describes records and payloads by `(service, kind)`, pools and tables, keeps the DSP entries as today (exception 1), and reads row state from `FakeRows`. Its existing 15 cases stay. Phase 1a builds the table owner, `Retiring` and this suite on fakes before any format change.

New suite cases, run for the fixture first and then unchanged for each real service:

| Case | Proves                                                                                                                                                                        |
| ---- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| R1   | Declared pools equal the manifest; a claim over the limit is `Short(pool)`; used is 0 after detach                                                                            |
| R2   | For a table-backed pool, a consumer's leases equal its claim after attach                                                                                                     |
| T1   | `add` to full; `add_at` keeps the number over unload and load                                                                                                                 |
| T2   | A held row survives consumer removal, is taken over by the same key with no vacant state between, and `release` frees it                                                      |
| T3   | After vacate no column holds a pointer into the consumer's range; after stop none into the owner's (`OWNER_PTR_TAG`, `contract.rs:150`)                                       |
| T4   | A task-read row is not reused before the parks are seen (fake clock); a parked row keeps its leaving consumer, `quiet(p)` stays `Wait` and the memory is not freed until idle |
| Q1   | `Q_LIST` gives each attached item with its consumer; after a detach only the others                                                                                           |
| S1   | Reload with `State`: export, import, `import(None)`                                                                                                                           |
| L1   | `Busy` at step 5, then a retry: release, restore, export and stop are not called again (trace over the fakes)                                                                 |
| K1   | A row that never becomes idle: the package is retained, a later load and unload run, the pool is one lower, the report shows it                                               |

| Owner                             | Unit (over fakes)                                                                                                                                                    | Assembly (real packed files, host)                                                                                   | Device (one fact each, in the one batch)                          |
| --------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------- |
| `PlatformTable`, `PlatformTables` | states, verbs, columns, reader classes, stuck, a bad descriptor refused; fill and vacate byte-equal to today's writers (`unload.rs:16-73`, `type_tables.rs:170-189`) | the built image's `tables` entry binds on each device's address map; one row filled and vacated through `MaskedRows` | per table: the firmware acts on a filled row and on a vacated row |
| `ResourceLedger`, planner         | exist; add `lower`, `Short`, the platform need                                                                                                                       | `local-ping` with a pool of 2 and a greedy consumer; a module refused for a missing capability                       | usb-fast refused on an image without core/usb-bulk                |
| Lifecycle                         | L1, K1, the step order over `FakeHost` and `FakeRows`                                                                                                                | a reload of a packed consumer of `local-ping` with a held row                                                        | consumer reload once per device; K1 on the fixture table          |
| Each service                      | the suite; row writes over `FakeRows`                                                                                                                                | boot-effects snapshot, every changed line explained                                                                  | the firmware facts it already owns                                |
| Header v4, catalogue              | parse and write vectors; collect from fixture manifests                                                                                                              | `@digi/web:test-wasm` for `pk_fit`                                                                                   | none (`gen --check` is a gate command)                            |
| Workbench                         | needs and fit over a fake catalogue                                                                                                                                  | none                                                                                                                 | none                                                              |

Device batch (Phase 3 only; the e2e set already run at Phase 2 is the earlier device fact): the e2e set, then per table: key subscribers (shortcut fires; stock walker after unload), LFO waves (number kept over reload; sine when vacated), machine types (number kept; MISSING while held; gap row after release), parameter and page rows (names shown; template after unload), the folder-proof service, and one Syntakt hardware session.

## 10. Migration

Five steps: a prep phase, a pure-crates pre-PR (1a) and three PRs, two lanes in Phases 1 and 2. Unit: one agent-day is a day of focused lane work. Estimates are the second review's.

| Phase                                                                | Contents                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | Order constraints                                                                                                                                      | Exit proof                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| -------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 0 Prep                                                               | Commit the plan to `docs/plans/extensibility.md`; fix the stale `dist/patchkit` so `patchkit size` works; record a 3-device flash baseline; **static firmware evidence that every below-UI reader of `param_rows` and `machine_types` runs in a parked task, on DT2, DN2 and Syntakt, and that Syntakt's port has park facts** (fallback in 3.2). Findings so far, all [D] (3.2): DT2 and DN2 hold; Syntakt has no park facts; interrupt readers of `machine_types` on all three devices (IPL 7 write rule); check each gap row against image bytes (second agent)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    | The baseline is taken before Phase 1 touches the image                                                                                                 | Plan merged; `patchkit size` runs on DT2, DN2 and Syntakt; baseline and park facts recorded in the plan                                                                                                                                                                                                                                                                                                                                                        |
| 1a Pure crates (pre-PR)                                              | `dkrt-tables` (the table owner, `RowWriter`, `ReaderClock`, `FakeRows`), the `Retiring` state with `wind_down` and `free_when_idle`, contract suite version 2 on fakes (T1 to T4, L1, K1)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     | No format change, no ABI bump, no reflash                                                                                                              | Unit tests over fakes; no object changes                                                                                                                                                                                                                                                                                                                                                                                                                       |
| 1 Format + contract on fixtures (one PR, the only reflash)           | Runtime 0.15.0, table version 4, SVC_ABI plus one (`Query` with core access, `Describe::cap` for non-pool kinds). **Lane A format:** `dkneeds` v4 and `sdkgen`; packer and readers; DKRG v2 records (service, local kind); RESOURCES (`limit_src` 3), USES and claims derivation; NEEDS bit 1 and `PlatformSet`; LABELS; admission onto the ledger, `RtManifest`, `Reason::Short`; the ledger pool bound decoupled from `CAP_MAX` and sized as data; `provider_max = 12`; CAPACITY filled from the ledger through the generated kind-to-pool map; `patchkit gen` catalogue; TS and Python decoders; six services to local kinds with per-service resources in manifests; **the user-facing renames** (`[uses]` keys, import and builder names, `type = "service"`) across modules, templates, SDK and docs; fixtures. **Prerequisite: Syntakt park facts in `ports/fw`** (the four `cf.rtos.value.*` rows for st, standardised with dt2 and dn2 via the firmware-query skill; until present Syntakt's machine and param rows keep today's writers, never `E_BOOT_ONLY` for machine unload). **Lane B tables:** `[[table]]` and descriptors for the ColdFire tables on three devices; `MaskedRows` (the `machine_types` count, bound and row pointer under one IPL 7 mask, row published last, vacate in reverse), `task_parks`; `CoreApi` and `dkc_table_*`; `vacate`, `quiet`, `retain`; `Q_LIST`; `local-ping` fixture and a test-only RAM table. The image keeps the old info tables: services read them until Phase 2 (`services/machines/src/registry.rs:52-72`) | Lanes A and B land in one PR: one ABI bump, one repack, one reflash. `BOOT_TABLE_MAX` is measured first. DSP tables stay on today's code (exception 6) | `local-ping` contract proof (R1, R2, T1 to T4, Q1, S1, L1, K1) at unit and assembly level; **host test of the `machine_types` write order over `FakeRows` (publish last, vacate in reverse, one mask)**; **host byte-equivalence of descriptor fill and vacate against today's writers** (`services/machines/src/unload.rs:16-73`, `type_tables.rs:170-189`); boot sanity on each device; boot-effects lines explained; `objdiff`; test ledger; one `test:all` |
| 2 Services onto the contract (one PR)                                | **Lane A:** shortcuts, lfo, samples, project onto the suite; old hard-coded fit deleted. **Lane B:** machines rows (types, param, page) and fx param rows through table calls, including sticky numbers (`add_at`) and MISSING placeholders (`park`, `hold`)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          | Needs Phase 1 whole. Lane A deletes the old fit only after lane B's services are on the ledger                                                         | Each service passes the suite over `FakeRows`; boot-effects snapshot, every changed line explained; the merge gate's selected device tests run (the existing e2e are the earlier device fact)                                                                                                                                                                                                                                                                  |
| 3 No central edit + Workbench + folder proof + device batch (one PR) | Generated kinds, `[[service]]` and patchkit rules (no central edit); Workbench needs and fit from the catalogue; the folder-proof fixture service; the one device batch of section 9 and its fix rounds                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               | The folder proof is last; the device batch follows it                                                                                                  | Fixture service added in its folder only, `patchkit objdiff` showing the resident object and system package unchanged; device batch green on DT2 and DN2; one Syntakt hardware session                                                                                                                                                                                                                                                                         |

Estimate (second review):

| Phase            | Working days (range, confidence) |
| ---------------- | -------------------------------- |
| 0                | 2 (1.5 to 3, 80%)                |
| 1 (including 1a) | 11 (8 to 16, 60%)                |
| 2                | 8 (6 to 12, 55%)                 |
| 3                | 9 (6 to 15, 45%)                 |
| Total            | about 30 (22 to 46, 50%)         |

Assumptions: two lanes; wide gates of 2 to 4 hours with 2 to 4 attempts; a shared merge slot. Re-estimate after the Phase 0 facts and Phase 1a.

Flash: about 450 B of descriptors and 160 B of `platform_set` on DT2 and DN2, about 250 B on Syntakt, against headroom of about 541 KB, 130 KB and 53 KB [D]. The system package grows by about 4 KB for `dkrt-tables` and shrinks by the v1 to v3 parser branches and the old fit; it is 245,333 B [D] in a block of `PACKAGE_BYTES` = 344064 B (`runtime/core/sdk/src/gen_abi.rs:32`; `docs/ARCHITECTURE.md:97`).

Risks:

| Risk                                                                    | Mitigation                                                                                                                                                                  |
| ----------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| One device batch at the end hides a wrong idle or vacant rule for weeks | The row seam makes the writes host-visible; boot sanity per device in Phase 1; a `dk:dev` boot by eye at each merge (not a proof); idle rules default to the stricter class |
| `BOOT_TABLE_MAX` and the boot frame do not hold v4 tables               | Measured first in lane A; LABELS only for pools the menu shows                                                                                                              |
| A gap row differs from what `release` writes                            | Checked against image bytes in Phase 1; patchkit writes the gap row, or a flashed function                                                                                  |
| A task-read idle rule rests on park facts not yet seen                  | Phase 0 collects them (DT2 and DN2 hold [D]; Syntakt has none); fallback in 3.2 (those rows stay with today's writers)                                                      |
| An interrupt reads a `machine_types` row mid-write                      | One IPL 7 mask, row published last, vacated in reverse; host test of the order in Phase 1, one device fact in the end batch                                                 |
| The generated kind-to-pool map outlives its plan (exception 2)          | It is generated, not hand-kept; deleted with CAPACITY v2                                                                                                                    |
| A 32-bit name hash collides                                             | patchkit and admission refuse a second owner; the catalogue check refuses it at build                                                                                       |
| Committed objects change hash when a shared crate changes               | `patchkit objdiff` per phase; the PR states each differing function                                                                                                         |

## 11. Conflicts and stale statements found

Conflicts between items, with the resolution:

- v4 decision 3 (CAPACITY wire as a follow-up) and Em's scope through the folder proof: the wire change is deferred (exception 2); the generated map stays.
- The first draft's "bytes are not pools" and v4's `core.arena` pool: v4 holds; `MemoryFit` adds the block rule.
- Em decision 5 (build at the second consumer) and DSP section v6: three owners make the generic form due, but Em deferred it with the DSP-hosts work (exception 1).
- Em decision 4 (no lifecycle wait on menus) and the quiet wait: menus are outside `quiet`; safe because `cut` removes module pointers at detach.
- Em decision 6 (Query now) and `Describe`: `describe` stays for reads on another task; `cap` stays for non-pool kinds only.
- Phase 2 runs the merge gate's selected device tests: the image is built and boot-checked in Phase 1, and the existing e2e are the earlier device fact before the Phase 3 batch.
- The DSP rows in the table component and the DSP reload: DSP rows stay out (exception 6) and a DSP closure is refused for reload.

Stale statements:

- `tools/nx/layercheck/de-naming.mjs:15` says the runtime links the service crates; they are dev-dependencies (`runtime/core/src/rs/Cargo.toml:24-41`).
- `docs/ARCHITECTURE.md:342` (menus are never freed, so a module with menus is never unloaded): core/ui detaches and retires them (`menu_owners.h:5-13`; `reload/refusal.rs:18-20`).
- `docs/ARCHITECTURE.md:101` (no service uses the provider contract yet) and `:110` (parts up to describe 6): six services use it and `row.rs:23-34` has nine tags.
- `docs/ARCHITECTURE.md:168` says the LFO tick reads its table in the engine task; `keys.rs:139` says an interrupt handler. The same reader class either way; one of them is wrong.
- `packages/dkneeds/src/keys.rs:6` and `sdk/sdk.toml:2216-2227` describe versions 1 to 3 and omit tags 14 to 16.
- `rc3-header-table-v4.md` section 3(c) is already in code; 3(d) was dropped.
- `docs/plans/digikit-hot-reload.md:38` (load the new part beside the old) conflicts with the code (`reload.rs:21-37`) [D].
- `sdk/sdk.toml:2144` ("a new service is a row here") is true today and removed by milestone 3.
- The first draft: the reader enum without `CTX_IRQ`, `platform_set` by module id against needs named `ui`, and param rows "idle at once" are corrected here.

## 12. Decisions taken

Em decided on 2026-12-01: DSP section v6 and DSP part v2 deferred (exception 1); `ProcessorPart` fold deferred (exception 5); `fx_slots` and `voice_rows` outside the platform table component (exception 6); user-facing renames in Phase 1; a retained package shows as unloaded with the detail "memory retained until restart", and the MEMORY page counts the bytes as used (option a). No decision remains open.

Relevant paths: `/Users/em/src/digi/digitakt2/docs/plans/rc3-header-table-v4.md`, `/Users/em/src/digi/digitakt2/packages/dkneeds/src/keys.rs`, `/Users/em/src/digi/digitakt2/runtime/core/lifecycle/src/manager/take_down.rs`, `/Users/em/src/digi/digitakt2/runtime/core/lifecycle/src/state.rs`, `/Users/em/src/digi/digitakt2/runtime/core/lifecycle/src/manager/resources.rs`, `/Users/em/src/digi/digitakt2/runtime/core/abi/src/provider/parts.rs`, `/Users/em/src/digi/digitakt2/runtime/core/abi/src/provider/declarations.rs`, `/Users/em/src/digi/digitakt2/runtime/core/abi/src/dsp.rs`, `/Users/em/src/digi/digitakt2/runtime/core/src/rs/src/package/dsp/mod.rs`, `/Users/em/src/digi/digitakt2/runtime/core/src/rs/src/package/loader/install.rs`, `/Users/em/src/digi/digitakt2/runtime/core/src/rs/src/package/lifecycle/manifest.rs`, `/Users/em/src/digi/digitakt2/runtime/core/src/rs/Cargo.toml`, `/Users/em/src/digi/digitakt2/runtime/core/fit/src/ledger.rs`, `/Users/em/src/digi/digitakt2/runtime/core/test-support/src/contract.rs`, `/Users/em/src/digi/digitakt2/runtime/platform/ui/src/menu_owners.h`, `/Users/em/src/digi/digitakt2/runtime/platform/input/src/cf/key_subscribers.c`, `/Users/em/src/digi/digitakt2/runtime/platform/lfo-table/src/cf/lfo-table.h`, `/Users/em/src/digi/digitakt2/services/lfo/src/lfo.rs`, `/Users/em/src/digi/digitakt2/services/machines/src/unload.rs`, `/Users/em/src/digi/digitakt2/services/machines/src/type_tables.rs`, `/Users/em/src/digi/digitakt2/services/machines/src/registry.rs`, `/Users/em/src/digi/digitakt2/services/shortcuts/src/bindings.rs`, `/Users/em/src/digi/digitakt2/tests/fixtures/modules/local-ping/src/lib.rs`, `/Users/em/src/digi/digitakt2/packages/patchkit/src/apply.rs`, `/Users/em/src/digi/digitakt2/packages/patchkit/src/service_resource.rs`, `/Users/em/src/digi/digitakt2/tools/nx/layercheck/de-naming.mjs`, `/Users/em/src/digi/digitakt2/sdk/sdk.toml`.
