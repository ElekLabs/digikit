# runtime-abi

How the runtime's interface to modules and services changed between two commits: `none`, `additive` or `breaking`.

```sh
mise run runtime-abi:check -- --base origin/main        # --head defaults to HEAD
```

```text
runtime-abi: additive (61a2b9031..pr-1094)
  additive  import:dk_ui_message: added
```

The command exits 0 whatever the class: a policy filter reads the class; it is not a gate.

## Source of truth

Two files declare the interface, and `patchkit gen` writes every header and binding from them:

- `sdk/sdk.toml`: the imports (name, signature, `since`, provider, context), the callback types, the machine contract, the result codes and states (`[load.*]`), the handle lists, `[runtime].version`;
- `runtime/core/abi.toml`: the exports (`[[fn]]` signatures), the structs (field lists), the constants and the host directory ids.

`src/runtime-interface.ts` reads both into one snapshot; `src/classify.ts` compares two. Prose (`doc`, `text`) never counts.

## Classes

- **breaking**: a declaration removed or changed (signature, constant value, result code); a list changed anywhere but its end (struct fields, host directory order); the runtime version moved by a MINOR or MAJOR (0.x: a MINOR may break the formats below, which no snapshot holds).
- **additive**: a declaration added, or a list grown at its end (a struct only grows at its end). A PATCH bump alone is `none`.
- **none**: nothing declared changed.

## Not in the snapshot

The `.dkm` and service file formats, the store format, the SysEx protocol (`[protocol.*]`), the `[[core_pool]]` and `[[core_table]]` sizes, the `[limits]` values, the log kinds, the per-service module versions and the DSP register contract are not compared; the MINOR rule stands in for the formats. The built export tables (`runtime/core/build/*.dko.json`) carry symbol names without signatures and are not read.
