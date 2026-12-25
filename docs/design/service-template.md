# The service template and its generator

Status: agreed with Em 2026-12-25, not built (plan item S8). Step 1 is done (2026-12-25, below). Step 2 waits for one decision: how the template's service exports its function. First real user: the `midi` service.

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
  README.md             what it owns, offers, limits, needs from the firmware
  Cargo.toml
  src/
    lib.rs              module doc and exports
    midi.rs             the owner: private state, verbs
    midi/tests.rs       unit tests on a fresh owner
    records.rs          the rule for one module's records;  records/tests.rs
  dks/
    module.toml         hooks, records, pools
    src/lib.rs          the `service!` call
    src/exports.rs      the functions other modules call
    src/gen_*.rs        generated
  tests/
    contract.rs         one line: the standard suite
    fixture/mod.rs      two small modules and one that is refused
```

The example inside is the smallest whole service: modules claim items from a pool of four, one function answers how many a module holds, an unload gives them back.

```rust
pub struct Midi { items: [u8; ITEMS] }            // private

impl Midi {
    pub(crate) fn claim(&mut self, module: ConsumerId, n: usize) -> Result<(), Status> { .. }
    pub(crate) fn release(&mut self, module: ConsumerId) { .. }
    pub fn held_by(&self, module: ConsumerId) -> usize { .. }
}
```

## Choices

1. **One generator for all five kinds** (service, machine, fx, tool, LFO shape), as an Nx generator in TypeScript. They all do the same: check the name, copy a template, fill in names, generate, build. Moving only the service would leave two tools for one job. `pk_new.py` and its file-list test go. The command and its options stay.
2. **The lists go instead of being edited by the generator.** Dependabot takes `/services/*/dks`. In `cargo.mjs` every crate under `services/` is cached by rule; only extra inputs are still named.
3. **Nothing per device in the template.** The README says when to add it: a different number is device data, different code is a facet with one answer per file in `dks/src/device/`.
4. **No hook, commented-out code or empty folder.** The README links to the service that shows each: hooks in `sequencer`, a carry over a reload in `machines`, pools in `samples`.

## Steps

1. Prove by hand that a service from today's template builds, on a throwaway copy, and write down what is missing.
2. The template in the new layout; the two lists become rules.
3. The generator for all five kinds; the Python tool and its test go; docs and the two skills follow.

## What step 1 found

A service made from today's template, after one `patchkit gen`: `module:check` passes (26 tests) and `core/services/NAME:pack` writes the `.dks` for DT2 and DN2. Missing: the Syntakt target, the `rlib` build, the lints, a cached `rust-tests` and the Dependabot entry. Its comments and README name files that do not exist. `patchkit gen` changes 12 committed generated files, because the service has a record kind.

**Open.** A service with a record kind gets a `[[service]]` row in `sdk/decl`, so patchkit treats it as an SDK service and refuses `[[export]]` for its own functions (checked with `patchkit pack`). Its exports must be `provided = true` imports: a file `sdk/decl/imports/NAME.toml`, a line in the hand-edited `sdk/decl/imports/order.toml`, and a public SDK call for each new service. The design does not say this, and says that a new service needs no other file edited.

## Proof

| Level | What |
| --- | --- |
| Unit | the generator on Nx's in-memory tree: names, refused names, a folder that exists is left alone |
| Integration | one test makes a service, builds its three files and runs its suite. This keeps the template from going stale again |
| Integration | one content module of each other kind is generated and built, unless a test does that already |
| Device | none: no shipped file changes |

Size on the device: none.
