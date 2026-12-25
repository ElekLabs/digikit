# The service template and its generator

Status: agreed with Em 2026-12-25 (plan item S8). The template, the two rules and the generator are built on `lane/service-template`, not merged. First real user: the `midi` service.

## Today

`mise run module:new -- service NAME` runs a Python script that copies 13 files from `sdk/templates/service`. The copy is older than the layout `sequencer` and `samples` have now:

- no Syntakt target, no generated hook list, no `rlib` build, no lints;
- the README names files that are gone;
- nothing proves that a fresh service builds;
- a new service must be added by hand to `.github/dependabot.yml` and `tools/nx/cargo.mjs`.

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
    surface.toml        the version baseline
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

1. **One generator for all five kinds** (service, machine, fx, tool, LFO shape), as an Nx generator in TypeScript. They all do the same: check the name, copy a template, fill in names, generate, build. Moving only the service would leave two tools for one job. `pk_new.py` and its file-list test go. The command and its options stay.
2. **The lists go instead of being edited by the generator.** Dependabot takes `/services/*/dks`. In `cargo.mjs` every crate under `services/` is cached by rule; only extra inputs are still named.
3. **Nothing per device in the template.** The README says when to add it: a different number is device data, different code is a facet with one answer per file in `dks/src/device/`.
4. **No function that modules call, hook, commented-out code or empty folder.** A public SDK call is a promise, and a fresh service has no caller for one. It would also need a line in the hand-edited `sdk/decl/imports/order.toml`. The README gives the steps to add a call and links to the service that shows the rest: calls in `samples`, hooks in `sequencer`, a carry over a reload in `machines`.
5. **The resident query stays.** `patchkit` reads which services `sdk/decl` names from the copy it was built with, so on the first `patchkit gen` a new service is not one of them yet and needs an `[[export]]`. The query is that export. It is no SDK call: `Q_LIST` lists who holds what, and the contract fixture reads the state through it.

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
| Integration | one test makes a service in a copy of the repository (`patchkit gen` changes committed files), packs its three files and runs its suite. This keeps the template from going stale again |
| Integration | one content module of each other kind is generated and built, unless a test does that already |
| Device | none: no shipped file changes |

Size on the device: none.
