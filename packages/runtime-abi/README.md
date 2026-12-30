# runtime-abi

How the runtime's interface to modules and services changed between two commits: `none`, `additive` or `breaking`.

```sh
mise run runtime-abi:check -- --base origin/main        # --head defaults to HEAD; --json for a filter
```

```text
runtime-abi: runtime additive (61a2b9031..pr-1094)
  additive  import:dk_ui_message: added
runtime-abi: service samples additive
  additive  samples:import:dk_sample_pool_free: added
```

The command exits 0 whatever the class: a policy filter reads the class; it is not a gate.

## Source of truth

Two files declare the runtime interface, and `patchkit gen` writes every header and binding from them:

- `sdk/decl`: the imports (every non-prose key), the callback types, the machine contract, the result codes and states, the handle lists, `[runtime].version`;
- `runtime/core/abi.toml`: the exports (`[[fn]]`), the structs, the constants and the host directory ids.

A declaration is compared whole; only the prose keys (`doc`, `text`, `note`, `intro`, `rules`, `desc_doc`) and `since` are ignored, so an unknown new key is a change. `src/sdk-decl.ts` is the one reader of the declaration folder sdk/decl; `tools/nx/service-surface.mjs` and `service-versions.mjs` import `src/service-surface.ts` from here.

Each service has its own surface: its provided imports (name and ABI signature, from sdk/decl; the format of `services/<service>/dks/surface.toml`) and, whole, its `[[service.record]]`, `[[service.resource]]` and `[service.uses]` tables of `module.toml` (the loader and the claims of dependents read them). Its own firmware patching (`[[hook]]`, `[[patch]]`, `[[fill]]`, `targets`, `object`, `gen`) is not part of it. Those are the narrowest real source: the `gen_exports` tables implement exactly these imports and carry no signatures. A service is classified on its own, so a filter can run only its dependents.

## Classes

- **breaking**: a declaration removed or changed in any key; every struct change, growth included (no marker says a struct is runtime-allocated and reached by pointer only; one in abi.toml could relax this later), and every struct that embeds a changed struct by value, with the chain; a list (host directory ids, handle names) changed anywhere but its end; the optional imports (`requires`), which the generated extern list, `ADDRESSES` and stub table index by position, inserted into before the last one, reordered or removed from the middle (the reason names the first entry that shifted; the imports of the runtime's own table and the provided imports are matched by name, so their order is not compared); the runtime MINOR or MAJOR moved (0.x: a MINOR may break the formats below). For a service: an import removed or with a changed signature, a record removed or changed.
- **additive**: a declaration added, a list grown at its end; for a service an import or record added. A PATCH bump alone is `none`.
- **none**: nothing declared changed.

## Not in the snapshot

The `.dkm` and service file formats, the store format, the SysEx protocol (`[protocol.*]`), the `[[core_pool]]` and `[[core_table]]` sizes, the `[limits]` values, the log kinds, the DSP register contract and C-only headers not generated from the two files are not compared; the MINOR rule stands in for the formats. The built export tables (`runtime/core/build/*.dko.json`) carry symbol names without signatures and are not read. The platform modules' own exports (core/ui, core/input) are the imports of sdk/decl with `requires`, so they are in the runtime class, not in a service.
