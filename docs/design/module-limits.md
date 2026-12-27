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

**Mixed files.** Every combination loads what loaded before; only the last row is judged by the pool. The image makes no difference.

| `samples.dks` | Module file | At load |
| --- | --- | --- |
| before the pool | before the claim | as before: the service's own check |
| before the pool | with the claim | the claim names no declared pool and is skipped; the service's own check |
| with the pool | before the claim | nothing claimed; the service's own check |
| with the pool | with the claim | judged: `REFUSED FULL SMPL` when both clients are taken |

A module that claims therefore needs no least version of `samples`.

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

An author does not say where the number is read at run time. `patchkit` looks where the name lives, in this order, because the flashed image is the truth for a flashed device:

1. a platform table of that name: the image's table;
2. else a number of the image's profile;
3. else, for a resource's own name (with a dot, as `lab.widgets`) and for a derived number (`sample_clients`, `dsp_voices`), the device's number written into the file at pack time. An image flashed before the resource existed has no such number.

A name in two places, or in none, stops the build. A new resource is its declaration and, where the number differs by device, one line in each device file:

```toml
[[service.resource]]
name = "widgets"
title = "widgets"
unit = "widgets"
limit = "device:lab.widgets"   # and in devices/*.toml, under [limits]: "lab.widgets" = 8
limit_kind = "budget"
label = "WIDG"
```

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
