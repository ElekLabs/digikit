# __NAME__ service

A service of the digikit runtime, made by `mise run module:new -- service __NAME__`. Replace the example with your service; `patchkit service-check` looks for the first five headings.

## Owns

The items that modules hold. The owner `__CAMEL__` (`src/__NAME__.rs`) keeps which module holds which item.

## Offers

The record kind `__NAME___item`. A module emits one with `dk_record_add` to claim an item; an unload gives it back. A resident app lists who holds what with the resident query (`Q_LIST`).

## Limits

The pool `items` holds 4 items. A module that does not fit is refused. A record body of other than 4 bytes, key 0 or a key twice in one module is refused.

## Firmware

No hook and no fill.

## Needs

Nothing from the image and no other service.

## When modules call your service

The service has no SDK function that a module calls: a public SDK call is a promise, so add one when it has a caller. [`samples`](../samples/README.md) is the example.

1. Declare the call in `sdk/decl/imports/__NAME__.toml`: an `[[import]]` with `name`, `service = "__NAME__"`, `provided = true`, `wrapper = "exports"`, `since` (the service's current `MAJOR.MINOR.0`), `context`, `sig` and `doc`.
2. Add its name at the end of `order` in `sdk/decl/imports/order.toml`. The list is the order of the runtime's own tables, so a name at the end leaves every entry before it in place.
3. Write the function in `dks/src/exports.rs`. In `dks/src/lib.rs` add `pub mod exports;` and `#[rustfmt::skip] mod gen_exports;`, and pass `exports = gen_exports::exports()` after `fills =`.
4. Run `patchkit gen`: it writes `dks/src/gen_exports.rs` and the SDK headers. Then run `node tools/nx/service-versions.mjs`, which says whether the version must rise.

## More

- A firmware hook: [`sequencer`](../sequencer/README.md).
- State that survives a reload of the service: [`machines`](../machines/README.md).
- Sample pools: [`samples`](../samples/README.md).
- A value that differs between devices is device data (`devices/*.toml`). Code that differs is a facet with one answer in each file of `dks/src/device/`.

## Files

```text
Cargo.toml                the neutral crate dkrt-svc-__KEBAB__, host-tested over FakeCore
src/lib.rs                docs, `mod` lines and `pub use`
src/__NAME__.rs           the owner and its parts (tests in src/__NAME__/tests.rs)
src/records.rs            the rule for the records of one module (tests in src/records/tests.rs)
tests/contract.rs         the shared suite and nothing else
tests/fixture/mod.rs      two modules, one that is refused, and what the service holds
dks/module.toml           id __ID__: records, pools, targets
dks/src/lib.rs            the service!(...) call
dks/surface.toml          the version baseline (tools/nx/service-versions.mjs writes it)
```

## Check

`mise run module:check -- service/__NAME__` runs `patchkit-tools service-check` and the crate's tests. The shared suite runs on every device of `[targets]`: load, unload and reload leave nothing, loading what is loaded and removing twice change nothing, a full pool is refused by name, every pool is empty after its modules leave.
