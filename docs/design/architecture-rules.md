# Architecture rules that a tool checks

Status: **agreed with Em, 2026-12-21. Built on lane `arch-rules`, 2026-12-22.** Step T5 of the [extensible architecture plan](../plans/extensible-architecture.md), after the restructure lanes that are open now. It fills in section 4.13 there.

**Today.** TypeScript has rules for loops and layers (oxlint: `import/no-cycle`, `no-restricted-imports`). Rust, where most of the faults of [finding 208](../findings/208-architecture-audit.md) are, has almost none: no `clippy.toml`, no workspace lints, and none of 102 `Cargo.toml` files opts in to any. `check:layers` rules between crates, not inside one.

**The principles.** A rule exists for a mistake that has happened. The strongest tool that can express it is used, and one rule has one tool. Today's cases are listed and the list can only shrink. A rule runs in seconds, on a clean runner. Counts below are the tools' own, built on 2026-12-22 (the text scan of 2026-12-21 over-counted).

## 1. Rust

| Rule | Tool | Cases today |
| --- | --- | --- |
| State is private; a part of a service is its own module | the compiler | done with each restructure |
| No new `static mut` | clippy, or ast-grep if none fits | 226 in 73 files |
| At most 7 arguments | `clippy::too_many_arguments` (clippy's default); an `#[allow]` of it is ast-grep `no-allow-too-many-arguments` | 12 (the clippy ratchet) and 36 allows |
| Public only if used outside | `unreachable_pub` | not counted |
| Banned calls, with the reason in the message: `call_if_bound` | ast-grep `no-call-if-bound`: the function lives in a service file crate outside the workspace, which clippy cannot see | 17 in 2 files |
| No device `cfg` inside behaviour: the device is picked once, in `dks/`, by the alias of a facet | ast-grep | 0 |
| A trait named `...Facet` has no default method, so a device without an implementation fails the build | ast-grep | 0 of 1 facet |
| No fallback to a default device: an unknown device is an error | ast-grep | 1 |
| No call into module code around the core (a pointer turned into a function) | ast-grep, in services | 11 in 3 files, all real calls into module code (below); a `dlsym` of a test host library is excluded |
| No `_for_test` functions in product code | ast-grep | 12 in 7 files |
| `lib.rs` of a service holds no functions | service-check | 2 |
| No `utils`, `types`, `common`, `helpers`, `misc` files | service-check for services, ast-grep file rule elsewhere | 1 |
| No import loops inside a service, and a part never imports its owner | `check:layers` | in the ratchet of the standard service |

The lints are set once, in `[workspace.lints]`, and every crate opts in with one line. A check fails for a crate that does not.

The three device rules were agreed on 2026-12-15 with the device facets and were lost when their document was retired; they are back here. With the ban on `call_if_bound` they are what makes a missing device part loud.

## 2. TypeScript

| Rule | Tool | Cases today |
| --- | --- | --- |
| At most 6 arguments | oxlint `max-params` | 19 |
| At most 800 lines of code in a file | oxlint `max-lines` | 5 |

A long file is a hint and not a fault, so Rust gets no such rule: 42 files are over 1,000 lines, and what matters is that each holds one concept. The reviews look at that.

## 3. How cases are listed

`tools/nx/clippy-baseline.json` already lists clippy cases per crate and only shrinks. It counts per lint and crate, so a new case cannot hide behind a fixed one of another lint. The same list form serves ast-grep, whose total per rule is what only goes down (a case may move to another file in a split), and `tools/lint/ratchet.mjs` is the one owner of the comparison.

A clippy count must be the same in every build. A deny lint (an error) in a crate's library stops the build of the targets that depend on it (its tests), and whether they are linted then depends on the build state: a clean build counted 49 cases in fx, a warm one 56. Rule: a deny is fixed, or allowed at its site with the reason, never left to stop the build. The run also passes `--keep-going`, so one failing target no longer stops the others from being scheduled. A crate that still stops is listed in `CLIPPY_INCOMPLETE` (`tools/nx/cargo.mjs`) and is not cached; the list is empty today.

## 4. To try before building

- `cargo-modules` can draw and test the modules of a crate for loops. If it reads grouped imports and runs without a build, it replaces our own counter. If it needs a build of the ColdFire crates, it does not.
- Whether `unreachable_pub` gives useful results in crates that export through `pub use`.

## Open items

- Six `#[allow(clippy::not_unsafe_ptr_arg_deref)]` gave a wrong reason. The fx three are done: `add_fx`, `fx_add_page` and `page_add_fx_param` in `services/fx/src/declared/collection.rs` are `unsafe fn` with a `# Safety` doc. The three in `services/machines/src/build/collection.rs` follow with 3b (machines waits on another session).

## 5. What stays with people

Whether a thing has the right owner, whether a name says what it is, and whether two pieces are really the same. The design shown before each piece and the milestone reviews are for that.

## 6. Steps

1. `[workspace.lints]` (empty: it is needed for the opt-in, and clippy's defaults already hold the limit of 7), the opt-in and the list per rule. No code is changed for a rule: today's cases are listed.
2. The ast-grep rules, and the two of oxlint.
3. `docs/ENGINEERING.md` names for each rule what checks it, so that a rule without a tool is visible.

*Proof:* for each rule one example that fails and one that passes. No device run. **Merged** when the restructure lanes are in, because the lists change with every service that is tidied, and other sessions are told first: their next change has to follow the rules.
