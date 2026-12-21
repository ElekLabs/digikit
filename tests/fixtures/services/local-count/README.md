# local-count (fixture service)

The proof of the plan's core rule that a new service needs no runtime or central change (docs/plans/extensibility.md section 7, "Adding a service, end to end"). The whole service is this
folder:

```text
Cargo.toml, src/   the neutral crate: the owner `LocalCount` (`Provider`, `Records`) and the free `validate` at the crate root
dks/               the service file: `service!` call, the manifest `module.toml` (pool `counts`, generic kind `local_count_item`; `[service] test = true`)
tests/records.rs   host tests of the rule and the owner over `FakeCore`
(the scenario of the pool is `runtime/core/scenarios/src/local_count_scenarios.rs`)
```

`patchkit gen` writes everything else that names the service: its `[[service]]` row in `sdk/decl`, its kind tables (`gen_limits.rs`, `gen_sdk.rs`, the C record header), its pool in
the catalogue, the record rule in `packages/service-rules` and the declarations of its file in `packages/service-declarations`. The runtime object and the system package do not
change (`patchkit objdiff`, `patchkit:objects-check`).

The kind is generic (a module emits it with `dk_record_add`). The runtime does not know that from a list: the service's kind pair carries the flag (`KIND_GENERIC` in the length word), so
adding a service with a generic kind changes no code of the runtime. The test modules `tests/fixtures/modules/local-count-user` (three records, three of the four units) and
`local-count-user-b` (two records: over the limit, refused naming `local-count.counts`) are in folders of their own; `core/runtime:test-assembly` loads them with the service.
