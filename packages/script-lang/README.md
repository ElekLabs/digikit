# script-lang: the generator language's compiler

Source text in, a bytecode file or diagnostics out (`compile` of `src/index.ts`). The plan and the language rules are in
[docs/plans/generator-language.md](../../docs/plans/generator-language.md); the interpreter of the bytes is
[packages/script-vm](../script-vm/README.md). The script editor on mantra's Workbench page uses it. No device or patchkit code uses it yet.

| Owner | File | Does |
| --- | --- | --- |
| `parse` | `src/parser.ts`, `src/grammar.ohm` | text to tree with source spans; the only file that imports `ohm-js` |
| `check` | `src/checker/` | names to slots, types, argument counts, params, no recursion, no write to the inputs, a known maximum for every loop and new list |
| `emit` | `src/emitter/` | checked tree to instructions |
| `worstCase` | `src/worst-case.ts` | the most a run can use: instructions, loop turns and calls, call depth, registers, list words |
| `runLimits` | `src/run-limits.ts` | too deep or too many registers is an error; too many turns or list words is a warning with the track length |
| `writeFile` | `src/file-writer.ts` | the file format |
| `scriptVm` | `src/script-vm.ts` | the JavaScript side of the interpreter's wasm build |
| `namesAt` | `src/names/` | the names and types at a place, for an editor; also for a script that does not compile |
| `scriptVmWasm` | `src/vm-wasm.ts` (import `@digi/script-lang/vm-wasm`) | the bytes of the wasm build, which the bundler puts in the bundle |

The instruction set, limits and error codes are `decl/isa.toml`, the built-in names `decl/builtins.toml`. `src/` imports nothing of node, so
that it runs in a browser (oxlint `no-restricted-imports`); the grammar reaches it as the generated `src/gen/grammar.ts`.

## Tests

```sh
pnpm exec vitest run --config vitest.host.config.ts --project script-lang      # unit
pnpm nx:pilot run @digi/script-lang:test-host-integration                      # the interpreter's contract on wasm
node packages/script-lang/scripts/generate.ts --check                          # expected: no output
```

The last command is the Nx target `@digi/script-lang:check-generated`, part of `lint`.

After a change to `src/grammar.ohm`, `decl/` or a contract case, run `node packages/script-lang/scripts/generate.ts`.

## Adding a built-in

1. A `[[builtin]]` in `decl/builtins.toml` (`owner`, `args`, `result`, `op`, `layout`, one line of `help`).
2. If no instruction does it: an `[[op]]` in `decl/isa.toml` (at the end of its group is fine while no file is stored anywhere), its arm in
   `packages/script-vm/src/interpreter.rs` and in `program/verify.rs`.
3. If a loop may be bounded by its result: its range in `src/checker/bounds.ts`. If it makes a list: its capacity there and its words in
   `src/worst-case.ts`.
4. `node packages/script-lang/scripts/generate.ts`, expected: the files of `src/gen/` (and `isa.rs` for a new instruction) are written.
5. A case in `packages/script-vm/tests` for a new instruction.

A change to the instructions or the layout of the file raises `[format] version` once files are stored anywhere.
