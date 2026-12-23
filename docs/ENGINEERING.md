# Engineering

How we design, change and review code in digikit. The [principles](PRINCIPLES.md) say what we value; this page turns them into rules you can check a change against. They apply to every language in the repository and to all code, whoever or whatever wrote it.

Related guides: [architecture](ARCHITECTURE.md) for the layers and what each may own, [testing](TESTING.md) for tests and the gate, and [AGENTS.md](../AGENTS.md) for commands, file layout and workflow.

## Design

**Give each piece of state one owner.** The owner is named after the thing it represents, keeps its state private, and offers methods named after what they do. Other code asks the owner to change; it never changes the state itself. If you cannot name the owner, the design is not ready. `services/shortcuts` is the service to copy: `Shortcuts` owns its bindings and keys, and hooks reach them only through it.

**Give each lifecycle one path.** Loading, saving, attaching and similar transitions happen in one place, not in several callers that must agree on the order.

**Make operations safe to repeat and safe to fail.** Repeating an operation should give the same result. When one fails, the state stays as it was. The installer works this way: it checks the stock bytes before it writes, and a refusal at any step writes nothing. An operation with several steps works in three stages: plan reads and decides, claim takes what is needed and gives it back in reverse on a refusal, and publish makes it visible and cannot fail.

**Fix the model, not the symptom.** A flag, a retry or a special case in a caller often means that the owner is missing a state or that two places own the same thing. Find that cause and fix it there. If a workaround has to stay for now, say in the code why it exists and what would remove it.

**Keep decisions apart from effects.** Put decisions in plain code that takes its inputs as arguments, and put firmware, storage, clocks and the network behind interfaces passed in from outside. The decisions can then be tested on the host with fakes. See [service code pattern](ARCHITECTURE.md#service-code-pattern).

**Put policy in the right layer.** The core provides mechanisms, services own firmware concepts, and modules decide how a feature behaves. See [what the core, services and modules own](ARCHITECTURE.md#what-the-core-services-and-modules-own).

**Own what is ours, view what is stock.** Our state has one owner. The firmware's state (projects, kits, sounds, patterns) stays the firmware's: read it through a narrow typed view that keeps no copy, and write it only through the firmware's own setters. Host code and tests hold no stock layouts of their own.

## Duplication and abstraction

**Keep one source for each fact.** Device facts live in `devices/*.toml`, firmware addresses in `ports/` and the module contract in `sdk/decl`. Generate what other languages need from these sources instead of copying it by hand.

**Keep one implementation of each format and rule.** Share it across tools where possible. For example, `dkrt-fit` decides whether modules fit on the device, and the runtime, patchkit and the web app all use it.

**Take a device address through `DevAddr`, never a cast.** A pointer or function cut to `u32` keeps the low half of a 64-bit host pointer. `DevAddr` (`runtime/core/abi/src/dev_addr.rs`) is the one conversion: `of_ptr` for an object of an owner, `of_static` for a static or linker symbol, `of_code` for a function, `of_abi_addr` for a pointer a module passes (its value is the address), and `dev_fn!` for the way back, a word to a function (no `transmute`). On the device it is the pointer value and no code; on the host it answers from the test's address map (`FakeCore`, `FakePlatform`) and panics loudly for memory nobody placed. The ast-grep rule `tools/lint/rules/no-raw-device-address.yml` and clippy's `fn_to_numeric_cast_any` (denied by `tools/nx/clippy.mjs` for every crate under the rule's paths) fail the casts and the `transmute`s; a line that must stay says why in `// ast-grep-ignore: no-raw-device-address -- REASON`.

**Generalise when the second real use arrives.** Build shared infrastructure for a need that exists, and let the second consumer show what is really common. Two pieces of code that look alike but change for different reasons should stay separate.

**Replace, do not accumulate.** When a new path takes over, remove the old one in the same change, or name the step that will remove it.

## Evidence

**Measure before you explain.** Look at the log, the memory, the screen or the trace before settling on a cause. A fix for a bug you have not reproduced is a guess, so label it as one.

**Find the ceiling before you optimise.** Work out the most a change could save, then measure before and after under the same conditions.

**Test at the lowest level that can see the behaviour.** Logic belongs in unit tests, the joins between built artifacts in integration tests, and only what the firmware or hardware shows in device tests. A bug fix comes with a test that fails without it, where a test can see the bug.

**Say how you know.** Separate what you verified from what you read once or assumed. Research findings use the marks in [AGENTS.md](../AGENTS.md#core-rules).

## Contracts and compatibility

**Treat everything a module can see as a contract.** That covers SDK calls, record formats, file formats and saved settings. Document each public symbol where it is declared.

**Version each surface on its own.** While a surface is at 0.x, prefer a clean break with a version bump over a compatibility layer that nobody needs. See [versions and compatibility](MODULE-AUTHORING.md#10-versions-and-compatibility).

**Never break saved user data silently.** The freedom to break an API does not extend to projects, kits and settings. Migrate them, or refuse clearly and leave them untouched.

**Refuse early and say why.** Check needs, versions and capacity before changing anything, and return a reason that the user or module author can act on.

## Real-time and device code

**Know the context your code runs in.** Interrupt and audio code does a bounded amount of work, with no allocation and no waiting. An interrupt hook on the main CPU never calls module code: it queues the call, and a task runs it. See [calling module code](ARCHITECTURE.md#calling-module-code).

**Account for every resource.** Memory, DSP time and slots are limited and shared. Declare what a module uses, check that it fits, and give it all back on unload.

**Keep growth within a budget.** Report the size of what you change. A service that loads from the card may grow by up to 2 KB of code over a refactor, and clear code is worth more than a few hundred bytes. The flashed image is strict: at most 256 bytes of code and 64 bytes of resident memory per step. A tick or a knob turn stays within 0.1% of ColdFire instructions per idle second. A step that goes over stops for a decision. A pure move proves itself with an identical `patchkit objdiff` and `node tools/nx/moved-lines.mjs --strict`, with no device run.

**Leave the stock path working.** With no module loaded, or after one fails, the firmware should behave as it did before.

## Working with AI

**A person stays accountable.** Whoever merges a change should be able to explain what it does and why it is designed that way.

**Agree the design before the code.** For a change with a real design choice, name the owners, the boundaries and what will be removed before implementation starts. An agent that meets an open design choice stops and asks.

**A report is not proof.** An agent saying that something works is a claim. Look at the diff, the test result or the measurement.

**Review independently.** The author, human or agent, is not the only reviewer. Check the structure as well as the correctness: code can pass every test and still put state in the wrong place.

**Keep changes small enough to understand.** Generating code is cheap, but reading and maintaining it is not. Prefer the change that leaves less to maintain, and keep unrelated improvements out of it.

**Leave these decisions to a person:**

- how something sounds, looks or feels to play
- new or changed public contracts
- anything that could put a device or a user's data at risk
- whether a feature belongs in digikit at all

## Before you ask for review

- Who owns any new state, and is there only one owner?
- What happens if this fails halfway, or runs twice?
- What does this replace, and is the old path gone?
- Does it add a special case for a device, module or caller? Could that be data instead?
- What shows that it works, and at which level?
- What is still unverified?

If a rule here does not fit, say so in the pull request and explain why. If the same exception keeps coming up, change the rule. If the same mistake keeps coming up, add a check for it.
