# The service template and its generator

Status: agreed with Em 2026-12-25 (plan item S8), and done: the template, the two rules and the generator. First real user: the `midi` service.

## Before

`mise run module:new -- service NAME` ran a Python script that copied 13 files from `sdk/templates/service`. The copy was older than the layout `sequencer` and `samples` had:

- no Syntakt target, no generated hook list, no `rlib` build, no lints;
- the README named files that were gone;
- nothing proved that a fresh service built;
- a new service had to be added by hand to `.github/dependabot.yml` and `tools/nx/cargo.mjs`.

## After

One command writes a service that builds, passes the standard suite on all three devices and needs no other file edited:

```console
$ mise run module:new -- service midi
```

```text
services/midi/
  README.md             what it owns, offers, limits, needs; how to add a call; links to more
  Cargo.toml
  src/
    lib.rs              module doc and exports
    midi.rs             the owner: private state, verbs
    midi/tests.rs       unit tests on a fresh owner
    records.rs          the rule for one module's records;  records/tests.rs
  dks/
    module.toml         records, pools, targets, the resident query
    Cargo.toml, Cargo.lock
    src/lib.rs          the `service!` call
  tests/
    contract.rs         one line: the standard suite
    fixture/mod.rs      two small modules and one that is refused
```

The example inside is the smallest whole service. A module claims items from a pool of four through its records, the owner keeps who holds what, an unload gives them back.

```rust
pub struct Midi { items: [Option<Item>; ITEMS] }   // private

impl Midi {
    fn claim(&mut self, module: ConsumerId, key: u32) -> Result<(), Status> { .. }   // Records::apply
    fn release(&mut self, module: ConsumerId) { .. }                                 // Provider::detach
}
```

## Choices

1. **One generator for all five kinds** (service, machine, fx, tool, LFO shape), as an Nx generator in TypeScript. They all do the same: check the name, copy a template, fill in names, generate, build. Moving only the service would leave two tools for one job. `pk_new.py` and its file-list test go. The command and its options stay. There are two ways into the one generator function:

   - `mise run module:new -- KIND ID` reads its own command line (`command-line.ts`) and takes every value as typed.
   - `nx g ./tools/generators/module:module KIND ID` is Nx's own way, with `--dry-run`. Nx makes a number of a value that looks like one before the generator sees it (`--short 0x1F` arrives as 31), so the generator refuses a number and names `mise run module:new`.
2. **The lists go instead of being edited by the generator.** Dependabot takes `/services/*/dks`. In `cargo.mjs` every crate under `services/` is cached by rule; only extra inputs are still named.
3. **Nothing per device in the template.** The README says when to add it: a different number is device data, different code is a facet with one answer per file in `dks/src/device/`.
4. **No function that modules call, hook, commented-out code or empty folder.** A public SDK call is a promise, and a fresh service has no caller for one. It would also need a line in the hand-edited `sdk/decl/imports/order.toml`. The README gives the steps to add a call and links to the service that shows the rest: calls in `samples`, hooks in `sequencer`, a carry over a reload in `machines`.
5. **The resident query stays.** `patchkit` reads which services `sdk/decl` names from the copy it was built with, so on the first `patchkit gen` a new service is not one of them yet and needs an `[[export]]`. The query is that export. It is no SDK call: `Q_LIST` lists who holds what, and the contract fixture reads the state through it.

6. **A new service has no version baseline.** `tools/nx/service-versions.mjs` compares a service without `dks/surface.toml` with what `origin/main` has; one that is not there is new and has nothing to break, so replacing the example is free.

7. **The limit is written twice, and the suite compares the two.** 4 is `limit` in `dks/module.toml` and `ITEMS` in the owner. The fixture names the pool in `pools_held_by_the_service` with a module that claims the whole pool, a second one with other keys that does the same after the first has left, and one that claims one more; the suite fails when the numbers differ, when units stay behind, or when the service also calls `pool_claim`. There is no generator for limits: `limit = "init"` gives the ledger no number (it reads 0, `pool_sheet.rs`), so every claim of a record would be refused, `profile:KEY` needs a line in each device file and a constant written by hand in `devgen.rs` for each service, and one source needs `patchkit gen` to write the number of a pool beside the `POOL_` names it writes already.

## What a new service adds to generated files

The generator runs `patchkit gen`; nobody edits these. Commit them with the service.

- new: `sdk/decl/services/NAME.toml`
- `Cargo.lock`
- `packages/service-declarations/Cargo.toml`, `src/gen_registry.rs`
- `packages/service-rules/Cargo.toml`, `src/gen_registry.rs`
- `packages/dkheader/src/gen_limits.rs`
- `packages/dk-session/src/gen_proto/records.ts`
- `packages/workbench-core/src/gen_resources.ts`
- `runtime/core/sdk/src/gen_sdk/shared/records.rs`
- `sdk/include/dk/shared/records.h`
- `sdk/gen/catalogue.json`
- `tools/device/dkproto/records.py`

## Steps

1. Prove by hand that a service from today's template builds, on a throwaway copy, and write down what is missing.
2. The template in the new layout; the two lists become rules.
3. The generator for all five kinds; the Python tool and its test go; docs and the two skills follow.

## Proof

| Level | What |
| --- | --- |
| Unit | the generator on Nx's in-memory tree: names, refused names, a folder that exists is left alone |
| Integration | one test makes a module of each kind in a copy of the repository (`patchkit gen` changes committed files). It generates and builds them with the commands of `module:new` (the content modules compile patchkit once in the copy). The service is built, packed for three devices and checked by `patchkit` and `patchkit-tools` as the repository built them (`patchkit:cli`, `patchkit-tools:cli`), passes its suite, and the generated registries compile with it; the Nx target that `module:new` runs for its build must exist (running it in the copy is too slow). It is not cached: it runs in a copy of the whole repository, so a list of inputs could not be complete |
| Device | none: no shipped file changes |

Size on the device: none.
