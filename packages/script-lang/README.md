# script-lang: the generator language's compiler

The compiler turns source text into a bytecode file or diagnostics (`compile` in `src/index.ts`).
The language rules are in [docs/plans/generator-language.md](../../docs/plans/generator-language.md).
[packages/script-vm](../script-vm/README.md) runs the bytes. Mantra ships three scripts
([mantra](../../modules/tool/digikit/mantra/README.md)). The script editor on mantra's
Workbench page uses the compiler.

| Stage | File | What it does |
| --- | --- | --- |
| `parse` | `src/parser.ts`, `src/grammar.ohm` | text to a tree with source spans; only this file imports `ohm-js` |
| `check` | `src/checker/` | resolves names; checks types, arguments, params, recursion, writes to inputs and loop bounds |
| `emit` | `src/emitter/` | checked tree to instructions |
| `worstCase` | `src/worst-case.ts` | the most a run can use: instructions, loop turns and calls, depth, registers, list words |
| `runLimits` | `src/run-limits.ts` | too deep or too many registers is an error; too many turns or list words is a warning |
| `writeFile` | `src/file-writer.ts` | the file format |
| `scriptVm` | `src/script-vm.ts` | the JavaScript side of the interpreter's wasm build |
| `namesAt` | `src/names/` | the names and types at a place, for an editor; also for a script that does not compile |
| `scriptVmWasm` | `src/vm-wasm.ts` (import `@digi/script-lang/vm-wasm`) | the bytes of the wasm build, which the bundler puts in the bundle |

The file also holds what a list of scripts shows: the description (the first line of the text when it is a comment, cut
at a word to 96 bytes) and the params with their choices. `describe` of packages/script-vm reads them.

The language adds three things to section 2 of the plan:

- A param `NAME` has at most 18 bytes.
- `param NAME choice("A", "B") = "A";`: 2 to 16 names, each 1 to 24 bytes. The value is the place of the name, from 0.
- `param NAME MIN..length = DEFAULT;`: the largest value is the length of the track. `MIN` is 0 or 1.
  The checker uses 128 for loop bounds.
- `highest(scores: ints, among: bools, count: int) -> bools`: a new list with the `count` items of
  `among` that have the highest scores. Equal scores: the lower step wins. `scores` is at least as
  long as `among`. It costs one budget unit for each item of `among`.

`scripts/generate.ts` also compiles the scripts that a module ships (`modules/*/*/*/scripts/*.gen`, today mantra's) to
`src/c/generator/shipped_scripts.c` there. A module build runs no JavaScript.

`decl/isa.toml` has the instructions, limits and error codes. `decl/builtins.toml` has the built-in
names. `src/` imports nothing from Node, so it runs in a browser (oxlint `no-restricted-imports`).
The grammar reaches it as the generated `src/gen/grammar.ts`.

## Tests

```sh
pnpm exec vitest run --config vitest.host.config.ts --project script-lang      # unit
pnpm nx:pilot run @digi/script-lang:test-host-integration                      # the interpreter's contract on wasm
node packages/script-lang/scripts/generate.ts --check                          # expected: no output
```

The last command is the Nx target `@digi/script-lang:check-generated`, part of `lint`.

After a change to `src/grammar.ohm`, `decl/` or a contract case, run `node packages/script-lang/scripts/generate.ts`.

## Add a built-in

1. Add a `[[builtin]]` to `decl/builtins.toml`: `owner`, `args`, `result`, `op`, `layout` and one line of `help`.
2. If no instruction does it, add an `[[op]]` to `decl/isa.toml`. Put it at the end of its group while no file is stored anywhere.
   Add its arm in `packages/script-vm/src/interpreter.rs` and in `program/verify.rs`.
3. If its result can bound a loop, add its range in `src/checker/bounds.ts`. If it makes a list, add its capacity there and its
   words in `src/worst-case.ts`.
4. Run `node packages/script-lang/scripts/generate.ts`. It writes the files of `src/gen/` (and `isa.rs` for a new instruction).
5. For a new instruction, add a case in `packages/script-vm/tests`.

A change to the instructions or the file layout raises `[format] version` once files are stored anywhere.
