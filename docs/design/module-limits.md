# Limits a module can run into

Status: agreed with Em 2026-12-25 (plan step 3c). Step 1 (`samples` pool, `service-check` rule, load walk) built on lane/module-limits; step 2 (`shortcuts`) not built, after that session's service PRs.

## Today

The runtime has a ledger. A service declares a pool, a module's file says how much it takes, and the ledger refuses a load that does not fit before anything is placed. The device menu then says `REFUSED FULL` with the pool's label, and the workbench shows how full each pool is. Effect slots, LFO shapes, machine rows and voice rows work this way.

`samples` and `shortcuts` keep their own counts. A module that does not fit there is refused later, by an error code, and no list shows how full they are.

## The rule

The plan said "every limit in the ledger". That is too wide. Three questions sort them:

| The limit is | Where it belongs | Examples |
| --- | --- | --- |
| shared by all modules, a plain count, known from the module's file | the ledger | sample clients, key bindings, actions |
| each module's own | a check when the module is packed or called | 16 sample entries per module, 8 machines per module |
| a particular thing, chosen while running | its owner, which names who has it | the tracks a module shapes in `sequencer` |

## What changes

| Pool | Label | Limit DT2 / DN2 / Syntakt | How the packer knows what a module takes |
| --- | --- | --- | --- |
| `samples.clients` | `SMPL` | 2 / 2 / 4 | 1 when its DSP part has a sample track table, or, on a device with a sample store, it imports `dk_sample_pool_open` |
| `shortcuts.bindings` | `KEYS` | 16 / 16 / 16 | the rows of `dk_module_bindings` with a key source |
| `shortcuts.actions` | `ACT` | 32 / 32 / 32 | the rows of `dk_module_actions` |

- The packer already reads the DSP part and both tables, so a module author writes nothing.
- A claim is what the module takes at run time, so it follows the pools' backing (changed from "or it imports `dk_sample_pool_open`" on 2026-12-25, during the build). Where a DSP plays the samples, only a track table takes a client slot: `dk_sample_pool_open` finds the module's own table and takes nothing, so a module that only opens (the fixture `test/track-select`) would be refused for nothing when both slots are taken. Where a sample store keeps the pools (the Syntakt), the open takes the slot. The service takes the store when the image offers one, which `core/peer-audio` builds from `[adapter.peer_audio]` of the device file; the packer reads that block.
- Declaring a pool is one block in the service's `module.toml` ([one declaration](#one-declaration-per-resource)):

  ```toml
  [[service.resource]]
  name = "clients"
  title = "modules that play samples"
  limit = "device:sample_clients"
  limit_kind = "budget"
  label = "SMPL"
  unit = "modules"
  ```

- The number in the code and the number in the pool come from one place, so they cannot differ: `[limits] sample_clients` of the DT2 and DN2 files, and `voice_types` of `[adapter.peer_audio]` where there is one. A device with neither does not pack `samples.dks`.
- The number is written into `samples.dks`, which is packed per device (a derived number is never read from the image's profile; changed 2026-12-25 after review): the profile is a table inside the flashed image, and an image of before the pool lacks the key, which counts as 0 and would refuse every sample module. An old image cannot be changed, so the file must be right by itself.
- The services keep their own check: a file packed before this change states no claim.

**A claim made while the device runs** (today `fx`'s send cells) is the module's in the ledger, with which cell it holds: `pool_claim(resource, module, place)` and `pool_release` with the same arguments (the place from 0; there is no claim without one, so no release can give back what the module's file claims), the resource from the service's `gen_resources.rs`. It goes back with the module's take-down whatever the service does.

**A claim that no service offers** is refused (2026-12-28; it was skipped before). The module's state reads `REFUSED NO SERVICE`, and the workbench names the resource. Core names are the exception: the record block is such a claim.

| `samples.dks` | Module file | At load |
| --- | --- | --- |
| without the pool | with the claim | refused: no service offers the resource |
| with the pool | without the claim | nothing claimed; the service's own check |
| with the pool | with the claim | judged: `REFUSED FULL SMPL` when both clients are taken |

A claim does not add a need. A module with a sample track table calls `dk_sample_pool_open` in `init` to use it, and that import is its need of `samples`; one that imports nothing from `samples` loads only beside a module that needs it.

**Not in the ledger, against the plan:**

- **`sequencer` track claims.** The question is whether track 3 is taken, not how many are left. The refusal is already logged with the owner.
- **Sample entries.** Each module has its own 16, so no other module can use them up.

**One silent loss gets a voice:** `shortcuts` drops a key call when 16 are waiting. It logs that once per overflow.

## One declaration per resource

A `[[service.resource]]` in the service's `module.toml` is the only place a resource is declared ([plan](../plans/extensible-architecture.md), section 4.5). From it come the pool in the service file's header, `src/gen_resources.rs` of the service (the pool's handle `POOL`, and where the limit is a device's number, `LIMITS` for each device and the largest, `MAX`), the catalogue and the workbench's names. `patchkit gen` writes them.

`limit` is one of three:

| `limit` | The number |
| --- | --- |
| `4` | the manifest's own |
| `"device:NAME"` | a number of the device (`[limits]` of `devices/*.toml`), or the rows of the platform table `NAME` |
| `"chain:slots.total"`, `"chain:slots.send"` | `[chain.slots]` of the device's chain file, its one home |

An author does not say where the number is read at run time. One function decides it for a `limit` and a `scale` alike (`Limit::source`), because the flashed image is the truth for a flashed device:

1. a platform table of that name: the image's table;
2. else a number of the image's profile;
3. else, for a resource's own name (with a dot, as `lab.widgets`) and for a number that images were flashed without (`sample_clients`), the device's number written into the file at pack time.

A new resource is its declaration and, where the number differs by device, one line in each device file:

```toml
[[service.resource]]
name = "widgets"
title = "widgets"
unit = "widgets"
limit = "device:lab.widgets"   # and in devices/*.toml, under [limits]: "lab.widgets" = 8
limit_kind = "budget"
label = "WIDG"
```

### A number that is missing

0 is a number: a device with no effect places says `total = 0, send = 0` in its chain file, and one with no page rows says `page_rows = 0`. A name that is not there stops the work, by name:

| Stage | What is checked | What it says |
| --- | --- | --- |
| build (`patchkit gen`) | every device in a service's `[targets]` has each `limit` and `scale` of its resources; each runtime device has a chain file; every registry and table has its `[limits]` key on the devices it is built for | `core/services/x: [[service.resource]] "a": devices/digitakt-ii.toml (dt2): [limits] has no `lab.widgets`` |
| pack | the same, for the device the file is packed for | `x: [[service.resource]] "a": devices/digitakt-ii.toml (dt2): no platform table `rows`: its `[limits] rows_b1` gives it no rows, and [limits] does not say `rows = 0`` |
| load | the image knows the profile key or has the table that the file names | the service is refused (`E_CONTRACT`): the file is newer than the image |

A platform table with no rows is not in the image. The device says so under the table's name (`page_rows = 0`), and the build and the load read that as 0.

`module check` of a single manifest checks its shape only. `patchkit gen` checks the numbers against the platform manifests as it reads them, and the pack against the tables as `gen` last wrote them.

### Two places

One name is one number. A `[limits]` key that the chain file also gives, a resource's own name that is also a table's, and a derived number that a device file also writes all stop the build.

`page_rows` and `lfo_waves` are each a `[limits]` key and a platform table. That is one number, not two: the key is what sizes the table (`limit = "page_rows"`, one row each). `patchkit gen` refuses a table that is named like a device number and sized by anything else.

### Chain numbers outside Rust

`[chain.slots]` of a chain file is the one home of the effect places, and `patchkit-firmware` `chain_numbers` is the one mapping to the names `fx_slots` and `send_slots`. `patchkit gen` writes the result to `devices/chain-numbers.toml`; the TypeScript registry, the Python tools and the SHARC rig read that file.

### Per-resource names that stay in the tools

| Name | Why it stays |
| --- | --- |
| `[limits.max]` of `sdk/decl` (`LimitsMax`) | contract ceilings: sizes of arrays and saved records in SDK code. A new resource needs one only if it has such a size. |
| `LIMIT_*`, `MACHINE_TYPE_ROWS`, `LFO_WAVES` of `devgen` | constants of the platform's C and assembly (`core/runtime`, `core/rows`, `core/lfo-table`), which reads no resource declaration. |
| the checks of `send_rows`, `machine_rows`, `machine_type_rows` in `devgen` | they compare two platform numbers with each other, not a resource. |
| `sample_clients` in `limit.rs` | images were flashed without it, so it is written into the file. |

The lfo service sizes its store by the contract ceiling and not by the largest device number, because the saved map (`lfo.shapes`) has that many words.

**Open: the rename at the next resident major.** A device number is to stand under the resource's name. These keys are names a flashed image holds, so they keep their old form until then:

| Today (`device:` name) | Resource |
| --- | --- |
| `lfo_waves` | `lfo.shapes` |
| `machine_type_rows` | `machines.types` |
| `machine_rows` | `machines.voice_rows` |
| `machine_param_rows` (table) | `machines.param_rows` |
| `page_rows` | `machines.page_rows` |
| `fx_param_rows` (table) | `fx.param_rows` |
| `send_param_rows` (table) | `fx.send_rows` |
| `sample_clients` | `samples.clients` |
| `fx_slots`, `send_slots` (profile names of `chain:`) | `fx.slots`, `fx.send_slots` |

## Who has a full resource

Agreed 2026-12-28: at most 2.5 KB for all of this per device; the device shows only the message of a full resource, the full list is in the workbench, and that list costs the device nothing.

**Device.** The module's INFO page adds the largest holder to the text of a refusal the live ledger made, the `RESULT` row: `REFUSED FULL LFO, LFO SHAPES 1 USES 8`. The holder is a loaded module (`dkrt_holder`; the ledger's `largest_holder`), and its name is that of its id, cut at 16 characters. A claim refused at run time that stops the attach is a shortage like one refused before it (`REFUSED FULL SEND`, not `NO FIT`).

The `FITS` row names no holder (2026-12-28): its answer is of the ticked set in an empty runtime, and a holder comes from the live ledger, so it could be a module that is not in that set. A claim on a loaded service that has no such resource reads `NO: POOL 1 > 0 FREE`; the pool of a service that is not up is not judged. The loader's words (`NO SERVICE`) would be at least 48 bytes, more than the 24 left under the ceiling (measured 2026-12-28). The workbench says `no service offers …` and takes a service as loaded when CAPACITY has a pool of it.

Left out to keep the size (the first build was 6.3 KB): the resource's long title (`LFO SHAPES FULL`), how many others hold some, holders among ticked but not yet loaded files, the name of a limit that the image does not know, and the holder in the MODULES dialog.

**Workbench.** The device sends nothing for it: the MODULES reply is as it was. The workbench reads each loaded module's claims from the header of its card file, or from the library build of the same name and version (`holders.ts`), and the refusal texts name them: `lfo_shapes_1 uses 8 shapes`. What CAPACITY counts beyond them is said as a number (`1 more in use`), and a module whose file the workbench does not have is named (`what x uses is not known`). When the files claim more than the device counts, they are not what is loaded, and nothing is said.

Not known to the workbench: who holds a claim made while the device runs (a send place) and which place it is.

## For the user

A third sample module on a DT2 or DN2 is refused as today, but before it loads and with `REFUSED FULL SMPL`. The capacity list in the menu and the workbench gets three more rows. Nothing that loads today stops loading.

## Checks that keep it so

- `service-check`: a service declares its pools or says `pools = "none"` with a reason.
- One test fails a load at each of its steps in turn and compares the state before and after. Parts of it exist; this makes it one walk over all steps.

## Steps

1. `samples.clients`, the `service-check` rule, the load walk.
2. `shortcuts` pools and the log line, when that session's PRs are in.

## Proof

| Level | What |
| --- | --- |
| Unit | the packer's count: none, one, several, a full table |
| Contract | the standard suite does not fill `samples.clients`: it fills a pool that the service claims from at run time, and this one is claimed by the package manager from the module's header. The fixture names it in `pools_judged_elsewhere` |
| Integration | a real packed module that does not fit is refused by the pool's name, and nothing is left behind |
| Device | one existing capacity test, with the new rows |

Size: about 100 bytes of table data per service. No arena memory: the ledger has room for 16 service pools, 11 are used.
