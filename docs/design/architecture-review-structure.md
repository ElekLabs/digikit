# Architecture review, part A: structure and locality (2026-12-29)

Static review by an agent that wrote none of the code, on main with #1624. The yardstick is "Style" in [the architecture page](../ARCHITECTURE.md) and 6.2 of [the plan](../plans/extensible-architecture.md). Part B: [the layers](architecture-review-layers.md).

## Verdict

- **MIDI:** carried. It is a new service on calls that exist.
- **Snapshots:** values carried; saving them per project is not (finding 1).
- **Extra LFO:** unproven. No offset part exists; a store answers only `row_code` (`runtime/core/parameters/src/stores.rs:21`).
- **Filters:** not at the 6.2 target (finding 2).
- **New device:** carried for data and ports; manifests still list devices by hand (findings 6, 7).

Marks: [V] read in code or counted from Git, [I] inferred. Nothing was run. I had no text search, only file-level Git pickaxe, so "none found" means none by `dk_<service>_` names. "Before" figures are the plan's (6.2, finding 208), not re-derived from the tree of 2026-12-17.

## The count (hand-edited places)

| Change | Before | Now | Target | Proof |
| --- | --- | --- | --- | --- |
| Knob | 5 | 1 row and its DSP word | 1 | [V] parameter review |
| Knob page / custom page | n/a | 0 / 1 row | met | [V] parameter review |
| Machine or effect module | folder | folder; id twice, devices twice, kind three times | folder | [V] finding 7 |
| Module kind | about 12 lists | at least 16 files | 10 | [I] finding 2 |
| Service SDK call | 6 | 5 | 2 | [V] 7f21b7a06e (#1360) |
| Core SDK call | 6 | 6, plus version | 2 | [V] `dk_param_receive` on the lane |
| `CoreApi` call | n/a | 5 | none set | [I] five files change together |
| Resource | 9 | manifest and device line | 1 + 1 | [I] none added since #1610 |
| Action, setting, service, device | n/a | not proven | n/a | no commit; MIDI is the first service |

## Hotspots left

Merges on main since 2026-12-08, of 500 to 600 [V]:

| File | Merges |
| --- | --- |
| `tools/nx/runtime-areas.json` | 44 |
| `loader/tests/assembly_tests.rs` | 35 |
| `sdk/decl/version.toml` | 27 |
| `packages/patchkit-contract/src/sdkgen.rs` | 27 |
| `sdk/decl/imports/order.toml` | 25 |
| `packages/patchkit-gen/src/devgen.rs` | 21 |
| `packages/patchkit-module/src/dkm.rs` | 19 |
| `runtime/core/test-support/src/lib.rs` | 19 |

`tools/device/dklog_kinds.py` (29) is generated; it only repeats the version.

## Findings, by weight

1. **The project's record part takes one service. [V] Before snapshots.**
   - `services/project/src/record_part.rs:48-80` answers `E_BUSY` to a second tag, which callers read as "call again".
   - The tag, the event numbers and the externs are hand-copied in `services/fx/src/project_part/project_link.rs:11-14,59-101`.
   - Snapshots, machines' values and "fx can leave" each need a second part.
   - Smallest change, at the second user: the part calls go through the core as project-scope settings do, tags are declared once in project's manifest, and `RecordPart` is keyed by tag.
2. **The core's interface names each kind. [V] With the first filter step.**
   - `runtime/core/abi/src/declared.rs:27-48` and `runtime/core/abi/src/core_api.rs:295-301`.
   - Hand lists remain in `packages/workbench-core/src/modules/module-path.ts:5-14` and `tools/generators/module/module-kind.ts:2`.
   - Smallest change: one `declared(kind, ..)` method (the import is already one) and one kind table in `sdk/decl` with scope and folder columns; the lists are generated.
3. **An SDK call costs 5 to 6 places and two shared lines. [V] Before MIDI.**
   - Every additive PR appends to `order.toml` and bumps `sdk/decl/version.toml:19`, so open PRs collide.
   - Smallest change: `patchkit gen` appends the order and writes `since`; the `import_table!` row and the re-export come from the declaration.
4. **`runtime-areas.json` is a hand list of files. [V] Later, the largest hotspot.** `tools/nx/runtime-areas.json:17-44`. Smallest change: a crate declares itself host-proven in its own `project.json`.
5. **Core tests link service crates. [V] Later.** `runtime/core/src/rs/src/package/handlers.rs:26-60`. Smallest change: each seam's assembly test moves beside its service.
6. **`sequencer` repeats 20 firmware names for each of three objects. [V] Later.** `services/sequencer/dks/module.toml:50-142`. A firmware value costs 6 places against 3. Smallest change: one extern list shared by the objects.
7. **A module manifest repeats facts. [V] With the SDK break.** `sdk/templates/machine/module.toml:5-6,11,15-17,23-24`. Table order as DSP word order is only a comment [I]. Smallest change: the packer derives `ports` and the kind.
8. **`callback_order` is a global order kept in seven manifests. [V] Before MIDI.** `sdk/decl/services.toml:88-89`. Smallest change: the template states what the number decides.
9. **The common module suite does not exist. [V] Before filters.** Only its plan is there. Smallest change: one host contract over every packed module (load, unload, reload, every knob found, set and read).
10. **Open ratchets a new service can copy. [V] Later.** `_for_test` in `services/machines/src/machines.rs`; READMEs of machines and samples; pools of shortcuts.

## Rule 3

One real call exists: fx to project, one file, behind a trait [V]. No service crate depends on another [V]. The core names no service in product code [V]. So `docs/ARCHITECTURE.md` should say "one listed exception until finding 1".

## Tests

- **Files per level [V]:** unit 1,471 (792 Rust, 679 TypeScript); integration 218; device 159. Test cases were not counted.
- **Contract suite:** all seven services have `tests/contract.rs`.
- **No test:** finding 9.
- **Device without need [I]:** rows and pools in `runtime/core/tests/reload/reload-bookkeeping.device.test.ts:29-32`.

## The plan: keep or cut

- **Resources, step 3:** keep only `midi.mappings` as the 6.2 test. **Cut track claims:** the service already names the holder.
- **`machines` able to leave:** cut. It needs flashed code, against rule 1.
- **`project` able to leave:** keep only the packer-inferred need.
- **A module depends on the contract, not a file:** cut until a call must move.
- **No flash for a version number:** keep and raise.

## Do not change

- Tables with one reader.
- `Stores` naming no service.
- The one resource declaration.
- The service suite and its single case list.
- The `ProjectLink` trait.
- Generated `surface.toml`.
- One owner for leaving.

## Order and conflicts

3 and 8, then MIDI, then 1 with snapshots, then 2 and 9 with filters. 3 edits `sdkgen.rs`, so it lands alone. 2 belongs to the filters lane.

## To decide

1. Tool-written versions and `since`: recommend yes.
2. When to spend the flash that ends version flashes.
3. The three cuts above.
4. The record part through the core: recommend at the second user (rebuilds every service).

