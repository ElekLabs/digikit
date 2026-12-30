# SDK versioning by service

Status: agreed 2026-12-04 (Em); replaces the import-hash draft. The loader, packer, `since` remap and runtime MINOR 0.17.0 (section 5 items 3 to 7, section 6) are built; the bump check and baselines were built before. Marks: **[D]** read in this tree (reference given), **[O]** open or a guess.

A breaking change in one service should refuse only the modules that use that service. This plan gives each service a semantic version with manual bumps, Cargo-style in 0.x (0.MINOR breaks, PATCH adds). The runtime version keeps only what the runtime itself serves. No import hashing.

## 1. Problem

A packed `.dkm` records one runtime version at header word 0x30. The loader accepts it only when MAJOR and MINOR equal the runtime's and PATCH is at most the runtime's; else `E_CONTRACT` [D: sdk/sdk.toml:8-18, runtime/core/src/rs/abi/src/runtime_state.rs]. `[runtime] table` is raised at every MINOR, so a MINOR bump refuses every packed module.

The trigger is the rename `dk_machine_param_set_glyph` to `dk_machine_param_set_row` (constants `DK_GLYPH_*` to `DK_ROW_*`). The import belongs to the machines service [D: sdk/sdk.toml:922, service = "machines"]. It costs a 0.MINOR and a repack of every machine, effect, fixture and service file, though only machines that call the builder are affected (today `modules/machine/digikit/shot` [D: grep of modules/ and sdk/include]).

## 2. What exists and the gaps

Per-service needs and provider versions already exist.

| Piece | Where |
| --- | --- |
| Provider version: `[module].version` of the service file, packed as PROVIDES and the header version word | [D: services/*/dks/module.toml; packages/patchkit/src/dkm.rs, `emit`, H_VERSION] |
| Need: one per service among a module's imports, `min_version` = newest `since` of those imports, plus a hard need per record kind the module declares | [D: dkm.rs `needs_of_imports`, `record_kind_needs`] |
| Acceptance: provider owns the service, `version >= minimum`, same major (`>> 16`) | [D: runtime/core/src/rs/src/package/loader/check.rs:208-226] |
| Service versions today | machines 0.8.2, samples 0.8.3, fx 0.9.0, lfo 0.9.0, shortcuts 0.10.5, project 0.13.6 [D: services/*/dks/module.toml:3-4] |

Gaps:

| Gap | Detail |
| --- | --- |
| Mixed scales | `since` is a runtime version, `min_version` copies it, and the loader compares it with the provider's own service version [D: sdk.toml `since`; dkm.rs `needs_of_imports`; check.rs:218]. Today it only works because the machines, fx and samples imports are all `since = "0.7.0"` and the providers are at least 0.8 [D: sdk.toml scan]. project imports (0.11.0 to 0.13.6) match the project service's version by hand [D: services/project/dks/module.toml:3]. A latent bug. |
| 0.x major compare | `version >> 16 == minimum >> 16` makes 0.8 and 0.9 compatible. In 0.x a MINOR may break, so the check is too weak for a service. |
| Global floor | Word 0x30 is `max(needed_runtime, [runtime] table, registration floor, declared floor)` [D: dkm.rs `emit` ~1144-1148]. The `table` term forces every module, even one that links no runtime import, to the current MINOR. This is the cause of section 1. |
| No bump check | Nothing compares a service's imports with its version. Machines has stayed at 0.8.2 since the E8 move (7fc7827b5) [D: git log -S on services/machines] and never refused a module; every service import is still `since` 0.7.0, so `since` was set at S3 for all, then by hand per later import. |

## 3. Versioned surfaces

Imports served by the runtime image are the 63 `runtime`, 23 `ui`, 10 `usb_bulk`, 3 `input`, 2 `dsp_link` and 2 `sdhc_large` imports (`provided = false`). Imports served by a `.dks` are 12 `machines`, 9 `samples`, 6 `project`, 5 `fx`, 1 `shortcuts` and 2 `svc-test` (`provided = true`) [D: sdk/sdk.toml scan; docs/design manifest.rs ~228-238 not re-read, [O]]. Only the second group can be versioned per service today. Every machine module calls `dk_machine_add` and every fx module `dk_fx_add` [D: grep modules/machine: 6 of 6], so each needs its service by import.

| Surface | What it covers | Owner | Bumped by |
| --- | --- | --- | --- |
| runtime | The `runtime`, `ui`, `usb_bulk`, `input`, `dsp_link`, `sdhc_large` imports served by the image | `[runtime].version` | The change author, with `nx release version` (group `runtime`) |
| each service (machines, fx, samples, project, shortcuts, lfo) | Its imports and record kinds, and the structs it owns | `[module].version` in `services/<svc>/dks/module.toml` | Its author, with `nx release version --projects=ID` |
| `.dkm` format | Header layout, table version, PART tags | `format` in the header (word 0x04) | The runtime MINOR; refuses all modules (`E_FORMAT`) |
| service file format | `svc_abi` fingerprint, PART tags, processor part | runtime | Runtime MINOR, fingerprint stays `E_SVC_ABI` |
| store | Stored record layout | its own number in the store | Out of scope; unchanged |
| SysEx | `[protocol] version` | `sdk/sdk.toml` | Unchanged, `E_PROTO` |

Structs (point a). `dk_machine_desc`, `dk_voice_in`, `dk_fx_desc`, `dk_fx_in` and the DSP contract `sdk/dsp/contract/dk_machine.inc` and `dk_fx.inc` are generated from `[machine]` and `[fx]` of sdk.toml, with the contract word `DK_MACHINE_V1` / `DK_FX_V1` (low byte) in the desc [D: sdk.toml `[machine]`, `[fx]` consts; sdk/include/dk/machines/gen/machine.h]. Appends such as `track`, `out_r`, `gate` are recorded only in comments as "contract 1.1, 1.2, 1.6". Since every machine module needs the machines service and every effect the fx service, the structs can belong to those services: `[machine]` to machines, `[fx]` to fx. A layout change then bumps the owning service MINOR; an append is a PATCH. The contract word stays at 1 as the DSP-side guard [O: whether the loader also checks it; unchanged today].

Which feeds the runtime version (point b): the registration floor is `query_export`, `registers_service`, `processor_part` of the service file, each mapped to a minimum runtime [D: packages/patchkit/src/registration_floor.rs]; the declared floor is the `[runtime]` keys `workbench_typed` and `workbench_queries` [D: sdk.toml:9-14]. All of these are things only the runtime parses, so they stay on the runtime version. `svc_abi` is a service-file fingerprint, not a version [D: dkm.rs `svc_abi`].

## 4. Rules

In 0.x, per surface:

| Change | Version |
| --- | --- |
| New import, appended struct field, new constant, new record kind | PATCH |
| Import renamed, removed or signature changed; struct layout change; record length change; meaning change with the same name | MINOR |
| Runtime: a format, store or SysEx break, a runtime-served import changed or removed, a new header tag | MINOR |

A module is accepted when each service it needs has a provider with the same MAJOR and MINOR and a PATCH at least the module's minimum. At 1.0 the compare becomes standard semver: same MAJOR, provider at least the minimum; a MINOR then only adds, and a break is a MAJOR. A service reaches 1.0 on its own [O].

## 5. Changes

1. **Nx Release stays the one tool that bumps and records versions** (manual bump). Services are not in a release group today: `tools/nx/modules.mjs:150` tags `release-module` only when the category is not `core`, and every service is category `core` [D: services/machines/dks/module.toml; nx.json "release"]. Add the services (`role = "service"`) to a new independent `services` release group; the `core` category exclusion for content modules stays untouched. The custom version actions already edit one quoted `version` scalar and need no change for this [D: tools/nx/release-version-actions.cjs]. [O: how the project is named, since a service has no `project.json`.]
2. **Binary compatibility is our own code.** Nx records versions; the packer writes them and the loader decides. Nothing in Nx can do that.
3. **Remap `since` to service versions (one time).** For each provided import, `since` becomes the version of the service that added it. All current service imports become the service's version at the migration, or a floor of 0.x.0 where the history shows an older addition [O]. `since` of runtime-served imports stays a runtime version.
4. **Loader compare.** `check.rs` accepts when `version >> 8 == minimum >> 8` (MAJOR and MINOR equal) and `version >= minimum`, in 0.x. At MAJOR at least 1: `version >> 16 == minimum >> 16`.
5. **`needed_runtime` counts only runtime-served imports** (`provided = false`) and registration facts; service imports no longer feed word 0x30.
6. **Drop the forced `table` floor for modules that need only services.** They keep `format` and their needs. A module that links no runtime import writes 0 at 0x30 and is accepted by any runtime with the same format. The loader gate `runtime_accepts` keeps its rule for nonzero words (same MAJOR and MINOR, PATCH at most) [D: abi/src/image.rs:61-65, runtime_state.rs:70-73]. [O: whether a format check needs its own word; word 0x04 exists].
7. **Struct ownership** as in section 3: move `[machine]` and `[fx]` notes to the owning service and replace "contract 1.x" comments with the service version that added the field.
8. **Bump-check gate command.** `node tools/nx/service-versions.mjs`, an Nx target of ours run by `lint`. For each service it compares its sdk.toml imports (name, signature, record kinds) with a committed baseline. Failure: an import changed or removed without a MINOR bump of the service; an import added without at least a PATCH. It also checks that each provided import's `since` is at most its service's version and on its scale (0.x: the service's MAJOR.MINOR; from 1.0: its MAJOR; a MINOR bump raises them to x.y.0 in the release version action, so every module of that service rebuilds) and that the baseline exists for each service.
9. **Baseline source: a committed per-service surface file (decided).** `services/<svc>/dks/surface.toml` lists the imports and kinds at the last bump. The release version actions refresh it when `nx release version` bumps that service, so bump and baseline move in one reviewable diff. Release tags are disabled (git tags, commits off [D: nx.json "release", docs/RELEASING.md]), and CI is a shallow checkout [D: memory, ci-environment], so a tag-based baseline would need tags created and fetched. Choose tags only if Em enables them.

## 6. Migration

- The next runtime MINOR switches the rule: loader compare, `needed_runtime`, remapped `since`, new word-0x30 semantics. Repack everything once.
- Old packed modules carry the old word 0x30 (current runtime MINOR floor) and the old minimum on the runtime scale. They are refused: a module built for the previous MINOR meets the new runtime and fails `E_CONTRACT`; the refusal text names the rule ("repack with the new runtime MINOR").
- After that, a service MINOR (for example the glyph rename as machines 0.9.0) refuses only modules whose need for `machines` is below it, and only the machines service file changes in what ships with the SDK. Modules that never call the renamed import still need `machines >= 0.8` and are refused too, because the need is per service, not per import [O: acceptable; finer per-import checks are what the dropped hash plan did].
- Docs: `docs/RELEASING.md` "Compatibility follow-up" becomes a link to this plan; the sdk.toml comment "There is no other version number" is rewritten.

## 7. Tests by level

| Level | Test | Asserts |
| --- | --- | --- |
| unit | Compatibility decision function (loader crate, host-testable) | Table of (need, provider version) to accept or `E_IMPORT`: 0.8.3 vs min 0.8.0 accepts, 0.9.0 vs min 0.8.0 refuses, 1.2 vs min 1.0 accepts |
| unit | `needed_runtime` and word 0x30 | A service-only module writes 0; a runtime import writes its `since` |
| unit | Bump-check decision (our logic) | Change without MINOR fails, add without PATCH fails, a bump with a refreshed baseline passes |
| integration | Pack and load fixtures across a service bump | A fixture packed against machines 0.8 loads with provider 0.8.5 and is refused with 0.9.0; a fixture that needs only `runtime` loads in both. Real packed bytes, real loader, no firmware |
| device | None required for the rule. One e2e only if Em wants a boot-level proof: a refused module and a loaded one in one boot, asserted on the runtime log event [O] |

No test of generated-file freshness or constants against themselves; those stay gate commands.

## 8. Cost, payoff, confidence, risks

**Cost [O]:** about 3 days. Packer and loader (1), `since` remap and struct ownership (0.5), bump-check script and baseline refresh in the version actions (1), service release group and docs (0.5), tests (0.5 inside).

**Payoff:** a change in one service repacks only the modules of that service; an unrelated runtime MINOR no longer refuses service-only modules. Highest while services change fast (project went 0.11 to 0.13.6 in three bumps [D: module.toml:3]).

**Confidence:** high on the loader and packer change (the per-service need path exists); medium on the baseline refresh in the version actions; medium on struct ownership, since the DSP contract files are generated from sdk.toml, not from a service.

| Risk | Detail |
| --- | --- |
| Manual bumps are forgotten | The gate catches change or removal without a MINOR; it cannot catch a semantic change with the same name. State the rule in the change table. |
| Per-service granularity | A rename in machines refuses all machine modules, not just the callers (section 6). Acceptable for 0.x, since machines are repacked together. |
| Mixed scale left behind | A `since` that is not remapped passes the loader by accident. The gate's `since <= service version` check catches it. |
| Core services stay out of Nx today | The `core` category exclusion exists for a reason [O: not found in history; check before changing]. |
| Runtime-served surfaces stay coarse | `ui` or `usb_bulk` changes still refuse everything that links them, and their consumers by runtime MINOR. Splitting them is a later step [O]. |

## 9. Decisions (Em, 2026-12-04)

1. Per-service needs only; no per-import minimums.
2. Baseline: a committed `services/<svc>/dks/surface.toml` per service, refreshed by the release version actions when the service is bumped; git tags stay disabled.
3. Services go into a new independent `services` release group (the `core` category exclusion for content modules stays untouched).
4. The machines service owns `[machine]`, `dk_machine_desc`, `dk_voice_in` and the machine DSP contract; the fx service owns `[fx]` and `dk_fx_desc`; the contract words stay 1.
5. Runtime-served imports (`ui`, `usb_bulk`, `input`, `dsp_link`, `sdhc_large` and the runtime's own) stay on the runtime version for now.
6. The switch is the next runtime MINOR; the builder rename `dk_machine_param_set_glyph` -> `dk_machine_param_set_row` follows as machines 0.9.0.

## 10. `next`, and what is open for service versions

Built (agreed 2026-12-29, two hand-edited places for a new call): a call that the runtime serves may say `since = "next"`. It reads as `[runtime] version`; `nx release version` of the group `runtime` writes the new number in its place. So a PR that adds such a call does not edit `version.toml`, and the number moves once for a release or a flash, by a tool. A runtime without the call refuses the module with `E_IMPORT` and the name, also when its version number is the same.

**[O]** Services. A new call in a service file still edits `[module].version` (the `service-versions` check asks for a PATCH), writes `since` and refreshes `surface.toml`, so two PRs that add a call to one service collide there. The same rule would work: allow `since = "next"` on a `provided` import, read it as the service's version, let the check accept such an addition without a bump, and have `nx release version` of the service write the number and `surface.toml`. It is not built because a user can see the difference: a card with an older service file of the same version passes the version check of a new module and then fails with `E_IMPORT` and the name, where today the message names the version. A Workbench install is not affected, because it compares file hashes. Em decides.
