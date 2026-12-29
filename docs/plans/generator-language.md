# Generator language: our own small language for mantra generators

Status (2026-12-29): the route is decided by Em (2026-12-22 and 2026-12-23); nothing is built. Each step starts with a design that Em agrees to. Evidence: findings [246](../findings/246-berry-spike.md) (Berry) and [247](../findings/247-gen-lang-spike.md) (our own language). Both are emulator spikes; the spike code is not merged and stays out of the tree. This plan supersedes the nanoexpr direction of [sequencer change](sequencer-change.md) 12.6. Marks as in the findings: **[D]** measured once, **[O]** open.

## 1. Goal and decisions

**Goal.** A user writes a generator in the workbench, sees it play in a preview, sends it to the device, and mantra runs it per track. The built-in generators (spiral, gravity) are in C today; they become scripts too once scripts are fast enough (step 5), so that there is one way to make a generator. Issue #1266 asks for the next kinds of generator: lanes with their own length and direction, probability-based generation, and freeze. A fixed C table cannot grow at that rate; a language can.

**Decided (Em, 2026-12-22/23).**

- Users write generators in **our own small language**. The workbench compiles it ahead to **our own compact bytecode**. The device only runs bytecode: no parser, no source text, and no name looked up at run time.
- Rejected, with the reason:
  - **TOML or a line-based shell around formulas:** no state across passes, no helper functions, grows into a worse language.
  - **WebAssembly as the target:** a large machine for a small job; it needs a runtime, validation and memory management on the device.
  - **Berry:** too slow by design. Names are looked up at run time: about 144 to 240 guest instructions per VM instruction, 65 to 106 KB of code, 25 KB of heap, a libc we supply, and a bytecode that is tied to the VM's built-in set and not verified (finding 246) **[D]**.
  - **CEL, Rhai, Lua, QuickJS:** too big, or they allocate.
  - **nanoexpr alone:** small, but one expression per step has no state across passes (the old 12.6 direction).
- **Requirements (Em).** Higher level than C. A restricted dialect. Easy to understand. Expressions, conditions, variables. Reusable built-ins such as `tempo`. An editor on mantra's workbench page with auto-complete, syntax check and lint. Small and extensible: lanes, Oxi-like modes and OP-XY-like per-step components later, under our own names, not those products' names.
- **Performance.** About 45 guest instructions per bytecode op, untuned **[D]** (finding 247): 5 to 7 times fewer guest instructions than Berry's best configuration, 2 KB of interpreter code, 8.5 KB of RAM. 16 tracks x 128 steps in one UI pass would still cost 33 to 67 ms on average and 85 to 170 ms when all of them start fresh **[estimate]**; one track costs 2 to 4 ms on average and 5 to 11 ms on a fresh pass **[estimate]**. These figures are with interrupts masked; in the emulator the DSP link handler makes them 1.5 to 2 times longer. That is acceptable because mantra computes **one track's next pass ahead, one track per UI pass**: a generator needs only the previous pass, so there is time. We tune the interpreter if needed (step 6). A hardware timing check is a named step (step 3).

**Why this route, in one line.** Compile-time slots remove the run-time lookups that dominated Berry; we pay for it by owning a language for good (section 5).

## 2. The language

### 2.1 What a generator looks like

The spike's generator "wander" (seeded density, drift, beat accents, gap closing), shortened. It is the spike's `mantra.gen`; `ctx` is the context the device passes in.

```text
param density 1..16 = 6;
param drift 0..4 = 1;
param accent 0..100 = 60;
param loop 0..16 = 4;

fn weight(step: int, accent: int) -> int {
  if step % 8 == 0 { return 100 + accent; }
  if step % 4 == 0 { return 100 + accent / 2; }
  return 100;
}

fn generate(ctx: ctx) -> bools {
  let n = ctx.length;
  let phase = loop > 0 ? ctx.pass % loop : ctx.pass;
  let rng = ctx.random(phase);
  let play = phase == 0 ? ctx.none() : ctx.previous;
  if phase == 0 {
    for k in 0..density { add_one(play, rng, n, accent); }
  } else {
    for k in 0..drift { remove_one(play, rng, n); add_one(play, rng, n, accent); }
  }
  return play;
}
```

`param` lines become the controls (the same idea as 12.9's `[[param]]`: name, range, default). `generate` is the standard entry. `ctx.previous` is the list the last pass returned: the only state across passes. `PreviousPass` owns it (section 3).

### 2.2 Grammar (starting spec)

The spike's 64-line Ohm grammar (`gen.ohm`) is the first spec; it moves into the compiler package unchanged, and the language is whatever that file and the checker accept.

- Items: `param NAME MIN..MAX = DEFAULT;` and `fn NAME(a: T, ...) -> T { ... }`.
- Statements: `let`, assignment (`=`, `+=`, `-=`, `*=`), list element assignment, `if`/`else`, `for i in a..b` (half-open, counter read-only), `return`, a call as a statement.
- Expressions: integers, `true`, `false`, `+ - * / %`, comparisons, `&& || !`, unary `-`, `c ? a : b`, calls, `list[i]`, `obj.field`, `obj.method(args)`. Comments `//`.
- Types, written on arguments and results: `int`, `bool`, `bools`, `ints` (fixed-capacity lists, at most 128), `rng`, `ctx`.
- Names resolve at compile time: locals and loop counters to registers, params to indexes, functions to numbers, built-ins to instructions. No name exists at run time.
- The checker reports at `line:col`: unknown name, wrong argument count, a list used as a number, a loop counter assigned, a missing return, duplicates, a reversed `param` range, no `generate`.

### 2.3 Built-ins: one declaration file

**One declaration file** lists every built-in: its name, owner type (`ctx`, `rng`, `ints`, or free), argument and result types, a one-line help text, the instruction it compiles to, and its cost class. Recommendation: `modules/tool/digikit/mantra/language/builtins.toml`, with a small generator (patchkit style, as for `generator.toml`) that writes from it:

- a TypeScript table for the checker, the code generator, auto-complete and hover help;
- the opcode constants and the dispatch table for the Rust interpreter (no hand-copied numbers; the spike's `gen-opcodes` did this for opcodes already).

The device reads only the generated opcode constants, never the file. Why mantra's folder and not `sdk/decl`: the context (`ctx.length`, `ctx.pass`, `tempo`) is mantra's. Generalise at the second user (a lane or a second host module): then the file moves to `sdk/decl/language.toml`, one loader per language, as the module contract does. Why one file: the checker, the editor and the interpreter must agree, and a table in three places would drift (principles: one implementation per format and rule).

First built-ins (spike): `ctx.length`, `ctx.pass`, `ctx.previous`, `ctx.random(seed)`, `ctx.none()`, `rng.int(n)`, `list.len()`, `ints(cap)`, `ints.push(x)`. Added early: `min`, `max`, `abs`, `tempo`, list copy, `ctx.track`.

### 2.4 What is out

- Unbounded loops. The spike had `while` only to prove the budget; **[O]** whether the product keeps it. Recommendation: drop `while`; `for` over a bounded range covers the use.
- Strings, floats, dynamic allocation, recursion beyond the call-depth limit, anything that reaches outside the context (no device calls, no clock, no I/O).
- Closures, objects defined by the user, imports.

## 3. Owners and where the code lives

One file per concept. State private, verbs as methods. Runtime failure leaves the previous pass in force.

| Owner | Where | State | Verbs |
| --- | --- | --- | --- |
| `Grammar` | `packages/gen-lang/src/gen.ohm` | none (the spec) | read by `Parser` |
| `Parser` | `parser.ts` (TypeScript, Ohm) | none | `parse(text)`: tree with source spans, or short errors in our words |
| `Checker` | `checker.ts` | symbol table per run | `check(tree, builtins)`: resolves names to slots; errors and lint warnings at `line:col` |
| `Builtins` | generated `builtins.ts` from `builtins.toml` | none | `lookup(name)`, `complete(prefix, type)`, `help(name)` |
| `CodeGen` | `codegen.ts` | one function's registers | `emit(checked)`: bytes |
| `Bytecode` (the format) | writer `format.ts` (TypeScript), reader `program.rs` (Rust) | none | `write`, `read`, `verify`; one format, one version byte |
| `Program` (verifier) | `program.rs` on the device | the loaded, verified program | `load(bytes)`: refuses bad bytecode (registers, constants, indexes, jumps inside the function, conditional jumps forward only, no running off a function's end); `entry()` |
| `Interpreter` | `vm.rs` (`no_std`, no `alloc`) | fixed register stack, list arena, call stack, budget counter | `run(program, ctx)`: result or a refusal (budget, depth, arena) |
| `PreviousPass` | `mantra` (C), one per driven track | the lists of the pass in force and of the next pass | `of(pass)`, `commit(pass, list)`, `clear()` |
| `PassScheduler` | `mantra` (C) | which track is next, per track which pass is ready | `on_ui_pass()`: runs one track's next pass; `ready(track)` |
| `ScriptStore` | `mantra` (C) | the loaded scripts by hash | `find(hash)`, `load(blob)`, `remove(hash)` |
| `Editor` | `modules/tool/digikit/mantra/workbench/` (TypeScript) | the text, the last check result | `edit`, `compile`, `send`, `preview` |

**Format: one implementation.** The format is read in Rust on the device and written in TypeScript in the workbench. A test pair holds them equal: the TypeScript writer's output is the Rust reader's fixture (the opcode and header table is written once and generated for both sides, as the spike's `gen-opcodes` did). Header: magic, a **version byte**, counts, entry; the spike's file is 16-byte header, function table, params, constants, code, then parameter names for the workbench (598 bytes for "wander") **[D]**. The device **verifier** is mandatory: a bytecode with out-of-range operands never runs. Berry had none (finding 246).

**Interpreter and how it gets into mantra.** The interpreter is `no_std` Rust, no allocation: fixed register stack, list arena (1024 words), call-depth limit (32), and one **budget unit per backward jump, loop turn and call**, so a runaway needs no per-instruction counter **[D]**. **[O]** The spike did not link the Rust interpreter into a C content module. A Rust crate must be the only source of its own `[[object]]` (finding 26), but a module may list several objects, as the machines service does; whether C in one object can call Rust in another is not tried. The spike ran a C port, equal to the Rust to the instruction. Options:

1. A Rust object linked into mantra's C module, with C glue. Needs the Rust-on-ColdFire path for a content module to work: a named step (1a), small if the existing path suffices.
2. A pure-Rust service (`.dks`) hosting the interpreter, called from mantra through an SDK function. Fits "platform logic in Rust"; larger, and a service is a public contract.
3. Keep the C port, generated or checked against the Rust. Two implementations: only as a fallback, and only with a test that holds them equal.

Recommendation: try 1 first (a day, step 1a); fall back to 2. Not 3.

**State across passes.** A built-in C generator stays a pure function of its values, the pass, the length and the track. A script also reads `ctx.previous`, so its rules are fixed here:

- `run(program, ctx)` is pure: the previous list is an input. `PreviousPass` changes only in `commit`, after the sequencer took the mask, so a refused or repeated run changes nothing.
- Pass 0 (each start of the transport) and the first pass after a claim or a change of script start from an empty list.
- A changed setting computes the next pass again from the list of the pass in force, so both lists are kept.
- A pass that was heard but never computed is skipped: the next one starts from the last committed list.
- `Preview` runs on a copy and commits nothing.

**Scheduler.** This changes today's flow. Now `mantra_on_pass` computes a track's next mask at once on its pass event, and `mantra_sync` computes pass 0 and changed settings for all tracks in one UI pass. For scripts, both only mark the track as due; `PassScheduler` runs one due track per UI pass and publishes the mask with `dk_sequencer_shape_mask`. The built-in C generators keep the direct path, as they are cheap. A late track keeps its previous mask. `Preview` answers up to 32 passes in one query today; for a script that would hold the UI task for 64 ms or more, so it answers a few passes per query.

**Parameters of a script.** A script's `param` lines take the same limits as a `generator.toml`: at most four, with the same name and label lengths, checked by the compiler. The bytecode file carries their names, ranges and defaults as data for the device page and `GetGenerator`; no name is looked up while a script runs. Their values go into the track's 128-byte setting like those of a built-in generator, by the hash of the name.

**Storage.** Mantra's per-track settings are capped at 128 bytes (one key `t<N>`); a program is 0.6 KB or more, so it needs another place. Options:

1. **A file per script on the card**, in mantra's own folder `data/digikit/mantra/` (`dk_data_path`, [module authoring](../MODULE-AUTHORING.md) 5.9), written by the workbench; the track's setting holds the script's hash (4 bytes, like a generator name hash today). It survives a restart and a project change. **[O]** `dk_files_read` works only in `init`, so a script sent while mantra runs needs a second route: a query that carries the bytes to `ScriptStore`, with the file read at the next start. Step 1b settles this.
2. A record in a module-owned store (settings key per script). Limited by key size; fragmenting.
3. Inside the module image. Needs a rebuild per change: defeats the point.
4. In the project. The firmware owns it; no.

**Recommendation: 1.** A missing or damaged script file falls back to "generator off" for the track, with a log line, never a crash. The workbench always holds the source text (next to the project on the host), because the card holds only bytecode.

**Editor and preview.** CodeMirror 6, with a Lezer grammar for highlighting (the spike notes this is needed whichever parser compiles). Auto-complete comes from `Builtins` and the file's own names; errors come from `Checker`; lint warnings (unused param, unreachable code, a loop that cannot reach a trig) from the same checker. The preview runs **the same bytecode** through the same interpreter built for the browser (the same Rust crate to wasm), so there is one implementation. This is new: today the device computes the preview, and the page's own preview without a device uses made-up masks (`workbench/preview.ts`). [Sequencer change](sequencer-change.md) 12.8a already leaves a preview without a device to user generators. The grid and the next passes are mantra's existing page (12.4).

## 4. Steps

Each step lists payoff, confidence, size (agent time) and its tests by level: unit first, integration at seams, device last. Device runs are batched, named change to test; in step 1 one by-eye proof in the emulator, then none until step 3.

1. **Prove the two untried parts** with the spike's interpreter and one fixed script. 1a: the Rust interpreter linked into mantra (section 3). 1b: a new script sent while mantra runs (section 3, Storage). Payoff: either answer can change the owners and the format, so it comes before the clean version. Confidence: medium. Size: one to two days. The code is thrown away; the result is a finding. Proof: the script's masks on DT2 in the emulator equal finding 247's, and a second script takes effect with no restart.
2. **Compiler, bytecode format and interpreter on the host, with parity tests.** Package `packages/gen-lang` (TypeScript) and a Rust crate for the interpreter and verifier. Port the spike's grammar and checker with our own short error messages; write `builtins.toml` and its generator; version byte. Payoff: the whole language provable without a device. Confidence: high (the spike did it in a day; this is the clean version). Size: 3 to 4 days. Tests: unit (parser, checker errors, codegen, format round trip, verifier refuses damaged bytes without a panic, budget and depth stops); **parity**: the spike's "wander" script gives the checksums of finding 247 for lengths 16, 64 and 128 (it uses `ctx.previous`), and spiral and gravity written in the language give the masks of their C versions; Rust reader against the TypeScript writer's fixtures. No device. `ctx.trigs`, the track's programmed trigs, joins the first built-ins.
3. **Interpreter in mantra, with scheduler and storage; `play` only** (a generator returns the steps to play; no lanes). 3a: `PassScheduler`, `PreviousPass`, `ScriptStore`, the card file and the hash in the track setting, transfer from the workbench, and the track's trigs as an input: a track is due again when they change. 3b: **"wander", the first script we ship** (probability, the first piece of #1266): it picks which programmed trigs play, with the parameters Hits (exactly how many a pass), Change (how much of the choice moves each pass), Loop (off, or the sequence repeats every 2, 4, 8 or 16 passes) and Variation (which random sequence). 3c: **hardware timing check** on a real Digitakt II: guest cost per pass with interrupts unmasked, one track per UI pass, 16 tracks x 128 steps, against the UI task budget; also the emulator figure for the record. Payoff: scripts play, and better probability than stock is on the device. Confidence: medium (the timing is an estimate). **[O]** The first pass after a pattern change may still use the old pattern's trigs; check early. Size: 3 to 5 days plus one hardware session. Tests: unit (scheduler cursor, a late track keeps its mask, a damaged script file means off); integration (assembly tier: the module loads a script and publishes masks equal to step 2's); device: mantra test on DT2, DN2 and Syntakt with a compiled script, one batched run, then Em's hardware check.
4. **Workbench editor and preview.** CodeMirror 6, Lezer grammar, completion, errors and lint from the compiler package, send to the device, preview running the same bytecode through the wasm interpreter. Payoff: the user-facing feature. Confidence: high. Size: 3 to 4 days. Tests: unit (completion from the table, error positions, the app takes fakes per AGENTS.md); integration (preview masks equal the interpreter's for the fixtures). The editor itself by eye in the workbench; no device.
5. **Spiral and gravity as scripts.** The scripts give the C versions' masks (step 2 proves it on the host); when their timing on hardware is good enough, the C generators and their build path go. Until then they stay. Payoff: one way to make a generator. Confidence: medium (depends on 3c). Size: one to two days. Tests: the parity tests of step 2; a stored track setting with spiral or gravity keeps its values.
6. **Interpreter tuning** (target 20 to 30 guest instructions per op, from 45). Known cuts (finding 247 section 4): fused compare-and-jump, frequency-ordered dispatch, a dispatch table built in RAM at init, dropping the handle checks for verified code. Payoff: more tracks or longer scripts per UI pass; only worth it if step 3c shows the budget is tight. Confidence: medium. Size: 2 to 3 days. Tests: the parity tests do not move; the proof is guest instruction counts per op on the emulator (ceiling first, then one paired A/B), then the hardware timing again. Skip if 3c shows room.
7. **Lanes and per-step rules** (#1266: lanes with their own length and direction, freeze; per-step components later). A generator returns lanes (trig, note, velocity, probability) instead of one `bools`; each lane has its own length and direction. These need the sequencer's edits milestone (M2, [sequencer change](sequencer-change.md) section 9, steps 7 and 8): link, do not re-plan it. Freeze already exists for rests (12.10). Language side: new result types and built-ins in `builtins.toml`, a version bump of the format. Confidence: low until M2. Size: not estimated here.

Order: 1 first; 2 after it; 3 after 2; 4 after 2 (it can start beside 3); 5 after 3c; 6 only if 3c or 5 shows the need, and then before 5 ends; 7 after M2 and step 4.

**Decided (Em, 2026-12-29):** no new generator in C. A C probability generator would have been playable sooner, but it would be replaced by a script.

## 5. Risks and open questions for Em

- **We own a language for good** (grammar, checker, editor, docs, a format with versions). Mitigation: a small restricted dialect, one grammar file, the same compiler for the editor and the device. Is that acceptable?
- **Ohm's syntax errors are noisy** (it lists every expected token). We write one short message per rule; a Chevrotain parser with recovery is the fallback (not tried).
- **Bytecode compatibility across versions:** a version byte, a verifier that refuses what it does not know, and the workbench recompiles from source after an update. Is "refuse and show off" right, or must old bytecode keep running?
- **The budget per UI pass on real hardware** is an estimate (176 or 88 M instructions/s, not measured). Step 3c settles it; steps 5 and 6 depend on it.
- **Where the built-in table lives:** mantra's folder now, `sdk/decl` at the second user (recommendation in 2.3). Is that the right moment?
- **Rust object into a C content module** is open (1a); the fallback is a service.
- **Sharing user generators** (export and import of a source file, a gallery) is later; the source text plus a version line is enough to start.
- **`while` in the language**: recommendation is no (2.4).
