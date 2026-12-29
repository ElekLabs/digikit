# 247: Our own generator language, compiled in the workbench, run by a small interpreter on the device (spike)

Spike, about a day, measured in the **emulator** (DT2 1.17, DSP `link`), not on hardware. Counterpart of finding 246 (Berry). Marks: [D] measured once, [O] open.
Code: `packages/gen-lang-spike` (TypeScript compiler), `packages/gen-vm-spike` (Rust interpreter, host), `tests/fixtures/modules/gen-lang-spike` (C port of the interpreter, device), all in the spike lane `gen-lang-spike` (branch not merged; the spike code is not in this repository). The plan [generator language](../plans/generator-language.md) carries this note. The Reproduce section names paths in that lane.

## Result

The reference generator (the Berry script's logic, adapted to our syntax) compiles to 598 bytes of bytecode. Three independent interpreters (TypeScript oracle, Rust crate, C port on the ColdFire) give the Berry spike's patterns for all 8 passes at length 16 and equal checksums for 16, 64 and 128 [D]. The device costs **45 guest instructions per bytecode instruction**, **5 to 7.4 times fewer guest instructions per 20 passes** than Berry's best configuration, with 8.5 KB of RAM and 2 KB of interpreter code. A runaway loop and runaway recursion are stopped and the module goes on [D]. It is still about 10 times over a few-millisecond budget at 16 tracks x 128 steps (section 5).

## 1. Parser library [D]

| | Ohm (ohm-js 17.5.0) | Chevrotain 13.6.0 |
| --- | --- | --- |
| licence | MIT | Apache-2.0 |
| grammar | separate `.ohm` file (64 lines here), the readable spec | TypeScript code (builder calls) |
| errors | position of the rightmost failure, plus the expected tokens (no recovery) | positions per token, built-in error recovery and partial trees |
| editor fit | whole-text re-parse, no incremental or recovery | recovery, token stream; CodeMirror 6 needs its own Lezer grammar either way |
| size (npm unpacked) | 2.1 MB (maps, typings, extras) | 1.2 MB |

Only Ohm was installed and used; Chevrotain's row is from the registry metadata and its documentation [O: not tried]. **Chosen: Ohm**, because the grammar is a file that is the language's specification, and semantic actions build the tree with source spans in about 170 lines. Its syntax errors list every expected token and are noisy (`a letter, "false", "true", a digit, "(", "-", or "!"`); a product wants a short message per rule, or Chevrotain's recovery for an editor [O]. The editor would more likely use a Lezer grammar for highlighting and keep this parser for compiling [O].

## 2. The language [D]

Grammar summary (`src/gen.ohm`): `param NAME MIN..MAX = DEFAULT;` (read as a global int by name), `fn NAME(a: T, ...) -> T { ... }`, `let x = e;`, `x = e;`, `x += e;` (also `-=`, `*=`), `list[i] = e;`, `if e { } else { }`, `for i in a..b { }` (half-open, counter read-only), `while e { }`, `return e;`, calls as statements. Expressions: integer literals, `true`, `false`, `+ - * / %`, `== != < <= > >=`, `&& || !`, unary `-`, `c ? a : b`, calls, `list[i]`, `obj.field`, `obj.method(args)`. Types are written on arguments and returns: `int`, `bool`, `bools`, `ints` (fixed-capacity lists, at most 128), `rng`, `ctx`. Comments `//`.
Built-ins live in one table (`src/builtins.ts`): `ctx.length`, `ctx.pass`, `ctx.previous` (the list the last pass returned), `ctx.random(seed)`, `ctx.none()`, `rng.int(n)`, `list.len()`, `ints(cap)`, `ints.push(x)`. The checker reads it and the compiler emits each entry's own instruction.
Names resolve at compile time: locals and loop counters to registers, params to indexes, functions to numbers, built-ins to instructions. No name exists at run time.
Checker errors at `line:col` (tested): unknown name, wrong argument count, list used as a number or a condition, bool or int stored in the wrong list, assigning a loop counter, missing return on a path, duplicates, `param` range turned around, no `generate`.
`while` is in the spike only to prove the budget; whether the product language has it is open [O].

## 3. Bytecode [D]

A register machine, one 32-bit word per instruction (`op:8 a:8 b:8 c:8`, or a 16-bit or 24-bit signed field), values are 32-bit ints, bools are 0 and 1, a list is an arena index. 47 instructions, written once in `src/opcodes.ts`; `scripts/gen-opcodes.ts` writes the constants of the Rust and C interpreters. Immediate forms of arithmetic and comparison (`ADDI`, `MODI`, `EQI`, ...), a counted `for` is `FORCHK` once and `FORNEXT` per turn, calls pass arguments in place in a register window. File (all big-endian, sections 4-aligned): 16-byte header (magic `GL`, version 1, counts, entry), function table (code offset, parameter count, register count), params (min, max, default, i16), constants (i32), code, then parameter names for the workbench. The mantra generator: 5 functions, 598 bytes in all, 134 code words (Berry: 2644 bytes).
Budget: one unit per backward jump, loop turn and call, so a runaway needs no per-instruction counter. Safety: the Rust loader verifies every instruction (registers in range, constants, function and param indexes, jumps inside their function, conditional jumps forward only so only charged edges go back, no running off a function's end); a damaged-bytes test runs without panic. The C port has no verifier (trusts the file) [O: port or share it].

## 4. Device numbers (DT2 1.17, link, interrupts masked, same method as finding 246 section 6) [D]

Guest instructions between two writes of a marker word (`DIGI_WRITE_WATCH`, event `ic`), 20 passes per length, median of 2 groups (identical to one instruction). Bytecode instruction counts are from the Rust host (and the C port built for the host, equal).

| | len 16 | len 64 | len 128 |
| --- | --- | --- | --- |
| bytecode insns / 20 passes (Berry VM insns) | 18,245 (31,285) | 74,010 (119,715) | 163,425 (257,350) |
| **guest insns / 20 passes, ours** | **0.830 M** | **3.350 M** | **7.382 M** |
| Berry F (best) | 6.11 M | 18.46 M | 37.04 M |
| ratio Berry / ours | 7.4 | 5.5 | 5.0 |
| guest per bytecode insn, ours (Berry) | 45.5 (195) | 45.3 (154) | 45.2 (144) |
| pass 0 (fresh), drift pass mean, ours | 106 k, 38 k | 400 k, 155 k | 934 k, 339 k |

Checksums of pass 19 equal on host and device (0xa2371, 0x49ed0a, 0x9a56b9). Arena peak 149 / 197 / 261 words of 1024 (list arena), register stack 20 of 512 words.
The 45 per bytecode instruction is the compare-tree dispatch (`-fno-jump-tables` is required: a table in `.text` reads as code to the packer), the fetch and field decode, and 8 to 12 for the handle check on `IDX`/`SETIDX`. Not profiled further [O]; known cuts: fused compare-and-jump (the script's `if` is two instructions), frequency-ordered dispatch, a dispatch table built in RAM at init, dropping the handle validation for verified code.

## 5. Estimate: 16 tracks x 128 steps in one UI pass [estimate, O]

Clock as in finding 246 (264 MHz core, 88 to 176 M instructions/s, not measured on hardware).

| 16 tracks, 128 steps | guest insns | time at 176 / 88 M/s | Berry (finding 246) |
| --- | --- | --- | --- |
| fresh pass (934 k each) | 14.9 M | 85 to 170 ms | 0.35 to 0.70 s |
| drift pass (339 k each) | 5.4 M | 31 to 62 ms | 0.11 to 0.22 s |
| average over the 4-pass loop (369 k each) | 5.9 M | 33 to 67 ms | 0.17 to 0.34 s |

A few milliseconds is 0.3 to 0.5 M instructions: the generator as written is 10 to 30 times over. Unmasked the DSP-link handler adds 1.5 to 2 times in the emulator. The script runs about 64 bytecode instructions per step (163,425 over 20 passes of 128 steps); the fix is the same as for Berry (natives for the per-step work, or run off the UI pass), but the interpreter is cheap enough that script logic of a few thousand bytecode instructions per track fits.

## 6. Runaways [D]

`while true { n += 1; }`: stopped by the budget (20,000 units on the device; 100,000 on the host: 400,005 instructions), result -2, nothing allocated. Unbounded recursion: stopped at 32 calls deep (or stack words), result -5 after 66 instructions. After both, a fresh load of the generator gave the pass-3 checksum of the first run. Budget cost: one compare per back-edge and call, not measured separately.

## 7. Size [D]

Workbench side (TypeScript, lines): grammar 64, parser 169, AST and errors 70, checker 284, code generator 365, format and disassembler 79, built-ins and opcode tables 99, entry 18: about 1150 lines; tests 217 (plus the 106-line oracle). Device side: Rust interpreter 483 lines (`program.rs` verifier 153, `vm.rs` 318); C port 264 lines (+28 header, +119 test module). Device image (ColdFire, `-Os`, C port): interpreter text about 2.0 KB, module glue 1.0 KB, bytecode 598 B, strings 221 B, bss 8.6 KB (arena 4 KB, register stack 3 KB, call stack 256, program copy 1 KB). Berry: 65 to 90 KB of code, 25 KB of heap. The Rust crate was not built for the ColdFire: a Rust object must be the only source of its `[[object]]` (finding 26) and the module needs C glue, so the device runs the C port, written from the Rust and equal to it to the instruction (counts, checksums, peaks) [D].

## 8. What a product still needs [O]

- Editor: CodeMirror 6 with a Lezer grammar, positioned errors from the checker (exist), completion from the built-in table.
- Storage: the compiled file is 0.6 KB here; mantra's settings are 128 bytes, so a program needs its own record or a module-held store, and a rule for how a script reaches the device.
- Language: lanes (probability, p-lock, note values), `min`/`max`/`abs`, shorter syntax errors, list copy, whether `while` stays.
- Sequencer edits: how `ctx.previous` relates to what the user edited by hand, and writing results back.
- Interpreter: verifier in the C or Rust-on-device build, Rust on the ColdFire (needs a pure-Rust service), faster dispatch (section 4), an own stack, DN2 (not run), hardware timing.
- Tests: the unit tests here are at spike level; Rust and C are held equal by counts, not by a test.

## Verdict

Maybe-to-yes for this route as the engine for per-step generator logic: compile-time slots removed the lookup cost that dominated Berry (45 versus 144 to 195 guest instructions per instruction, and 40 % fewer instructions per program), at 1/30 of the code size, with the safety properties (verifier, budget, fixed memory) designed in. Biggest remaining risk: we own a language (grammar, checker, tooling, editor) for good, and per-step cost at 16 x 128 is still 10 to 30 times over a few-millisecond budget unless hot work moves to natives or off the UI pass.

## Reproduce (in the spike lane)

```text
cd packages/gen-lang-spike && pnpm exec vitest run --root .
node --experimental-strip-types scripts/compile.ts scripts/mantra.gen OUT.glb --asm
node --experimental-strip-types scripts/gen-opcodes.ts ../gen-vm-spike/src/ops.rs OPS.h
cd ../gen-vm-spike && cargo test && cargo run --release --example measure tests/fixtures/mantra.glb
mise run module:build -- tests/fixtures/modules/gen-lang-spike
DIGI_WRITE_WATCH=ADDR+4 DIGI_WRITE_WATCH_OUT=F.jsonl mise run dk:dev -- digikit/debug,test/gen-lang-spike --device dt2 --boot --keys 'wait:8000'   # ADDR from the log line "spike mark at"
```
