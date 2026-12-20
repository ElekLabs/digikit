# Typed log events

Status: agreed by Em (2026-12-17), section 7; phase 1 built (branch feat/log-kinds-proto, section 5), phases 2 to 4 not. Owner: to be named after review. Related: docs/plans/one-to-one-declarations.md
(chain "SDK concept"), docs/plans/event-driven-device-test-audit.md and docs/plans/ledgers/device-test-waits.md ("New firmware events needed").

## 1. Problem

The kind of a log event is typed end to end: `sdk/decl/log.toml` (72 `[[log.kind]]`) generates `DK_LOG_*` in `sdk/include/dk/shared/log_kinds.h`,
`logk::*` in `runtime/core/sdk/src/gen_sdk/logk.rs`, `LOG_KIND` in `packages/dk-session/src/gen_proto.ts` and a Python table
(`tools/device/dklog_kinds.py`). The five arguments are not typed anywhere. They are five `u32` words with names that only `tools/device/dklog.py` reads.

- **Senders pass positions.** `modules/tool/digikit/debug/src/c/view-observer.c:80` builds `uint32_t args[5] = {old_object, current[0], old_class, current[1], generation}`
  for `VIEW_CHANGED`; swapping two entries compiles, runs and shows wrong values. Rust is the same: `dlog::ev(logk::MENU, dlog::INFO, [logk::MENU_SELECT, n as u32, 0, 0, 0])`
  (`runtime/core/src/rs/src/selection/draft.rs:77`). Today 54 Rust calls (`dlog::ev(`) and 23 C calls (`dk_log_event(`) do this.
- **Readers pass positions too.** `tests/regression/runtime/machine-list.ts:51` reads `e.args as [number, number, number, number, number]` and destructures by order. The cast
  removes the only check TypeScript could give. About 200 uses of `.args` sit in tests, tools and the workbench.
- **Packed words.** `MACHINE_FAULT` (id 27) has `args = ["type_voice", "kind_faults", "p01", "p23", "p45"]`: two fields per word, a guard kind in the "low byte of argument 1".
  `LIFECYCLE` packs `phase | step | kind | package` into `info`. The packing rules live in TOML comments (up to 8 lines for one kind), not in a type.
- **Enums not linked to fields.** `[log.consts]` (`MENU_SELECT = 1`) and `[log.guard_kinds]` are separate tables; nothing says that `MENU` argument 0 takes the first or
  that `MACHINE_FAULT` argument 1 takes the second. A new value or a new reader is not checked against either.
- **No sender or reader map.** Nothing says which code sends a kind or which tests wait on it. A kind can lose its last sender and stay declared; a sender can use a kind
  with another meaning than its name.
- **Soon more.** The deterministic-waits work adds about 6 kinds, mostly in the debug module, and each has a test that waits on it. They should be typed from the first line.

## 2. Options

| | Source of truth | Cost | Risk | Fit |
| --- | --- | --- | --- | --- |
| a | TOML, add a type to each arg (`args = [{name="view", type="u32"}]`, `enum` tables referenced by name) | Small: loader and 4 generators extend; no new language | TOML is a weak place for enums, docs and nested types; it grows its own mini type language that we then maintain; the packed-word case needs bit syntax | Keeps one language for sdk/decl, but the typing is our own invention |
| b | `.proto` files, used as a schema language only | Medium: a generator (protox parse, already a dependency) plus an options file that exists | Proto semantics (field numbers, `optional`, default values) mislead if a reader assumes a wire format; mitigated by a strict subset | Real enums, messages, comments, an established reading for humans and editors; the module-query path already parses a `.proto` subset (`packages/patchkit-build/src/build/wire/schema.rs`, `sdk/proto/dk/options.proto`) |
| c | Rust (or TS) types as the source, generate the rest | Medium to large: a derive or a syn-based reader; the C side and the docs page need extraction | The device runtime is C and Rust, the readers TS: any one language puts two consumers behind a foreign source; Rust attributes for id and ring layout become an ad-hoc DSL | Fits the Rust-first direction for platform logic, but the C modules (debug module, UI platform) are first-class senders |
| d | Protobuf on the wire (encode each event) | Large | See below | Poor |

**(d) is rejected.** The ring record is fixed: flags, kind, five words, written by senders that run in ISRs and on the realtime audio path. Protobuf needs a variable-length
encoder on every device (code size in a runtime that is size-limited, `docs/plans/runtime-slimming.md`), makes records unequal in length so the ring needs framing, and a
varint cost depends on the value, which breaks the fixed worst case of a send. We lose nothing by keeping the five words: the schema checks that a message fits them.

**Recommendation: (b) with the fixed record kept.** `.proto` is the best language we already have for "messages with typed fields and enums, with comments", it is
already in the build, and Em prefers it to growing TOML into a type language. Choose (a) only if Em wants no second schema language in sdk/decl (section 4).

## 3. Design

### 3.1 Schema files

One file per concern of events, under `sdk/proto/dk/log/` (next to `options.proto`), named after the owner: `boot.proto`, `card.proto`, `machine.proto`, `ui.proto`,
`lifecycle.proto`, `debug.proto` and so on (about 8 files; the grouping follows the comments already in `log.toml`). `sdk/proto/dk/options.proto` gains message and enum options:

```proto
extend google.protobuf.MessageOptions {
  uint32 log_id = 52001;          // the kind number: the id of the ring record, never reused
}
```

Three real kinds as they would read:

```proto
// ui.proto
// The view the UI shows changed. Sent by the debug module's view observer while a log sink listens.
message ViewChanged {
  option (dk.log_id) = 64;
  uint32 old_view  = 1;   // object address of the previous view (0 = none)
  uint32 view      = 2;
  uint32 old_class = 3;
  uint32 class_id  = 4;
  uint32 generation = 5;  // the watch generation that asked for the event
}

// menu.proto
enum MenuAction { MENU_ACTION_UNSPECIFIED = 0; MENU_SELECT = 1; MENU_RESTART = 2; MENU_DEBUG = 3; }
message Menu {
  option (dk.log_id) = 8;
  MenuAction action = 1;
  uint32 arg = 2;
}

// machine.proto: a packed pair becomes two fields; the generator packs them (see 3.3)
enum GuardKind { GUARD_KIND_UNSPECIFIED = 0; NONFINITE = 1; OVERLEVEL = 2; }
message MachineFault {
  option (dk.log_id) = 27;
  uint32 type = 1 [(dk.bits) = 16];    // word 0, low half
  uint32 voice = 2 [(dk.bits) = 16];   // word 0, high half
  GuardKind kind = 3 [(dk.bits) = 8];  // word 1, low byte: what the DSP guard found
  uint32 faults = 4 [(dk.bits) = 24];  // word 1, upper three bytes
  uint32 p01 = 5; uint32 p23 = 6; uint32 p45 = 7;
}
```

`MachineFault` has seven fields in five words: the fields with `(dk.bits)` share a word, so the rule is "at most 5 words after packing", not "at most 5 fields". Field
numbers give the word order (the packing is in declaration order, first field = low bits **[C]**: the readers decode `type` and `kind` from the low bits, and the word name joins the fields low to high). Fields are `uint32`, `int32`, `bool`, enums; no strings, no repeated, no
nesting (the module-query subset minus `string`, `bytes`, `repeated`, `message`).

### 3.2 Owner and outputs

One owner: a `LogSchema` loader in `packages/dkdecl` (the one loader per language rule, Rust), reading `sdk/proto/dk/log/*.proto` through protox and returning a typed
model (kinds, fields with word and bit position, enums). The generator stays where the current one is, `packages/patchkit-contract/src/sdkgen.rs` (it already writes the log
files), but takes the model and not the TOML. The TypeScript and Python loaders do not parse proto: they read generated code, as they do now.

| Output | Content |
| --- | --- |
| `sdk/include/dk/shared/log_kinds.h` | `DK_LOG_*` ids (unchanged), enum constants, one `static inline` sender per kind: `dk_log_view_changed(flags, old_view, view, old_class, class_id, generation)`, which fills the five words and calls `dk_log_event`. No macros (SDK rule): inline functions only |
| `runtime/core/sdk/src/gen_sdk/logk.rs` | the ids, the enums as `#[repr(u32)]` enums, one `pub fn view_changed(level, ViewChanged { .. })` per kind taking a struct, so field names are used at the call |
| `packages/dk-session/src/gen_proto.ts` | `LOG_KIND` unchanged; a discriminated union `LogEvent = { kind: 'VIEW_CHANGED', args: { oldView: number, ... } } | ...`, enums as string unions or `const` objects, and `decodeLog(kind, words)` |
| `tools/device/dklog_kinds.py` | the names table, as today; field names and enums |
| catalog page | `docs/site` page for the SDK docs site (#1225): per kind id, fields with type, enum values, doc comment, sender, waiting tests |

The catalog's sender and test columns come from the contract checks in 3.5 (they already search for the senders), not from a separate scan.

### 3.3 The 5 x 32-bit check

The generator fails when a message does not fit five words: a field takes a whole word, except fields with `(dk.bits)` **[C]** (a default width for `bool` and enums would pack
neighbours that the legacy layout keeps apart); those are packed in declaration order into a word, low bit first, and a field never straddles a word; more than five words is an error naming the message. A converted
legacy kind that is already packed (`MACHINE_FAULT`, `LIFECYCLE.info`) keeps its layout bit for bit.

### 3.4 Ids and versions

- `log_id` is the number in the ring record and is append-only: ids are never reused or renumbered. A removed kind keeps its number in a `reserved` list in `sdk/proto/dk/log/reserved.proto`
  (as `reserved 5;` does in proto). The generator rejects a duplicate id, a change of an existing id's name, and a gap that is not reserved.
- Within a message, field numbers are the word position order and are append-only too: a field is added at the end (a new trailing field uses a spare word) and is never moved;
  the baseline check (like the one for imports, memory "SDK import order") compares to `sdk/proto/baseline`.
- Versioning is per surface (docs/plans/sdk-versioning-by-service.md): the log is a surface of the runtime image, so a new kind or an appended field is a PATCH (`since` on the
  message: `option (dk.since) = "0.19.0"`, an optional option); changing a field's width or word is a break (MINOR in 0.x). Sinks ignore unknown kinds already, so older tools survive.

### 3.5 Contract checks

A host test (`mise run test`, no device) in the `dkdecl` owner proves:

1. every declared kind has at least one sender (a search of C `dk_log_<name>(` and Rust `logk::<name>(`) or an explicit `option (dk.no_sender) = true` with a reason (a kind kept for old logs);
2. no sender uses a raw `dk_log_event(DK_LOG_*, ...)` or `dlog::ev(logk::KIND, ...)` with a declared kind (lint: the raw functions stay for unknown kinds only);
3. the TypeScript tests compile against the union: `e.args` is typed by kind, so `tsc` fails on a wrong field name or a use of a field that the kind lacks;
4. the baseline (ids, names, words) did not change except by appending.

## 4. The precedent question

Log becomes the first sdk/decl concern whose source is not TOML. I recommend:

- **The rule:** a concern uses `.proto` when its main content is typed *messages* (fields with types, enums, nesting) that several languages must read the same way. It stays
  TOML when it is a *table* (names to numbers, keys, limits, versions, settings, imports, records).
- By that rule, **log** and the **protocol families** (`sdk/decl/protocol/*.toml`, the SysEx messages) are candidates; the rest stays. The protocol families already carry typed
  messages in TOML and are the second real use: generalise the loader then, not now (AGENTS.md "Generalise at the second real use"). Plan the protocol move as its own proposal after the log lands.
- sdk/decl then holds two source languages, each with one loader per language. The one-to-one plan's chains still hold: `sdk/proto/dk/log/<family>.proto` is the declaration of the
  "SDK concept" chain. The cost is a second thing to learn; the gain is that the types are written in the language built for them.

### Other candidates (open future work, not decided, not this effort)

| Concern | Value of a typed schema | Risk |
| --- | --- | --- |
| `sdk/decl/protocol/*` (SysEx messages) | Typed messages already; one schema for TS, Rust, Python; the strongest second use | Wire formats are fixed and 7-bit packed: a proto subset must describe them exactly |
| `imports/*` (SDK surface calls) | Function signatures typed once for C, Rust and docs | Positional, append-only `since` rules are specific; a proto service model fits poorly |
| `records`, `settings`, `services`, `machine`, `fx`, `page`, `dsp`, `runtime` | Record layouts and descriptors are messages; field types checked across C and Rust | Many are layouts with offsets and alignment, which proto does not express; gain is small where TOML tables already read well |
| `keys`, `limits`, `version` | None: name-to-number tables and scalars | Moving them only adds a language |
| `devices/*.toml` key and LED maps (device facets, agreed 2026-12-15, not built; the design moved into section 2 of [service-shape](../design/service-shape.md) when `device-facets.md` was retired) | Typed facets per device, checked against `[capabilities]` | Device data is edited by hand and read by many tools; a schema layer must not slow adding a device |
| `ports/` anchors, `ports/fw/*`, bindings | No schema today: anchors, hooks and bindings are untyped strings and addresses; types would catch wrong kinds of anchor | Largest surface, generated per firmware, tied to the hash-resolution and the one-reader rule; a big design of its own |

Rule for when a concern moves: it has typed messages (not a table), at least two languages read them with positional or hand-matched fields today, and a failure of that
kind has already happened or is about to be added to (as with the waits work). Move on the second real use, one concern per proposal, with a converter and byte-identical outputs.

## 5. Migration

`packages/dk-session/src/gen_proto.ts` does not come from the proto pipeline: it is written by `patchkit gen` (`packages/patchkit-contract/src/sdkgen.rs`) from `sdk/decl`.
The proto pipeline in `patchkit-build` serves module queries only. So the log generator is new code in patchkit-contract that reuses protox and the subset reader's ideas.

Four phases (Em's order); each is a PR or a part of one:

1. **Converter and source swap (about 3 days).** A one-time converter writes `sdk/proto/dk/log/*.proto` from `log.toml` (names, ids, doc comments, `[log.consts]` and `[log.guard_kinds]`
   as enums; the type pass for about 10 packed or enum-valued kinds is by hand). `LogSchema` in `packages/dkdecl` replaces the TOML reader; `[[log.kind]]` is deleted (one source;
   the flag constants stay in `log.toml`). **Built (PR of 2026-12-18):** `sdk/proto/dk/log/*.proto` (12 files, 72 messages, `reserved.proto` holds 50 and 51), `LogSchema` in `packages/dkdecl`
   (`Decl::text` adds the kind tables it reads from the protos to the document, so the generator and every reader of the folder stay as they were), `tools/devtools/log-toml-to-proto.mjs`
   (removed 2026-12-24 with `sdk-split`). Only the five words that the readers decode low to high are split with `(dk.bits)` (`MACHINE_FAULT` type/voice and kind/faults, `FAULT_FOUND`,
   `CARD_GUARD_REFUSED`, `CRASH_MOD`, `CRASH_FOUND`); `HEALTH.flags_cpu` and `DSP_DIAG.count_chunk` are packed high to low, so they stay one field each until their names may change (phase 2).
   **No typed senders and no TypeScript argument types yet** (phases 2 and 4). The id baseline of 3.4 is built: `sdk/proto/dk/log/ids.baseline` (`id NAME` per kind) is checked by the loader (no kind deleted, renumbered or renamed; a retired one goes to `reserved.proto`; a new one is appended above the last id). **Shim to remove in phase 2 at the latest:** `Decl::text` renders the kind tables from the protos so that the generators keep reading `Sdk.log.kind`; phase 2 moves the generators (`sdkgen.rs`, `gen_sdk.rs`, `proto/typescript.rs`) to `LogSchema` (which gains the typed fields they need), deletes `LogSchema::toml` and the `[[log.kind]]`, `[log.consts]` and `[log.guard_kinds]` structs of `Sdk`. **Proof: the generated C header, Rust and Python outputs are unchanged byte for byte** (generate before, after, `diff`); no device run.
2. **TypeScript typed args (about 1.5 days).** `gen_proto.ts` gains the `LogEvent` union and per-kind arg types from the proto; `e.args` stays readable until step 3.
3. **Tests to typed access (about 2 days).** 151 positional `args` uses in 50 `.ts` files (coordinator count; my grep for `.args` shows about 200 including non-positional uses) move to typed args,
   removing the `as [number, ...]` casts. Proof: `tsc` plus the unit tests of the touched projects.
4. **Senders: a separate PR (about 3 days).** About 299 sites in 115 files (54 `dlog::ev(` and 23 `dk_log_event(` direct calls by my count; the rest through wrappers) move to the generated
   typed C and Rust functions. This changes the headers the runtime includes: one wide device run (the primary selection `test:changed` prints) for the ripple, plus the byte manifest
   of committed objects, which must not change since the words are identical. The contract checks of 3.5 land here, with the catalog page.

**Caveat:** until phase 4, senders still pass raw words and can swap them; phases 1 to 3 type the reading side only. The new kinds of the waits work should use the typed senders from the
start, so phase 1 and the sender generation of phase 4 (for new kinds only) come before them.

Total about 9 to 10 working days, medium confidence. The risk is the packed kinds (`MACHINE_FAULT`, `LIFECYCLE.info`) and senders that build words by hand.

## 6. Payoff

Swapped-argument and wrong-index bugs become compile errors in C (parameter names), Rust (struct fields) and TypeScript (union). The catalog tells a test writer which kind to wait
on and who sends it. The cost is roughly 8 days; the payoff is mostly in the waits work that is about to add events and tests, so I recommend doing PR 1 before that work
adds its kinds.

## 7. Decisions (Em, 2026-12-17)

1. `.proto` for log. The rule of section 4 stands as written; whether the protocol families follow is decided later, on their own merits.
2. The 5-word limit stays. A kind that needs more is split into two kinds.
3. Packed words use `(dk.bits)`.
4. C senders are `static inline` functions per kind in the generated header. Considered and rejected: a table-driven sender (a data table the hand-written code walks, closer to
   "generators emit data"), because it loses parameter names and types at the call, which is the point of this work. The tension with "generators emit data that hand-written code includes"
   is accepted: the header is generated and holds only thin field-to-word fillers.
5. The Rust sender takes a struct (field names at the call).
6. Enum and message docs are read from `//` comments through protox source info; no doc option.
7. PR 1 (the conversion) comes first. The new wait kinds are created in `.proto` from the start.
