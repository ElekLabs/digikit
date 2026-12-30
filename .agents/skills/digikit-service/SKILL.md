---
name: digikit-service
description: >-
  Build or change a digikit ColdFire service (a .dks loaded from the card): the layer choice (platform table, service hook, runtime core), the service! macro, the service module.toml ([[hook]], [[fill]], [[service.resource]], [[service.record]]), exports, versions, the lifecycle (start_in, attach, detach, can_stop, State carry, reload and its refusals), and the test layers (unit over a fake, assembly, device). Use when a module needs a resource or API that no loaded service provides, when a firmware site must be hooked from the card, or when you copy services/shortcuts or services/lfo. Content modules (machine, fx, tool, lfo-shape) use digikit-module; firmware analysis uses firmware-query.
---

# digikit services

Draft (2026-11-28): written from the sources named below. Where a fact is open, the text says so. Run every command from the repository root.

A service is a ColdFire Rust file (`.dks`) that owns domain state, policy and exports for modules. The runtime loads it from the card, so it can be replaced while the device runs.

## When to use this skill

The handoff from `digikit-module`: ask "does a loaded service provide the resource or API my module needs?" Look in `sdk/decl` (imports with `provided = true`) and `services/*`. If one does, stay in `digikit-module` and declare `[uses]` / `[[service_import]]`. If none does, you need a new service or a change to one: use this skill.

Reasons to build one: a shared table or pool that several modules fill, a policy (who wins, ordering, conflicts), a firmware site that must be hooked, a record kind with its own rule.

## Pick the layer

| Layer | Holds | Changes by |
| --- | --- | --- |
| Firmware facts | `ports/fw/*.toml` declarations and `docs/findings/` | analysis ([firmware-query](../firmware-query/SKILL.md)) |
| Platform | `runtime/platform/*`: sites patched once at boot, resident stubs, tables published through `[[info]]` | a flashed change; Em decides |
| Runtime core | `runtime/core/*`: lifecycle, loader, resource ledger. It names no service | should not change for a new feature |
| Service | `services/*` (`.dks`): domain state, policy, exports, resources, records, settings. Reloadable | card upload |
| Module | `modules/*` (`.dkm`): content that declares `[uses]` | card upload |

The rule for a firmware site: record its execution context first (task or interrupt). Then:

- **Task-context site with one consumer:** the service hooks it (`[[hook]]`, installed through the `Installer`, reloaded with a guard). A pure service change.
- **Interrupt-level site, a shared site, or a site whose owner must reload live:** a platform table (a flashed change, so a core change, not a service change).
- **A site that runs after boot:** mark it `relay = true` in the port, with its `context` (interrupt, above_ui, ui or task) and a `policy` (`single`, `chain` or `all`), and bind it with an ordinary `[[hook]]` in the service; a row answers Continue, Return, Consumed or Retarget, and the rows of a chain or all site run in the services' `callback_order`. Task sites wait for the park gate; interrupt-level and level-7 rules are in `docs/plans/site-relay.md` (3.12 and section 8). It is port data, not a platform change.
- **A second consumer appears for a hook:** promote the hook to a table then. Do not build tables ahead of need.

Policy (who wins, ordering, conflicts) lives in the service. The platform only gives the site and the slots. The runtime and platform never name a service; device facts come from `devices/*.toml` and `ports/fw`, and code branches on `[capabilities]`, never on a device name.

## Find the firmware place

1. Use the firmware-query skill: `fw.py atlas TERM`, then `dossier ADDR --other IMAGE`. Check every device on its current image (devices and their capabilities are in `devices/*.toml`) and confirm callers with `tools/coldfire/refscan.py`.
2. Write the result in `docs/findings/NN-topic.md` with the marks [V], [D], [O], and index it in `docs/FINDINGS.md`. A [V] needs a second agent's check against image bytes.
3. Declare the site in `ports/fw/<subsystem>.toml` (`uv run python -m tools.firmware.catalog declare IMAGE ADDR NAME --other IMAGE2 --write`). Add `users = ["core/services/NAME"]`; it is provenance only. Rules and fields: `docs/design/firmware-decls.md`.

## The provider contract

Start with `mise run module:new -- service NAME`: it writes the standard service of `docs/design/service-standard.md`, runs `patchkit gen` and builds it (a service that passes `patchkit service-check` and the shared suite as it is, on DT2, DN2 and Syntakt). It has no function of its own that modules call; its README gives the steps to add one. The layout, the same for every service:

- `README.md`: five answers under the headings Owns, Offers, Limits, Firmware, Needs.
- `src/lib.rs` holds docs, `mod` and `pub use` only. `src/NAME.rs` is the owner (private state, verb methods); its parts sit beside it, one file per concept (`src/<noun>.rs`, tests in `src/<noun>/tests.rs`). A service with record kinds exports the free `validate` at the crate root.
- `tests/contract.rs` is the shared suite and nothing else; `tests/fixture/mod.rs` gives four example modules and what the service holds; what only this service does goes in `tests/<behaviour>.rs`; device tests in `tests/device/`.
- `services/NAME/dks/` is the service file: `lib.rs` (the `service!` call), hooks, the exports modules call, generated `gen_exports.rs` (never edit), and `module.toml`.

A service that does not follow yet is listed in `tools/lint/service-layout-baseline.json`; the list only shrinks. For a service that reaches device-only calls through a `Host` trait, read `services/project`.

**The `service!` macro** (`runtime/core/svc-rt/src/service.rs`, doc comment on top) emits the module record, the ABI word, the owner cell `DK_SVC_OWNER`, the part tables and `dk_svc_declare`. Its form:

    dkrt_svc_rt::service!(Owner, "shortcuts", &[],
        parts = [Tick, Query], hooks = [...], fills = [...],
        patches = [...], exports = gen_exports::exports(), tick = f);

Each optional list comes in that order. Parts are traits the owner implements: `Records`, `Dsp`, `Tick`, `Query`, `Describe`, `State`, `Payloads`, and `Reentry` (an event queue for a callback that arrives while the owner is busy). The lifecycle part (`Provider`) is always there. `Provider` is in `runtime/core/abi/src/provider/contract.rs`: `declare`, `start_in`, `attach`, `detach`, `can_stop`, `can_leave`, `can_detach`, `stop`, `settle`, `reload_done`.

Rules from `services/shortcuts/README.md`:

- State is private. A hook reaches the owner with `DK_SVC_OWNER.with(|s| ...)`; before `start` or after `stop` it gets `None` and answers "no service".
- A failed `start_in` leaves nothing to drop.
- A nested call into the owner is refused (busy state). Use `Reentry` for callbacks.

**The service `module.toml`** (read `services/shortcuts/dks/module.toml` and `services/lfo/dks/module.toml`; checked by `patchkit-tools service-check`):

- `[module]` has `role = "service"`, `service = "NAME"`, `callback_order` and `requires`.
- `[[hook]] name, entry, devices` names a site of `ports/fw`. Each `[[hook]]` is also an entry of `hooks = [...]` in `service!` with the same filter: `devices` or `when = { key = "word" }` (a `[capabilities]` key of `devices/*.toml`) is `key = "word"` in the call, `optional = true` (a hook only some firmwares have, installed where the port declares its site) is `optional`; a hook that is not `optional` needs a site on every port of its devices. A `[[fill]]` fills a pointer slot of an adapter. `[[patch]]` entries pair with `patches = [...]`.
- `[[service.resource]]` (`name`, `limit`, `aggregate`, `scale`, `draws_from`) declares a capacity the service owns, once: `limit` is a number, `"device:NAME"` or `"chain:PLACE"`, and `patchkit gen` writes `src/gen_resources.rs`, the catalogue and the workbench names from it ([one declaration](../../../docs/design/module-limits.md#one-declaration-per-resource)). `[[service.record]]` (`name`, `kind`, `len`) declares a record kind local to it. Parsing is in `packages/patchkit-contract/src/resource/` and `service_record.rs`. `[[service.uses]]` (`table`, `rows`) claims rows of a shared platform table (`services/shortcuts` takes one of `key_subscribers`); the packer writes it as a `USES` item and the ledger counts it against the pool `table.<name>` (`packages/patchkit/src/service_use.rs`). **Open:** those sources say the packer does not write them yet (RC3); check the current state before you rely on them. `tests/fixtures/modules/local-ping/src/lib.rs` says the same of its record, resource and settings fields.
- `[[object]]` names the built `.dko.json`, placed in `cf.expansion`. `[object.externs]` aliases hook exits into imports.

**Exports and lookups.** The functions a service exports are `provided = true` imports in `sdk/decl`; `patchkit gen` writes `gen_exports.rs`. A service with its own API outside the SDK lists `[[export]]` names (fixture `test/local-ping`: `local_ping_value`, `dk_service_query_v1`). A consumer declares `[[service_import]] service, min_version, names` (fixture `local-ping-user`).

**Versions.** Packed `major << 16 | minor << 8 | patch`. `version_satisfies(provided, minimum)` in `runtime/core/abi/src/version.rs` is the one rule: in 0.x the same minor and a patch at least the minimum, from 1.0 the same major and not older. Each service owns its version (`[module].version`) and the `since` of its imports; `node tools/nx/service-versions.mjs` checks a bump against `surface.toml`, and a MINOR bump refuses the modules packed against the earlier MINOR. A provided import's `since` stays on the service's current MINOR (the release bump raises them; the gate fails otherwise), so the service's modules rebuild after a MINOR. Fixtures: `local-ping` (1.2.0), `-user` (needs 1.2.0), `-user-b`, `-old-user` (a need the provider no longer meets, refused).

**Claims and resources.** The core's `ResourceLedger` (`runtime/core/fit/src/ledger.rs`) counts pools `(owner, name)` with a limit and sums consumers' claims. `PackageManager` holds it (`runtime/core/lifecycle/src/manager.rs`; plans and claims in `manager/resources.rs`), but the real manifest returns empty `resources()`/`wants()` (`runtime/core/src/rs/src/package/lifecycle/manifest.rs`) because no packed header declares pools yet (RC3), so it refuses nothing [O]. Today the services own the claim policy in the `Dsp` part (`DspPart` in `runtime/core/abi/src/provider/parts.rs`: `admit`, `claim`, `release`, `clear`); read `services/machines/src/voices/dsp/claim.rs` and `services/fx/src/dsp_rows/`. The core never decides who wins.

## Lifecycle

- **start:** `start_in` writes the state into the cell, in the file's `init`, before the declarations. Subscribe to tables and install hooks here. A refusal fails the start, so a module that needs the service is refused instead of binding things nobody delivers (shortcuts does this when the image has no key table).
- **attach / detach:** `attach` runs for each consumer that comes up; `detach` frees what that consumer owns and must be idempotent (it also runs for a consumer attached only in part).
- **can_stop:** answer `Err` while a take-down is unsafe (for example the transport plays). It names no consumer. `E_BUSY` is work in flight: answer it while anything outside the service holds a pointer into it, it holds a lease, or it reads or writes data (a queued load, a job); the live job asks again. A module's take-down asks `can_detach` of every service, which is `can_stop` unless you override it: answer yes there only when `detach` is safe while busy and ends the work (`samples`).
- **take down / bring up:** consumers go down first, services up first (`runtime/core/lifecycle/src/manager/`: `take_down.rs`, `bring_up.rs`). A hook or `[[patch]]` has its stock bytes restored before `stop`.
- **reload:** `PackageManager::reload` (`manager/reload.rs`) takes the service and its live consumers down and up again. Reloading a service reloads its consumers.
- **reload refusals:** the generic ones are in `runtime/core/src/rs/src/package/reload/refusal.rs`, in order: safe mode, transport not stopped, open upload, card busy, a menu built for the module. Then each service's `can_detach` (for a module) or `can_stop` (for a service). Graph refusals (unmet, incompatible, cycle) are in `runtime/core/lifecycle/src/refusal.rs`.
- **carried state:** the `State` part (`export_max`, `export`, `import`, `VERSION`, `ACCEPTS_FROM`) keeps state across a reload of the service. Examples: `services/project/src/project.rs`, fixture `local-ping`. `import(None)` must work: it starts clean.
- **entry context:** a UI-task entry may touch UI-task tables. An interrupt-level entry may not take the owner's busy state or call task services. Subscribe and unsubscribe run in the UI task only (`keys/src/subscribers.rs`).

## Calling module code

A service that stores a module's callback (a key handler, a step, a completion) keeps it as a `dkrt_abi::module_callback::ModuleCallback` and fires it with `callback.call(core, index)`; it never calls the function pointer itself. `ModuleCallback::capture(core, f, arg)` takes the running module as the owner (call it from an export that a module calls in `init`; it refuses outside module code), `ModuleCallback::of(core, owner, f, arg)` is for a record the loader applies. A callback keeps the load generation of its owner's record (`CoreApi::load_generation`) from when it was made; when another file is loaded into that record the core refuses it too. `call` goes to `CoreApi::call_module`: the core makes the module the running source for the call (so `current_source()` and handle checks inside the callback are the module's, and a crash is the module's), restores the earlier source, and refuses an unloaded owner, or a record that took another file since, with `E_NOT_FOUND`. Fire on a task, from a tick: an interrupt hook only queues the call. Drop the module's queued calls in `detach`. Where a record keeps an offset into the image, hide the encoding in one type. A callback in a module's `dk_module_actions` table is not the service's: the core reads the tables, and a service fires an action by its id (`CoreApi::fire`), as `services/shortcuts` does. Host tests over `FakeCore` get `call_module` with the owner as `current_source` during the callback, recorded as `ServiceCall::CallModule`; the owner must be loaded (`core.load_module(owner, id)`; `unload_module` and a second `load_module` make an earlier callback stale).

## Tests, by layer

Design bar: most proof is unit tests over fakes, some assembly tests, few device tests. When a test is hard to write low, change the code's shape (inject a fake, split the pure part).

1. **Unit:** a trait seam with a fake, tests beside the code. The shared suite is `tests/contract.rs`: `dkrt_service_suite::service_contract!(fixture::NameFixture)` makes one test for each case (load, unload and reload leave nothing, loading what is loaded and removing or stopping twice change nothing, a full pool is refused by name, every pool is empty after its modules leave, a hook never enters the owner, the kinds match the manifest) and runs it on every device of `[targets]`. It reads the parts from the row of the `service!` call and the kinds, pools, hooks and devices from `dks/module.toml`; the fixture (`tests/fixture/mod.rs`, a `ServiceFixture`, which includes the service file with `service_file!();`) gives the four modules, `state` and `WORK`. `WORK` has no default: `Work::Nothing(reason)` when everything ends within its call, else `Work::Outlives(start)`, and then `can_stop` answers busy until the work has ended; the suite unloads the service in the middle of it. An exception (data that outlives a module, a word a release may leave) is a method of the fixture with a reason. What the suite does not run and the fixture does not say fails the case and names what to add: `a_changed` is `Changed::Module(..)` or `Changed::Nothing(reason)`; a counted pool the service never claims at run time (`pool_claim`) is listed in `pools_judged_elsewhere` with the reason (the package manager judges it at load), or, when the code keeps the limit itself, in `pools_held_by_the_service` with a module that claims the whole pool, a second that does so with other keys and another `sel`, and one that claims one more (the suite compares the number with `module.toml`, sees units left behind and refuses a service that also calls `pool_claim`); each `[[hook]]` of the device is said once in `hooks(h)`: `h.fire(name, || ..)` calls the entry (the suite counts the calls), or `h.elsewhere(&[names], reason)` for entries in assembler that the host cannot run, with the tests that cover them (a name that is no hook, and a hook said twice, fail). The file's public names are the root of the test crate, so paths such as `crate::glue` resolve; a module the file declares without `pub` is not reachable, so declare it `pub mod`. Example: `tests/fixtures/services/local-count/tests/fixture/mod.rs`. The old entry `dkrt_test_support::provider_contract` stays for the services that have not moved. `pnpm nx:pilot run dkrt-svc-NAME:rust-tests`.
2. **Assembly:** one case that fits and one typical refusal on the canonical fixtures: `pnpm nx:pilot run core/runtime:test-assembly`. Fixtures in `tests/fixtures/modules` (DRY: reuse `local-ping*`, add a variant only for a distinct identity).
3. **Device:** one firmware fact per test, waits on events or state (`rt.listen()`, `events.until`), never fixed time; the test record names the fact. On card rigs run inside `h.usb`. Example: `services/shortcuts/tests/device/shortcuts.device.test.ts`. Run `pnpm nx:pilot run PROJECT:test-device--FILE--<device>` on each device (device ids are in `devices/*.toml`). One device workload at a time.

Iteration and generated files:

    pnpm nx:pilot run core/runtime:rust-tests
    pnpm nx:pilot run core/runtime:build-objects
    dist/patchkit/patchkit --root . build --tree runtime
    dist/patchkit/patchkit --root . build --tree services
    pnpm nx:pilot run patchkit:objects-check
    mise run dk:dev -- ID --device <device> --keys 'tap:...,shot:NAME'   # DSP mode link by default: no DSP code runs; --dsp sharc --why TEXT only for audio or DSP state
    mise run module:check -- AUTHOR/NAME
    DIGI_GATE_BASE=origin/main mise run test

On a merge conflict in `*.dko.json`, take main's version and regenerate. `dk:dev` is not a proof; finish with the owner's checks.

## Worked examples

**Tables a module declares (shortcuts).** A service can read what a module declares in const tables of the module without a record kind or a builder call. The packer lists the tables as `EXPORTS` items of the module (name hash and image offset; tags 19 and 20 are retired; the header holds no module content, `packages/dkheader`); the loader keeps the whole table of each selected module (`HeaderTables`, boot and live load and reload alike); the service reads the exports in `Provider::attach` with `CoreApi::header_items(at, tag, out)`, where `at` is `core.boot_index()` while the module loads. The core copies bytes and parses nothing (an absent tag is `Ok(0)`, an `out` too small is `Err(ItemsTooSmall)`; `BOOT_TABLE_MAX` bytes hold any tag): what a tag means and the layout of its items belong to `dkheader` and the service (the decoupling rule, docs/ARCHITECTURE.md). The service never reads the table from `FakeCore` by hand: a test sets the items with `FakeCore::set_header_items` and the module's entries as words of `core.mem`. `dkrt_abi::keys::keys_of(core, at, service, kind, out)` is the same call for the `KEYS` tag.

**Shortcuts on `core/input`'s key table** (PR #789). The key walker is shared and runs in the UI task before any view, so the platform owns it:

- Platform: `runtime/platform/input/keys/` (the crate `dkrt-input-keys`: `KeySubscribers`, `KeyCapture`, `KeyWalk`), `runtime/platform/input/src/rs/` (its statics and C seams), `src/cf/key-walk.s`, and the shared platform table `key_subscribers` (`[[table]]` in its `module.toml`, one routine pointer a row). The first subscriber that returns nonzero consumes the event; else the stock walker runs.
- Service: `services/shortcuts` takes one row of the table with `table_hold_free` in `start_in` (`subscription.rs`) and writes no vacant value: the table clears the row when the service stops. `detach` drops the consumer's actions, bindings and queued calls. No `[[hook]]` in its `module.toml`. The policy (two-key combinations, bindings) stays in the service; `Q_LIST` lists the bindings.
- Fake: `FakeCore` has the table (`set_tables`) over `FakeRows`; `tests/subscription.rs` covers a missing table, a full one and the clearing at stop.
- Gate command: `workspace:key-slots` (`node tools/nx/key-slots.mjs`) checks the slot count of the header against `[limits] key_subscribers`.

**LFO on `core/lfo-table`.** The tick reads the wave tables in the engine task, so the platform owns them: `runtime/platform/lfo-table` (README: what the module changes in the image). `services/lfo` binds the image's table in `dks/src/image_table.rs` and fills it (`wave_table.rs`, 32 samples per wave, UI task). It owns the `lfo_shape` record kind and the rule for it. Its UI hooks (task context, one consumer) are `[[hook]]` entries in `services/lfo/dks/module.toml`.

The contrast is the rule above: lfo's UI sites are hooks; the tick and walker sites are tables.

## Checklist before a PR

- [ ] Layer choice stated: each firmware site has its context recorded, and the hook or table decision is explained.
- [ ] Finding written and indexed; `ports/fw` declaration with `users`.
- [ ] No branch on a device name in hand-written code: `node tools/lint/test-contract.mjs` (rule `no-device-branch`).
- [ ] Generated objects rebuilt (`build-objects`, `build --tree runtime`, `--tree services`), `patchkit:objects-check` passes. `patchkit gen --check` is clean.
- [ ] Size before and after: `dist/patchkit-tools/patchkit-tools --root . size --device <devices>` (see `patchkit --help`; `--baseline FILE` compares).
- [ ] `core/runtime:test-assembly` passes.
- [ ] Merge gate run once: `DIGI_GATE_BASE=origin/main mise run test:all`, plus lint, fmt-check, typecheck.
- [ ] PR text lists tests per layer (unit / assembly / device) and quotes the gate's selected and skipped lines.
- [ ] No firmware bytes, no `out/` content committed.

## References

`services/shortcuts/README.md` (the template and its rules), `docs/plans/runtime-contract-and-lifecycle.md` (the contract design), `docs/design/firmware-decls.md`, `docs/TESTING.md`, `docs/MODULES.md`.
