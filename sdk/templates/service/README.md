# __NAME__ service

A service of the digikit runtime, made by `mise run module:new -- service __NAME__`. Answer these five questions first; `patchkit service-check` looks for the five headings.

## Owns

What state and which lifecycle this service owns, as a noun: the owner object `__CAMEL__` holds the items of the consumers that are up. (Replace with yours.)

## Offers

What other modules and services can use: the record kind `__NAME___item` and the functions this service exports (the `provided = true` imports of `sdk/decl`). (Replace with yours.)

## Limits

What it refuses and why: the pool `items` (at most 4 items together) is refused with `E_POOL`; a record body of other than 4 bytes or with key 0 is refused. (Replace with yours.)

## Firmware

Which firmware sites it hooks or fills (`[[hook]]`, `[[fill]]` in `dks/module.toml`), and the finding that records each. None yet.

## Needs

What it needs from the image or from other services: none yet. (`requires` in `dks/module.toml` names an image adapter such as `core/rows`.)

## Layout

```text
services/__NAME__/
  README.md            the five answers above
  Cargo.toml           package dkrt-svc-__KEBAB__: the neutral crate, host-tested over FakeCore
  src/lib.rs           docs, `mod` lines and `pub use` (the owner and the free `validate`) only
  src/__NAME__.rs      the owner and its parts (Provider, Records, ...)
  src/records.rs       the rule for the records of one module (and src/records/tests.rs beside it); a service names it after what it rules (`shape_rule.rs` in lfo) and exports `validate` at the crate root
  src/<noun>.rs        one concept per file; a type that grows past ~400 lines becomes a folder of verb files
  tests/contract.rs    the shared suite (`service_contract!`) and nothing else
  tests/fixture/mod.rs     four example modules and what the service holds (`ServiceFixture`)
  tests/<behaviour>.rs what only this service does
  tests/device/        device tests (one firmware fact each)
  dks/module.toml      id __ID__, role = "service"; one [[hook]] for each hook of service!
  dks/src/lib.rs       the service!(...) call and nothing else
  dks/src/hooks.rs     every hook as assembler (only when the service takes hooks)
  dks/src/fw.rs        firmware calls (only when the service needs them)
```

A new service starts with its kind declared (`[[service.record]]`, `[[service.resource]]` in `dks/module.toml`): run `patchkit gen` once, then `mise run module:check -- service/__NAME__`. The shared suite
(`tests/contract.rs`) runs about twenty cases on every device of `[targets]` over the four modules of `tests/fixture/mod.rs`: load, unload and reload leave nothing, loading what is loaded and removing twice change nothing,
a full pool is refused by name, every pool is empty after its modules leave, a hook never enters the owner. Replace the example record with yours and keep the suite green. An exception is a method of the fixture with a reason; what the suite does not run and the fixture does not say fails a case and names what to add (`a_changed` is `Changed::Module` or `Changed::Nothing(reason)`, a counted pool that the service never claims at run time is listed in `pools_judged_elsewhere`, a hook is said in `hooks(h)`: `h.fire(name, || ..)`, or `h.elsewhere(&[names], reason)` when its entry is assembler the host cannot run). The fixture includes the service file with `service_file!();`, so paths such as `crate::glue` resolve.

The neutral crate exports only `dk_module` and `DKRT_*` state symbols, has no assembler and names no firmware (no `cf.` hook or anchor names, no `dkfw`). What the service
needs from the image comes from the image adapter `runtime/platform/X`: reserved rows, hook stubs and `[[slot]]` words, and `[[info]]` data tables, found by name hash
with `dkc_info` (`CoreApi::info`). The image half is the adapter's; the runtime names neither the service nor the adapter's table.

A service is an owner object (`__CAMEL__`) that implements `Provider` (the lifecycle: `start`, `attach`, `detach`, `can_stop`, `stop`, `settle`, `reload_done`) and the parts it needs, which the
`service!` call names in `parts = [...]`: `Records` (the record kinds it owns: `validate`, `begin`, `commit`, `check`, `apply`), `DspPart`, `Ticker`, `Query` and `Describe`. A part method has a
default that does nothing, so the service overrides only what it owns. `Records::validate` is the rule for the records of a kind, as far as the record bodies alone decide it: `check` runs it
at load and `patchkit-tools records --problems` runs it on a built module, so the load and `module:check` cannot differ on these rules. What needs the device, the module's image or another kind stays in `check`.

Make it a real service:

1. Declare (the service is the file `__NAME__.dks`; the template declares one kind and one pool already) its record kinds as `[[service.record]]` (`name`, `kind`, `len`, `claims`) and its pools as `[[service.resource]]` (`name`, `limit` as a number, `table:<name>`, `profile:<key>` or `init`, `limit_kind`, `label`, `unit`) in `dks/module.toml`, then `patchkit gen`; it writes the `[[service]]` row of `sdk/decl`, the kind tables of the SDK, the catalogue `sdk/gen/catalogue.json`, the record rule (`packages/service-rules`) and the declarations of the file (`packages/service-declarations`).
2. Nothing else names the service: the workspace takes the folder (`services/*`), and a service file needs no entry in the runtime's dependencies or `owners.toml`. A service that owns a record kind has the free function `validate` at its root in its crate.
3. A service that takes hooks: one `[[hook]]` in `dks/module.toml` for each, the `service!(..., parts = [...], hooks = [("cf.x.hook.y", hooks::entry), ("cf.x.hook.z", hooks::z_ddr, sample_pool = "ddr"), ("cf.x.hook.w", hooks::w, optional)])` list (an entry with a capability filter `key = "word"` of `[capabilities]` in `devices/*.toml` is for the devices that have it, matching `when = { key = "word" }` of its `[[hook]]`; `optional` matches `optional = true`: a hook only some firmwares have, installed where the port declares its site),
   and the entry as assembler in `dks/src/hooks.rs`. A hook that takes the whole control flow of its site (no handler in `ports/fw/`) may continue in the stock code of the site with the exit `tail = true`;
   its assembler refers to `dk_tail_<8 hex digits of name_hash(hook)>`, which the port file resolves to code generated from the user's firmware (docs/PATCHING.md "Raw hooks").
   Firmware references (resolved by the port file; one example each, aliases in `[object.externs]` of `dks/module.toml`, H = hash of the hook):
   `_blit = "cf.draw.fn.blit"` then `jsr _blit` (`dk_fw_`, a firmware address; Rust takes `dkfw::draw::blit` and needs no alias);
   `_x = "hook.cf.x.hook.y.exit.1"` then `jmp _x` (`dk_exit_`, leave at the declared exit 1 of the hook's `exits`; `.exit` is the end of the site);
   `_t = "hook.cf.x.hook.y.tail"` then `jmp _t` (`dk_tail_`, the displaced instructions, then on);
   `_s = "hook.cf.x.hook.y.stock"` then `jsr _s` (`dk_stock_`, the stock path called from inside the hook; it returns);
   `_r = "hook.cf.x.hook.y.ret"` then `jmp _r` (`dk_ret_`, leave as `rts` does). See docs/PATCHING.md "Firmware references".
   A fill (the pointer slot of a fixed firmware site) is one `[[fill]]` (`slot`, `entry`, optional `devices`) in `dks/module.toml` and one `fills = [("slot", hooks::fill_fn, sample_pool = "ddr")]` entry;
   as for hooks, an entry with a capability filter is for the devices that have it. `fills` must match the `[[fill]]` entries (`exports` comes from `sdk/decl`); what the image half needs (binding the adapter's tables) is done in `Provider::start_in`.
   `dks/module.toml` and `dks/src/lib.rs` hold commented examples of each.
   A service that needs an image table (like `rows_info`) requires the adapter that provides it, as `core/services/machines` requires `core/rows`: put the adapter in `requires` of `dks/module.toml`.
   A service that offers functions to other modules: each is an `[[import]]` of the service in `sdk/decl` with `provided = true` (a function that is not a thin wrapper over the crate's `build::*` names its module in `wrapper = "fw"`). `patchkit gen` writes `dks/src/gen_exports.rs` (the pure wrappers and `exports()`); `lib.rs` declares `#[rustfmt::skip] mod gen_exports;` and passes `exports = gen_exports::exports()` after `fills =` (`hooks =` and `fills =` come first; pass `fills = []` when there is none). `service!` declares each export in `init`:
   a header entry `init` does not declare refuses the file with `E_DECL_KIND`. The header lists the provided imports. A provider may also declare the reserved `[[export]] name = "dk_service_query_v1"` and adopt the `Query` part in `parts = [...]` for [resident app queries](../../../docs/ARCHITECTURE.md#choosing-an-api).
4. `mise run module:check -- service/__NAME__` runs `patchkit-tools service-check` (the layout above, the `service!` hooks against `[[hook]]` per device, assembler only in `dks/src/hooks.rs`, firmware names only under `dks/`,
   the one exported entry symbol `dk_module`, the generated export list against the provided imports, the declarations against `sdk/decl`) and the crate's tests.
