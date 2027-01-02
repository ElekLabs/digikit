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

## Size budget

The idea of the project is a small flashed core, a small package that is always loaded, and everything else in modules and services that the user chooses. A small footprint is also a small blast radius. Code goes into the outermost layer that can hold it:

| Layer | Entry question | Numbers |
| --- | --- | --- |
| Flashed | Must it work without the card, or repair the card (boot-loop protection, load and unload, crash handling, Transfer)? | `flashed/DEVICE/image`, `flashed/DEVICE/bss`: the objects of the `device` patch set and what it requires |
| System package, always loaded | Does mostly everything share it? | `package/image`, `package/bss`: as stage 1 places it |
| Modules and their services | Would a user choose to load it? | `service/NAME`: the largest of its `.dks` files |

`config/size-budget.json` holds a limit per item with the reason for it, not the size: the size rounded up to the next 1 KiB (256 B for an item under 16 KiB) plus one such step, so a change inside the room touches nothing. The command `size-budget` (`workspace:size-budget`) runs in CI as a step of the required `test` check (shard 1), where the objects of the ref exist; no local check depends on it. It prints every size, limit and room, and fails when an item is over its limit, when a new item has none, and when a limit was raised over the merge base without a new reason. A failure names the item and the five largest growths by symbol against main's objects. As information, not a failure, it lists the items that grew by more than 256 B against main (in CI on the run's summary page) and the ten largest fixed blocks of the package.

The sizes come from the built objects, with no firmware and no image. `image` is the sum of the code and data sections of the ColdFire and DSP objects, `bss` of the cleared ones; a service is its largest `.dks`. What the patcher generates from manifests (registry rows and tables) is not counted; `patchkit size` measures the whole image ([size gate](PATCHING.md#size-gate)). Counted this way the flashed image is 208,000 to 232,000 bytes on 2026-12-29, against about 108 KB planned when the package was split off.

```sh
mise run size:budget                 # builds the objects that are stale, then every item
mise run size:budget -- --write      # the same, and lower the limits that lie more than three steps above their sizes
```

It ends with `size budget: N items within their limits`. To raise a limit, first try to make the change smaller or move it one layer out. Else edit the item by hand: the new `limit` (the failure names it) and a new `reason`, `"YYYY-MM-DD: one sentence"`, so that a reviewer sees it. Lowering is never automatic and never a failure.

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
- What names this thing after a delete, a reorder or a rebuild? A slot, a position or a version number does not.
- What does this replace, and is the old path gone?
- Does it add a special case for a device, module or caller? Could that be data instead?
- What shows that it works, and at which level?
- What is still unverified?

If a rule here does not fit, say so in the pull request and explain why. If the same exception keeps coming up, change the rule. If the same mistake keeps coming up, add a check for it.

## What checks each rule

A rule that no tool checks is a wish, and this table makes it visible. A check lists today's cases and the list only shrinks: a new case fails, and a fixed one has to leave the list. Counts are from the tools on 2026-12-22. They run in pre-commit (the staged files) and in CI through `lint` (`mise run lint`), with no device. The design is [architecture rules](design/architecture-rules.md).

| Rule | Checked by | Cases today |
| --- | --- | --- |
| At most 7 arguments (Rust) | `clippy::too_many_arguments` (clippy's default limit and level); counted per lint and crate in `tools/nx/clippy-baseline.json` (`rust-clippy` target, `tools/nx/clippy.mjs`) | 12 |
| No `#[allow(clippy::too_many_arguments)]` (Rust): an allow hides a case from the clippy ratchet | ast-grep `no-allow-too-many-arguments`, counted in the same baseline | 36 |
| Public only if used outside (Rust) | not checked: `unreachable_pub` gives 844 cases, mostly in crates that export through `pub use`, so it stays off | none |
| Every crate takes the lints | `tools/lint/arch-rules.mjs`: each workspace member has `[lints] workspace = true` | 0 |
| No new Python tool | `tools/lint/new-python.mjs`, part of `arch-rules`: a `.py` file added under `tools/` outside `tools/coldfire`, `tools/sharc_dev` and `tools/firmware` fails; a moved one does not ([plan](plans/typescript-tooling.md)) | 0 |
| No `static mut` | ast-grep `no-static-mut` | 226 |
| Generic code lives once, in the system package: no `static` function (inline or not) in a UI, sample or page header that has more than one statement or one that is not a `return` or an expression (a loop, a branch or a switch counts; no file is exempt, the old cases are in the baseline) | ast-grep `no-fat-inline` (`tools/lint/arch/rules`), run by the pre-commit hook on `.c` and `.h` too; the layer check `objects` fails a content module that defines a function the system package serves as an import | the cases of `no-fat-inline` in `config/arch-rules-baseline.json` |
| A UI layer includes only the layers below it; a screen file includes no key, settings, files, focus or view header | Clang's `-fmodules-decluse` over the map of `tools/lint/ui-layers` (the `ui-layers` target, in `lint`; [design system](DESIGN-SYSTEM.md)) | 1 (an entry of `EXCEPTIONS`) |
| A `*_screen.c` only draws: no state, no function declared by hand, no `#if` (the row above keeps it from the calls of other layers) | ast-grep `screen-draws-only` | 0 |
| A story draws each `*_screen.c` of the menu and the modules | the story build (`packages/dkstories/build.rs`, `mise run stories:check`) | 0 |
| Banned call `call_if_bound` | ast-grep `no-call-if-bound`, with the reason in its message (clippy's `disallowed-methods` cannot see `services/*/dks`, a crate outside the workspace) | 0 |
| No device `cfg` outside `dks/src/device_*.rs` | ast-grep `no-device-cfg` | 0 |
| A `...Facet` trait has no default method | ast-grep `facet-no-default-method` | 0 |
| No fallback to a default device | ast-grep `no-default-device` | 1 |
| No call into module code around the core, in services | ast-grep `no-module-call-pointer` (the firmware calls of `services/*/dks` are left out) | 11 |
| No `_for_test` function in product code | ast-grep `no-for-test-in-product` | 12 |
| No `utils`, `types`, `common`, `helpers` or `misc` file | ast-grep `no-grab-bag-file` | 1 |
| Only the generator language's parser imports `ohm-js` | ast-grep `ohm-only-in-parser` | 0 |
| The generator language's compiler (`packages/script-lang/src`) imports nothing of node: it also runs in a browser | oxlint `no-restricted-imports` in `.oxlintrc.json` | none allowed |
| A device test sits beside the code it proves | ast-grep `device-test-beside-its-code` (the allowed folders are its `ignores`) | 37 |
| At most 6 arguments (TypeScript) | oxlint `max-params` in `tools/lint/arch/oxlintrc.json` | 19 |
| At most 800 lines of code in a file (TypeScript) | oxlint `max-lines`, same file | 5 |
| No branch on a device name | ast-grep `no-device-branch` (`tools/lint/rules`) | in its rule |
| The level in a test file name is a known one | ast-grep `test-name-level` | 0 |
| No device id or name in a test file name | ast-grep `test-name-no-device` | 0 |
| No new test of the scripts in `tools/nx`; the older ones are listed in the rule | ast-grep `no-new-tooling-test` | 0 |
| The device test selection stays a pure function of file names | oxlint `no-restricted-imports` for `device-selection.mjs` | 0 |
| Layers and import loops | `check:layers`, oxlint `import/no-cycle` | none allowed |
| The flashed part, the system package and each service file stay within limits that rise only with a dated reason | `size-budget`, a CI step ([Size budget](#size-budget)) | the limits of `config/size-budget.json` |
| A module includes the SDK header of a call and does not declare `dk_*` by hand | ast-grep `no-hand-declared-sdk-call` | 1 |
| A module leaves the repository only with the label `module-removal`; a pull request from a fork changes one module or shared code, not both (label `agreed-scope`) | `tools/lint/pr-scope.mjs`, run by the workflow `pr-scope.yml` | none allowed |
| Only `pr-scope.yml` runs on `pull_request_target`, which has the rights of the repository | ast-grep `one-pull-request-target` | none allowed |
| State is private; a part of a service is its own module | the compiler | none |
| Owner, idempotence, the right name, one implementation | people: the design shown first and the review | not counted |

The ast-grep rules are in `tools/lint/arch/rules`, each with an example that fails and one that passes in `tools/lint/arch/rule-tests` (`ast-grep test -c tools/lint/arch/sgconfig.yml`, run by the check). Their cases, and the two oxlint limits, are counted per file and rule in `config/arch-rules-baseline.json`; `tools/lint/ratchet.mjs` is the one owner of the comparison and compares the list with the merge-base, so `node tools/lint/arch-rules.mjs --write` shrinks it and never adds. A fix removes its entry in the same change. A new rule gets its tool and its row here, and a rule that cannot get a tool is named as left to people.
