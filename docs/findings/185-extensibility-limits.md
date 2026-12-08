# Extensibility: every limit, classified

Limits found in code and device files on lane `package-from-need` at `bfdbfbb68`, classified for rule 4 of `docs/plans/extensibility.md` (no arbitrary limit that a module or user meets). Static reads only; nothing was run. Marks: **[V]** verified by a second agent against image bytes (only where an existing finding says so), **[D]** read once, **[O]** open. A value with a plain `file:line` was re-read for this file; the others are carried from the earlier survey (`out/runs/extensibility/facts-sites.md` section 3, `facts-services.md` section 1.3) and not re-read. The list is a search of constants, `sdk/sdk.toml` and `devices/*.toml`. It is not a proof that no other array exists: the contract suite's R1 and R3 catch a pool that does not report.

## 1. Kinds

| Kind | Meaning | Lifted by |
| --- | --- | --- |
| format | a number saved in projects, kits, records or the wire protocol | a deliberate change of that format, per concept |
| physical | DSP voices and time | nothing; shared by the ledger |
| budget | device memory: a table the image reserves, an arena, an array of a service or of the runtime | device or manifest data, set against the measured budget |
| slots | a firmware slot count | a platform shared table or a service hook; a module then never meets it |

## 2. Limits a module or user meets

| Limit | Where | Value | Kind | Source after the plan | Phase | Mark |
| --- | --- | --- | --- | --- | --- | --- |
| Machine rows (`machine_rows`, `MAX_MACH`) | `sdk/sdk.toml:2207`; `devices/digitone-ii.toml:208`; `services/machines/src/registry.rs:76` | 8 | budget inside format | `[limits]` to the descriptor of `machine_types`; pool `machines.types`. Ceiling: the type is one byte in a Sound [V, finding 100]; registry max 32 | 1 table, 2 service | [D] |
| Parameter rows (`param_rows`, `MAX_PARAM`) | `sdk/sdk.toml:2205`; `devices/digitone-ii.toml:214` | 16 | budget inside format | `[limits]` to `machine_param_rows`; 60 B a row (52 on Syntakt). Ceiling: parameter codes saved in p-locks and kits; registry max 64 | 1, 2 | [D] |
| Page rows (`page_rows`, `MAX_PAGE`) | `sdk/sdk.toml:2206`; `devices/digitone-ii.toml:215` | 8 (DT2 0) | budget | `[limits]` to `page_rows` (DN2); 0x2c B a row; registry max 32 | 1, 2 | [D] |
| LFO shapes (`lfo_waves`, `MAX_SHAPES`, `GRAPHS`) | `devices/digitone-ii.toml:216`; `services/lfo/src/records.rs:26`; `graph.rs:98` | 8 | budget inside format | `[limits]` to `lfo_waves`; pool `lfo.shapes`; the service arrays follow. Ceiling: a wave number is below 0x80 (`records.rs:27`); registry max 64 | 1, 2 | [D] |
| Shortcut bindings (`shortcut_bindings`, `MAX_BINDINGS`) | `sdk/sdk.toml:2211`; `services/shortcuts/src/bindings.rs:9` | 16 | budget | one number in the shortcuts manifest; the array follows it; pool `shortcuts.bindings` | 2 | [D] |
| Key subscribers (`KEY_SUBSCRIBER_SLOTS`) | `runtime/platform/input/src/cf/key_subscribers.h:18` | 4 | budget | `[limits]` to the shared table `key_subscribers`; 4 B a row. The firmware's one key-walker site is the slots limit it replaces | 1 | [D] |
| Menus of unloadable owners (`UI_MENU_SLOTS`) | `runtime/platform/ui/src/menu_owners.h:19` | 48 | budget | stays a core/ui constant; reported as `core.menus` | 3 (report) | [D] |
| Effects in the chain (`fx_slots`, `DK_FX_MAX`, `MAX_FX`) | `sdk/sdk.toml:2202`; `devices/digitone-ii.toml:211` | 3 (max 4) | format and physical | pool `fx.slots`, `profile:fx_slots`. The kit's Fx array has a fixed number of free halfwords and the chain costs DSP time | later | [D] |
| Effects on a send bus (`send_slots`, `SEND_MAX`) | `sdk/sdk.toml:2203`; `services/fx/src/fxsend/layout.rs:9` | 1 or 2 | format | pool `fx.send_slots`; the Sound array's free indices | later | [D] |
| Send rows (`send_rows`) | `devices/*.toml` | 2 | format | tied to `send_slots`: one send page layout | later | [D] |
| fx kit-tail ids, defaults, rows (`IDS_MAX`, `DEFS_MAX`, `ROWS_N`) | `services/fx/src/fxpage/layout.rs:21-22`; `table.rs:59` | 8, 64, 64 | format | the kit's array layout | later | [D] |
| Voices a machine runs (`DK_MAX_VOICES`) and voice rows (`MAX_ROWS`, `MAX_VOICES`) | `sdk/sdk.toml:89`; `runtime/core/abi/src/dsp.rs:10-11` | 16; 8 | physical | pools `machines.voice_rows` (`profile:`) and `machines.voice_cost` against `core.dsp_cost` | never | [D] |
| Parameters per machine page (`DK_MAX_PARAMS`) | `sdk/sdk.toml:88` | 8 | format | 8 knobs a page [V, finding 100] | later | [D] |
| Machine type and LFO wave number saved in projects | finding 100; `records.rs:27` | one byte; below 0x80 | format | a cap on how many are active at once | later | [V] type byte; [D] wave |
| Stock machine types in firmware code (DT2 `type < 7`, list buffer `0x1c`; DN2 `type < 5`, `0x14`) | finding 100; `hook-map-verify.md` | 7, 5 | slots | core/rows' copied tables and bounds, and the machine hooks (the list getter hook in Phase 2) | 2 | [V] |
| DN2 type-page RAM table (`{count, ptr}`, bound `< 5`) | `hook-map.md` 1b (`0x400c2636`, `0x400c2656`) | 5 | slots | bypassed by the machines hooks `type_page.count` and `type_page.desc`; pages come from `page_rows` and the service | none (today) | [D] |
| fx page descriptor bound (`page > 0x20`) | `hook-map.md` 4 (DT2 `0x400c898a`, DN2 `0x400c25d8`) | 33 | slots | bypassed by the fx hook `page_desc` over the service's rows; a platform page table waits for a second consumer | none (today) | [D] |
| fx view and key page lists (count `moveq 3`, `moveq 1`) | `hook-map.md` 4 | 3, 1 | slots | bypassed by the fx hooks `fx_view_list.load`, `fx_key_list.load` | none (today) | [D] |
| Selection paths (`modules`, `SEL_MAX`) | `sdk/sdk.toml:2200` | 8 | format | the selection record; pool `core.modules` | later | [D] **[C]** now `[limits.max] modules` = 64 (`REC_CEIL`, `BOOT_ROWS`) with the card's v1 head still 8 (`sel_v1_paths`) and the rest in a tail file; both pools report as `internal` limits and `core.arena` is the bound: [finding 189](189-module-limit-64.md) |
| Project module list (`DK_PROJECT_MODULES_MAX`) | `sdk/include/dk/platform/project.h:46` | 8 | format | the project's module list | later | [D] |
| Sticky map entries (`map_entries`, `MAP_N`) | `sdk/sdk.toml:2201` | 8 | format | settings record bytes 28-31 and 480-507; pool `core.map_entries` | later | [D] |
| Settings key and value size | `sdk/sdk.toml:2347` [D] | 47, 1024 | format | the settings format | later | [D] |
| Wire frame sizes (`read_max`, `peek_max`, `REPLY_BODY_MAX`) | `sdk/sdk.toml:1978-1983` [D] | 768, 512, 880 | format | protocol version; not pools | later | [D] |
| Memory areas (`arena_bytes`, `stage_bytes`, `dsp_area_bytes`) | `sdk/sdk.toml:2204`, `:2208`; `devices/*.toml` | 524288, 131072, 524288 (DN2 327680) | budget | pools `core.arena`, `core.stage`, `core.dsp_area`. The DSP area's ceiling is format: a 17-bit word offset (`sdk/sdk.toml:2204`) | never | [D] |
| DSP state of one voice record (`max_state_voices`, `max_state_bytes`) | `sdk/sdk.toml:2233-2234` | 64, 16 MiB | physical | DSP area memory | never | [D] |
| Provider slots (`provider_max`, `PROVIDER_MAX`) | `sdk/sdk.toml:2240` | 8 | budget | 12 in Phase 1; pool `core.services`; bytes per provider [O] | 1 | [D] |
| Hook sites installed at once (`install_sites`) | `sdk/sdk.toml:2241` | 48 | budget | pool `core.sites`; each site also a capacity-1 pool | 1 | [D] |
| Patch sites installed at once (`install_patches`) | `sdk/sdk.toml:2242` | 16 | budget | pool `core.patches` | 1 | [D] |
| Ledger pools (`MAX_POOLS = CAP_MAX`) | `runtime/core/fit/src/ledger.rs:12` | 20 | budget | a value of its own, no longer the v1 reply size; the wire bound goes with CAPACITY v2 | 1, 3 | [D] |
| Ledger claims (`MAX_CLAIMS`) | `runtime/core/fit/src/ledger.rs:17` | 320 (consumers times pools) | budget | a value of its own | 1 | [D] |
| Needs of one package (`MAX_NEEDS`) | `runtime/core/lifecycle/src/lib.rs:31,33` [D] | 8 | budget | checked against the largest module once platform needs are packed [O] | 1 | [D] |
| Header table captured at boot (`BOOT_TABLE_MAX`) | `packages/dkheader/src/keys.rs:61` | 640 B | budget | bounds the pools, kinds and hooks of one service file; machines needs about 700 B with six pools [D]; set from the measured v4 tables | 1 | [D] |

Twelve of these rows are budget limits whose value was a hand-written constant with no stated source (machine, parameter and page rows, LFO shapes, bindings, key subscribers, providers, sites, patches, ledger pools and claims, the boot capture). The plan gives each a declared source and a reported kind. It does not by itself raise any value: the numbers are Em's call after the budgets are measured.

## 3. Internal bounds (documented constants; a module or user does not meet them)

| Bound | Where | Value | Reason it is internal | Mark |
| --- | --- | --- | --- | --- |
| Tables of one image, columns of one table (`TABLES_MAX`, `COLUMNS_MAX`) | `runtime/core/tables/src/lib.rs:37`, `:39` | 12, 8 | the image has 7 ColdFire tables and one test table; `machine_types` has eight columns; `patchkit apply` refuses more | [D] |
| Rows of one table (`ROWS_MAX`) | `runtime/core/tables/src/lib.rs:35` | 32 | removed in Phase 1: row state comes from the image's reserve | [D] |
| Tasks the installer waits for (`PARKS_MAX`) | `runtime/core/src/rs/src/package/loader/install.rs:86` | 4 | two tasks are parked per device [V, Phase 0 findings] | [D] |
| Entries of the image info table (`info_max`) | `sdk/sdk.toml:2245` | 64 | patchkit refuses more at image build; a platform author meets it, not a module | [D] |
| `init` pools of one service (`MAX_RESOURCES`) | `runtime/core/abi/src/provider/declarations.rs:5` | 8 | after Phase 1 it bounds only pools with an `init` limit | [D] |
| Entries one package declares (`MAX_ENTRIES`) | `declarations.rs:8-10` | 80 (48 + 16 + 16) | the sum of the installer bounds | [D] |
| `[[patch]]` entries of one service file, `[[slot]]` entries of one module | `sdk/sdk.toml:2243-2244` | 8, 16 | packer and loader tables; patchkit refuses more | [D] |
| `.dkm` loader tables (`max_relocs`, `max_imports`, `max_cf_imports`) | `sdk/sdk.toml:2229-2232` | 4096, 32, 128 | file-format tables; patchkit refuses a larger file | [D] |
| Records of one module (`max_records`, 32) | removed | none | **[C]** the per-module record bound is gone: a module is limited by the device's pools only (`machine_rows` 8, `param_rows` 48, `page_rows` 16, `fx_slots` 4 at the contract maxima), checked at pack time with the pool named, at the commit by `[uses]` and the free rows, and in the collections by arrays of the pool sizes (`E_DECL_FULL` past one). The header key groups and the `register` section count are bounded by the bytes of their entry | [V] |
| Declarations of one `init` (`Declare::MAX`), collect block | `runtime/core/abi/src/service.rs:307` [D]; `sdk/sdk.toml:2246` | 64; 1618 B | one arena block held until the commit | [D] |
| Packages, records, consumers (`MAX_PACKAGES`, `REC_MAX`, `MAX_CONSUMERS`) | `runtime/core/fit/src/ledger.rs:14`; `resources.rs:15` | 16 | derived: `SEL_MAX + PROVIDER_MAX`; follows them | [D] |
| Machine types listed, pages one module declares (`MAX_TYPES`, `machine_pages`) | `sdk/sdk.toml:2209-2210` | 64, 16 | array sizes above the pools that refuse first; `MAX_TYPES` goes with the list getter hook | [D] |
| Live words of the DSP link (`SLOT_MAX`) | `runtime/core/link/src/limits.rs:4` [D] | 48 | derived from the fx chain: 4 effect rows of 8 words and 4 sends | [D] |
| Items set aside to compare keys (`FOREIGN_MAX`) | `runtime/core/abi/src/keys.rs:40` [D] | 24 | planner scratch; whether a full selection can exceed it is open [O] | [D] |
| Logical keys of a device (`DEV_KEYS`, `KEY_SLOTS`) | `runtime/core/abi.toml:113` [D] | 64 | above every device profile's key count | [D] |
| Pending menus, settings rows, deferred keys (`UI_MENU_PENDING`, `DK_UI_SETTINGS_ROWS`, `UI_DEFER_MAX`) | `menu_owners.h:21`; `ui.h:152` [D] | 96, 4, 4 | core/ui bookkeeping | [D] |

## 4. How a limit reaches its readers today

- **[D]** Three copies with no shared one: the image reservation (device `[limits]` through patchkit into info words), the generated constants of `[limits.max]`, and hand-written service constants.
- **[D]** They disagree in places. Machine types have three "max" values (64 listed, 32 in the registry, 24 or 72 as the last type). `lfo_waves` has no `[limits.max]` ceiling. The key subscriber count has no device or SDK key.
- **[D]** `sdk/sdk.toml:2209-2211` marks three limits "an array size, no device limit".

## 5. Open

- **[O]** Bytes per unit of each budget limit (provider, pool, claim, row), and the package block and `cf.expansion` headroom after Phase 1a. Finding 161 measured DT2's `cf.expansion` at 51,272 B free and the package block at 99.2% full on an older main; the block has since been raised to 344,064 B.
- **[O]** The width that bounds parameter codes, and the page-row count the firmware accepts on DN2 beyond "no cap found" (finding 100).
- **[O]** `FOREIGN_MAX` and `MAX_NEEDS` against a full selection with platform needs.
