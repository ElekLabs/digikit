# Generator language: our own small language for mantra generators

Status (2026-12-29): the route is decided by Em (2026-12-22 and 2026-12-23). Step 1 is proven by a spike ([248](../findings/248-script-vm-in-mantra.md), code not merged); step 2 is built on the host (`packages/script-lang`, `packages/script-vm`); step 3 is built in a smaller form (Em, 2026-12-29): mantra runs the bundled script "wander" ([249](../findings/249-wander-in-mantra.md)). Step 4 part B is in progress: mantra reads saved scripts from the card (the device side); the page that saves and sends them is open. The hardware timing check is open. Each step starts with a design that Em agrees to. Evidence: findings [246](../findings/246-berry-spike.md) (Berry) and [247](../findings/247-gen-lang-spike.md) (our own language), both emulator spikes whose code is not merged. This plan supersedes the nanoexpr direction of [sequencer change](sequencer-change.md) 12.6. Marks as in the findings: **[D]** measured once, **[O]** open.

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
- **Performance.** About 45 guest instructions per bytecode op, untuned **[D]** (finding 247): 5 to 7 times fewer guest instructions than Berry's best configuration, 2 KB of interpreter code, 8.5 KB of RAM. 16 tracks x 128 steps in one UI pass would still cost 33 to 67 ms on average and 85 to 170 ms when all of them start fresh **[estimate]**; one track costs 2 to 4 ms on average and 5 to 11 ms on a fresh pass **[estimate]**. These figures are with interrupts masked; in the emulator the DSP link handler makes them 1.5 to 2 times longer. That is acceptable because mantra computes **one track's next pass ahead, one track at a time on a background task** (changed by Em, 2026-12-29: not in the UI task): a generator needs only the previous pass, so there is time. We tune the interpreter if needed (step 6). A hardware timing check is a named step (step 3).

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
  let play = phase == 0 ? ctx.none() : ctx.previous.copy();
  if phase == 0 {
    for k in 0..density { add_one(play, rng, n, accent); }
  } else {
    for k in 0..drift { remove_one(play, rng, n); add_one(play, rng, n, accent); }
  }
  return play;
}
```

`param` lines become the controls (the same idea as 12.9's `[[param]]`: name, range, default). `generate` is the standard entry. `ctx.previous` is the list the last pass returned: the only state across passes. `PreviousPass` owns it (section 3).

### 2.2 Language rules (as built in step 2)

The grammar (`packages/script-lang/src/grammar.ohm`) and the checker are the language.

- Items: `param NAME MIN..MAX = DEFAULT;` and `fn NAME(a: T, ...) -> T { ... }`. The entry is `fn generate(ctx: ctx) -> bools`.
- Statements: `let`, assignment (`=`, `+=`, `-=`, `*=`), list element assignment, `if`/`else`, `for i in a..b` (half-open, counter read-only), `return`, a call as a statement. **No `while`** (the word is reserved, so it fails where it stands).
- Expressions: integers, `true`, `false`, `+ - * / %`, comparisons, `&& || !`, unary `-`, `c ? a : b`, calls, `list[i]`, `obj.field`, `obj.method(args)`, list literals `[0, 8, 4, 12]` and `[true, false]` (an `ints` or a `bools` of 1 to 128 elements of one type, each any expression of it; a literal is full, and an empty list stays `ints(n)` or `ctx.none()`). Comments `//`. 32-bit signed integers that wrap. No quoted text.
- Types: `int`, `bool`, `bools`, `ints` (at most 128), `rng`, `ctx`.
- **No recursion**, direct or through others.
- **Every `for` has a known maximum**, from the ranges of both bounds: a number, a param, `ctx.length` (1 to 128), a `len()` (0 to 128), `rng.int(n)`, a `let` that is never assigned again, a loop counter, `min`, `max`, `abs` and `+ - * / %` of these. A function argument has the range of everything its callers pass. `ctx.pass`, `ctx.track`, a list element and a function result have no upper bound: bound them with `min(x, N)`. The error says how to bound it.
- At most four `param`s. A name has at most 24 bytes (the name and label limits of a `generator.toml`, read from patchkit; the language has no label of its own) and a bound at most 32767. Bounds are not negative.
- A run has limits: 20,000 loop turns and calls (a loop costs one for each turn after its first), calls 32 deep, 512 registers for the functions that call each other, and 1,024 words of lists (a list takes its capacity and 2, a random generator 1). A run that passes one has no result, and the pass in force stays. `compile` works out the worst case of each from the source (both sides of an `if`, every loop at its maximum). Calls too deep or too many registers are **errors**. Too many turns or list words are **warnings**, as the worst case may never happen; they name the shortest track on which it can.
- `ctx.previous` and `ctx.trigs` are **read-only**: they are the inputs of the run. `list.copy()` gives a list to change. A write is a compile error: direct, through a variable, through `?:`, through a function that returns the list, or through a function that writes to that argument. A variable counts as read-only if it is ever given such a list, wherever that is in its function. The interpreter refuses the write too, for a hand-made file.

### 2.3 Built-ins: the declaration files

`packages/script-lang/decl/builtins.toml` lists every built-in: name, owner type (`ctx`, `rng`, `bools`, `ints` or free), argument and result types, one line of help, and the instruction it compiles to. `decl/isa.toml` lists the instructions and limits. `scripts/generate.ts` writes the TypeScript tables and the Rust constants from them, and `check-generated` (part of `lint`) fails when one is stale. The files sit beside the compiler, not in mantra's folder as first planned: the interpreter and the tests use them and mantra does not yet. At a second host module, move them to `sdk/decl`.

Built-ins: `ctx.length`, `ctx.pass`, `ctx.track`, `ctx.previous` (what the last pass returned), `ctx.trigs` (the programmed trigs), `ctx.random(seed)`, `ctx.none()`, `rng.int(n)`, `list.len()`, `list.copy()`, `ints(cap)`, `ints.push(x)`, `min`, `max`, `abs`. Still to come: `tempo`.

### 2.4 What is out, and what may come

- Out: unbounded loops, recursion, strings, floats, dynamic allocation, anything that reaches outside the context (no device calls, no clock, no I/O), closures, user objects, imports.
- Later additions, not built: a rhythm notation such as `pattern("x(3,8)")` (it needs quoted text); a shift or unsigned division (spiral spells out the top 16 bits of a turn); a choice kind of `param` (gravity's map is a number from 0 to 2).

## 3. Owners and where the code lives

One file per concept. State private, verbs as methods. Runtime failure leaves the previous pass in force.

| Owner | Where | State | Verbs |
| --- | --- | --- | --- |
| Parser | `packages/script-lang/src/parser.ts` (Ohm, `grammar.ohm`) | none | `parse(text)`: tree with source spans, or one short error in our words |
| Checker | `src/checker/` | tables of one run | `check(tree)`: names to slots, types, recursion, writes to the inputs, loop maxima and list capacities; the first error with its place |
| Emitter and file writer | `src/emitter/`, `src/file-writer.ts` | one function's registers | checked tree to words; words to the file |
| Worst case | `src/worst-case.ts` | none | from the emitted words and the maxima: instructions, loop turns and calls, call depth, register words, list words |
| Run limits | `src/run-limits.ts` | none | which of them is an error, which a warning, and from which track length |
| Compiler entry | `src/compile.ts` | none | `compile(source)`: bytes, or diagnostics |
| `Program` (verifier) | `packages/script-vm/src/program.rs` | none | refuses a bad file (header, sizes, params, registers, constants, jumps forward only except `FORNEXT`, no running off a function's end) |
| `ScriptVm`, `Interpreter` | `packages/script-vm/src/` | the loaded script; the memory of a run | `load(bytes)`, `run(inputs)`; a refusal changes nothing |
| `PreviousPass` | `mantra` (C), one per driven track | the lists of the pass in force and of the next pass | `of(pass)`, `commit(pass, list)`, `clear()` |
| `PassScheduler` | `mantra` (C) | which track is next, per track which pass is ready | `on_ui_pass()`: runs one track's next pass; `ready(track)` |
| `script_store` | `mantra` (C) | the saved scripts, sorted by name | `keep`, `drop`, `at`, `clear` |
| `script_reader` | `mantra` (C) | the reading of the card folder | `request`, `step`, `revision` |
| `Editor` | `modules/tool/digikit/mantra/workbench/` (TypeScript) | the text, the last check result | `edit`, `compile`, `send`, `preview` |

**Format: one implementation.** The format is read in Rust and written in TypeScript. The seam contract `script-vm` (`packages/script-vm/tests/script-vm.contract.test.json`) holds them equal: the bytes of its cases are written by the emitter, checked for freshness, and run by the host and wasm builds; the device joins in step 3. The file is a 16-byte header (magic, a **version byte**, counts, entry), the function table, params, constants, code and the parameter names for the workbench; the spike's file of "wander" was 598 bytes **[D]**. The device **verifier** is mandatory: a bytecode with out-of-range operands never runs. Berry had none (finding 246).

**Interpreter and how it gets into mantra.** The interpreter is `no_std` Rust, no allocation: fixed register stack, list arena (1024 words), call-depth limit (32), and one **budget unit per backward jump, loop turn and call**, so a runaway needs no per-instruction counter **[D]**. The Rust crate is joined into mantra's one C object at build time, and the C calls it (proven in the emulator, finding 248; the packer takes no second object). That needs a change of about 50 lines in `packages/patchkit-build`, which comes with step 3 and its own test. If it had failed, a pure-Rust service was the fallback; a C port beside the Rust was ruled out as a second implementation.

**State across passes.** A built-in C generator stays a pure function of its values, the pass, the length and the track. A script also reads `ctx.previous`, so its rules are fixed here:

- `run(program, ctx)` is pure: the previous list is an input. `PreviousPass` changes only in `commit`, after the sequencer took the mask, so a refused or repeated run changes nothing.
- Pass 0 (each start of the transport) and the first pass after a claim or a change of script start from an empty list.
- A changed setting computes the next pass again from the list of the pass in force, so both lists are kept.
- A pass that was heard but never computed is skipped: the next one starts from the last committed list.
- `Preview` runs on a copy and commits nothing.

**Scheduler.** This changes today's flow. Now `mantra_on_pass` computes a track's next mask at once on its pass event, and `mantra_sync` computes pass 0 and changed settings for all tracks in one UI pass. For scripts, both only mark the track as due; `PassScheduler` runs one due track per UI pass and publishes the mask with `dk_sequencer_shape_mask`. The built-in C generators keep the direct path, as they are cheap. A late track keeps its previous mask. `Preview` answers up to 32 passes in one query today; for a script that would hold the UI task for 64 ms or more, so it answers a few passes per query.

**Parameters of a script.** A script's `param` lines take the same limits as a `generator.toml`: at most four, with the same name and label lengths, checked by the compiler. The bytecode file carries their names, ranges and defaults as data for the device page and `GetGenerator`; no name is looked up while a script runs. Their values go into the track's 128-byte setting like those of a built-in generator, by the hash of the name.

**Storage.** Mantra's per-track settings are capped at 128 bytes (one key `t<N>`); a program is 0.6 KB or more, so it needs another place. Options:

1. **A file per script on the card**, in mantra's own folder `data/digikit/mantra/` (`dk_data_path`, [module authoring](../MODULE-AUTHORING.md) 5.9), written by the workbench; the track's setting holds the script's hash (4 bytes, like a generator name hash today). It survives a restart and a project change. **[O]** `dk_files_read` works only in `init`, so a script sent while mantra runs needs a second route: a query that carries the bytes to `ScriptStore`, with the file read at the next start. Step 1b proved the query route (finding 248).
2. A record in a module-owned store (settings key per script). Limited by key size; fragmenting.
3. Inside the module image. Needs a rebuild per change: defeats the point.
4. In the project. The firmware owns it; no.

**Recommendation: 1.** A missing or damaged script file falls back to "generator off" for the track, with a log line, never a crash. The workbench always holds the source text (next to the project on the host), because the card holds only bytecode.

**Editor and preview.** CodeMirror 6, with a stream tokenizer over the word lists for highlighting. Auto-complete comes from `Builtins` and the file's own names; errors come from `Checker`; lint warnings (unused param, unreachable code, a loop that cannot reach a trig) from the same checker. The preview runs **the same bytecode** through the same interpreter built for the browser (the same Rust crate to wasm), so there is one implementation. This is new: today the device computes the preview, and the page's own preview without a device uses made-up masks (`workbench/preview.ts`). [Sequencer change](sequencer-change.md) 12.8a already leaves a preview without a device to user generators. The grid and the next passes are mantra's existing page (12.4).

## 4. Steps

Each step lists payoff, confidence, size (agent time) and its tests by level: unit first, integration at seams, device last. Device runs are batched, named change to test; in step 1 one by-eye proof in the emulator, then none until step 3.

1. **Prove the two untried parts. Done, emulator only** ([248](../findings/248-script-vm-in-mantra.md): a C object can call Rust when both are joined into one object, which needs a small patchkit change that is not merged; a script sent while mantra runs replaces the masks). The plan was to prove them with the spike's interpreter and one fixed script. 1a: the Rust interpreter linked into mantra (section 3). 1b: a new script sent while mantra runs (section 3, Storage). Payoff: either answer can change the owners and the format, so it comes before the clean version. Confidence: medium. Size: one to two days. The code is thrown away; the result is a finding. Proof: the script's masks on DT2 in the emulator equal finding 247's, and a second script takes effect with no restart.
2. **Compiler, bytecode format and interpreter on the host, with parity tests. Done** (`packages/script-lang`, `packages/script-vm`; spiral and gravity as scripts are in `modules/tool/digikit/mantra/tests/generator/scripts/`, wander is `packages/script-vm/tests/cases/wander.gen` with `gap` fixed at 3 to fit four params). Payoff: the whole language provable without a device. Confidence: high (the spike did it in a day; this is the clean version). Size: 3 to 4 days. Tests: unit (parser, checker errors, codegen, format round trip, verifier refuses damaged bytes without a panic, budget and depth stops); **parity**: the spike's "wander" script gives the checksums of finding 247 for lengths 16, 64 and 128 (it uses `ctx.previous`), and spiral and gravity written in the language give the masks of their C versions; Rust reader against the TypeScript writer's fixtures. No device. `ctx.trigs`, the track's programmed trigs, joins the first built-ins.
3. **Interpreter in mantra, with scheduler and the first script; `play` only** (a generator returns the steps to play; no lanes). **Done in the smaller form** (2026-12-29). The interpreter is in mantra's object. A script runs as a background job (`dk_job_post`), not in the UI task. `track_queue` orders the waiting tracks. The track's trigs are an input. "wander" ships as `generators/wander/generate.gen`, with a committed `generate.compiled.json` (no card file). The language has `param NAME MIN..length` and `highest`. Step 4 now has: user scripts, `ScriptStore`, the card file, the script's hash in the track setting, transfer from the workbench, and `PreviousPass` with `ctx.previous` (a module script that reads it does not compile). Open: 3c, the hardware timing check ([HARDWARE-CHECKS](../HARDWARE-CHECKS.md) Mantra). The plan as written: 3a: `PassScheduler`, `PreviousPass`, `ScriptStore`, the card file and the hash in the track setting, transfer from the workbench, and the track's trigs as an input: a track is due again when they change. 3b: **"wander", the first script we ship** (probability, the first piece of #1266): it picks which programmed trigs play, with the parameters Hits (exactly how many a pass), Change (how much of the choice moves each pass), Loop (off, or the sequence repeats every 2, 4, 8 or 16 passes) and Variation (which random sequence). 3c: **hardware timing check** on a real Digitakt II: guest cost per pass with interrupts unmasked, one track per UI pass, 16 tracks x 128 steps, against the UI task budget; also the emulator figure for the record. Payoff: scripts play, and better probability than stock is on the device. Confidence: medium (the timing is an estimate). **[D]** The first step after a pattern change follows the old pattern's trigs (finding 249). Size: 3 to 5 days plus one hardware session. Tests: unit (scheduler cursor, a late track keeps its mask, a damaged script file means off); integration (assembly tier: the module loads a script and publishes masks equal to step 2's); device: mantra test on DT2, DN2 and Syntakt with a compiled script, one batched run, then Em's hardware check.
4. **Workbench editor and preview, and user scripts.** Part A is built and needs no device: the editor, completion, diagnostics and the wasm preview are on mantra's page. A small stream tokenizer colours the words of the language. Part B, the device side is done: mantra reads scripts from its data folder (`script_reader`, `script_store`, `saved_script`; up to 8, 1 KB each), lists them with the built-in generators, and reads them again on `LoadScripts` ([finding 252](../findings/252-card-reads-while-playing.md)). Open, in this order: the page (save, send, open, delete; the Workbench page reads the generators once and ignores `scripts_revision`, so it must read them again when it changes), then `PreviousPass` with `ctx.previous` (a script that reads it is refused). Scope: CodeMirror 6, highlighting, completion, errors and lint from the compiler package, send to the device, preview running the same bytecode through the wasm interpreter. Payoff: the user-facing feature. Confidence: high. Size: 3 to 4 days. Tests: unit (completion from the table, error positions, the app takes fakes per AGENTS.md); integration (preview masks equal the interpreter's for the fixtures). The editor itself by eye in the workbench; no device.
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
- **Where the built-in table lives:** beside the compiler now (2.3), `sdk/decl` at the second host module. Is that the right moment?
- **Sharing user generators** (export and import of a source file, a gallery) is later; the source text plus a version line is enough to start.

