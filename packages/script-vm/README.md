# script-vm: the generator language's interpreter

The interpreter is `no_std`, with no allocation, no `u128` and no unsafe code.

- `ScriptVm::load` verifies a bytecode file. It refuses any other bytes and does not panic.
- `describe` checks a file and gives its params and which inputs it reads, without a run.
- `run` makes the step mask of one pass. `start` and `step` do the same in parts, with a given number of budget units each.
  The result does not depend on the size of the parts.
- A run has a budget of loop turns and calls, a maximum call depth and fixed memory.
- A refused load or a failed run changes nothing.
- Each run starts with clear registers and list memory, so the result depends only on the script and its inputs, also for a hand-made file.

[packages/script-lang](../script-lang/README.md) writes the files. It also generates `src/isa.rs` and `src/error.rs` from its `decl/`.
On the device, mantra uses it through the Rust crate `modules/tool/digikit/mantra/script_vm`, joined into the module's ColdFire object.

`wasm/` is the thin crate `script-vm-wasm` for `wasm32-unknown-unknown`. Its JavaScript side is
`packages/script-lang/src/script-vm.ts`.

## The contract

`tests/script-vm.contract.test.json` is the table of cases for each build: script, params, length, trigs and previous pass, and the
expected steps, checksum or error. The scripts are `tests/cases/*.gen`. `tests/cases/*.asm` are instructions of one function, for files
that the compiler never writes. `node packages/script-lang/scripts/generate.ts` writes their bytes to `tests/script-vm.bytecode.json`,
and `check-generated` fails when they are stale. So the run also checks the TypeScript writer against the Rust reader.

The runners are `tests/conformance.rs` (host) and `packages/script-lang/tests/script-vm.wasm.test.ts` (wasm). The device runner comes with
step 3 of the plan.

## Tests

```sh
node tools/nx/rust-env.mjs -- cargo test -p script-vm        # unit tests and the host runner of the contract
pnpm nx:pilot run @digi/script-lang:test-host-integration    # the wasm runner
pnpm nx:pilot run script-vm-wasm:wasm                        # expected: dist/script-vm-wasm/wasm32-unknown-unknown/release/script_vm_wasm.wasm
```

To add a built-in, see [packages/script-lang](../script-lang/README.md#add-a-built-in).
