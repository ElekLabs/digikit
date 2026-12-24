# Limits a module can run into

Status: agreed with Em 2026-12-25, not built (plan step 3c). `samples` part after #1503; `shortcuts` part after that session's service PRs.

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
| `samples.clients` | `SMPL` | 2 / 2 / 4 | 1 when its DSP part has a sample track table, or it imports `dk_sample_pool_open` |
| `shortcuts.bindings` | `KEYS` | 16 / 16 / 16 | the rows of `dk_module_key_bindings` |
| `shortcuts.actions` | `ACT` | 32 / 32 / 32 | the rows of `dk_module_actions` |

- The packer already reads the DSP part and both tables, so a module author writes nothing.
- Declaring a pool is a block in the service's `module.toml`, like those of `lfo`:

  ```toml
  [[service.resource]]
  name = "clients"
  title = "modules that play samples"
  limit = "profile:sample_clients"
  limit_kind = "budget"
  label = "SMPL"
  unit = "modules"
  ```

- The number in the code and the number in the pool come from one place, so they cannot differ.
- The services keep their own check: a file packed before this change states no claim.

**Not in the ledger, against the plan:**

- **`sequencer` track claims.** The question is whether track 3 is taken, not how many are left. The refusal is already logged with the owner.
- **Sample entries.** Each module has its own 16, so no other module can use them up.

**One silent loss gets a voice:** `shortcuts` drops a key call when 16 are waiting. It logs that once per overflow.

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
| Contract | the standard suite already empties and fills every declared pool; both services get it by declaring |
| Integration | a real packed module that does not fit is refused by the pool's name, and nothing is left behind |
| Device | one existing capacity test, with the new rows |

Size: about 100 bytes of table data per service. No arena memory: the ledger has room for 16 service pools, 11 are used.
