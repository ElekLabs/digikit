# script-vm: the generator language's interpreter

`no_std`, no allocation, no `u128`, no unsafe. `ScriptVm::load` verifies a bytecode file and refuses anything else without a panic;
`ScriptVm::run` makes the step mask of one pass within a budget of loop turns and calls, a call depth and a fixed memory. A refused load
or a failed run changes nothing. Registers and list memory are cleared at the start of each run, so a result depends only on the script and
its inputs, also for a hand-made file. The files are written by [packages/script-lang](../script-lang/README.md), which also generates
`src/isa.rs` and `src/error.rs` from its `decl/`. No device code uses it yet.

`wasm/` is the thin crate for `wasm32-unknown-unknown` (crate `script-vm-wasm`) its JavaScript side is `packages/script-lang/src/script-vm.ts`.

## The seam contract

`tests/script-vm.contract.test.json` is the table of cases every build of the interpreter runs: script, params, length, trigs, previous;
expected steps, checksum or error. The scripts are `tests/cases/*.gen`, and `tests/cases/*.asm` (instructions of one function, for files the
compiler never writes); their bytes, `tests/script-vm.bytecode.json`, are written by
`node packages/script-lang/scripts/generate.ts` (the compiler owns them, and `check-generated` fails when they are stale), so the run also
proves the TypeScript writer against the Rust reader. Runners: `tests/conformance.rs` (host) and
`packages/script-lang/tests/script-vm.wasm.test.ts` (wasm); the device joins with plan step 3.

## Tests

```sh
node tools/nx/rust-env.mjs -- cargo test -p script-vm        # unit tests and the host runner of the contract
pnpm nx:pilot run @digi/script-lang:test-host-integration    # the wasm runner
pnpm nx:pilot run script-vm-wasm:wasm                        # expected: dist/script-vm-wasm/wasm32-unknown-unknown/release/script_vm_wasm.wasm
```

A new built-in is added in [packages/script-lang](../script-lang/README.md#adding-a-built-in).
