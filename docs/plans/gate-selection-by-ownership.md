# Gate selection by ownership (plan, 2026-11-28)

Goal: a platform change runs the tests that own it, plus smoke. It does not run every device half.
Em agreed to the direction on 2026-11-28.
Commands and tiers: [testing](../TESTING.md). Earlier gate work: [test speed](test-speed.md), [test architecture](test-architecture.md).

## Problem

**[D]** PR #789 (core/input key table) changed one platform module and a generated port binding. The gate ran about 290 device tasks for about 1.5 h. The key path was already proven by unit, rig, assembly and one device test (shortcuts).

Two rules compound:

1. Every device test key holds the whole patched image. Narrow and merge keys both hash `dist/bytes/images-<device>.sha256` (`tools/nx/device-test-keys.mjs`: `MERGE_BYTES` at :135, narrow at :392, merge via `MERGE_OUTPUTS` at :145). Any platform byte makes every device half "affected".
2. A changed device file selects every affected half of that device (the plan prints "device files: every affected half of dn2 dt2"). Generated port bindings `ports/<dev>.toml` count as device files. #789 regenerated them from `ports/fw/input.toml`.

Rule 1 marks all halves. Rule 2 selects all of them. Ownership selection is bypassed: mechanism tests on fixtures belong to the mechanism, behaviour tests to their module (AGENTS.md "Checks").

## Model

- Mechanism tests on canonical fixtures prove platform and runtime features. The mechanism's project owns them.
- Behaviour tests prove their module. They do not re-prove the platform under them.
- Smoke (`gate-device-smoke`, 17 halves) proves every changed image still boots and the common paths work. It holds boot-restart, live, providers, machines equiv, settings-api, safe-mode, transfer-live and digikit-menu zero on DT2 and DN2, and card-guard on Syntakt.
- The milestone run (`mise run test -- --all-affected`) catches cross-effects.
- Caching stays "identical inputs, replay". Keys do not decide what is tested.

## Changes

1. **Platform area map.** Extend `tools/nx/runtime-areas.json` to every runtime/platform module. `classify` already matches globs outside `runtime/core`.
   - 11 modules have areas: dynfx, fx, input, introblank, plusdrive-write, sdhc-large, usb-bulk, usb-bulk-audio, platform, rows, dsp-voice.
   - Add expansion, health, card-guard, peer-image, sample-pool, dyndsp, dsp-link, ui and lfo-table.
   - An unclassified platform file fails `runtime-areas.mjs --check`, as for `runtime/core`.
2. **Port bindings select their users.** A change in `ports/fw/*.toml` or the generated `ports/<dev>.toml` selects the owners named in the changed declarations (`users = [...]`) plus the declaring platform area. It no longer selects every half of the device. Hand-edited `devices/*.toml` keeps today's rule, because device facts can reach anything.
3. **Behaviour tests stop hashing the whole image.** Their narrow and merge keys hold the image parts they load: their module's packs, and the runtime and platform objects the area map names for their subject. Mechanism tests and smoke keep the image hash.
   - **[O]** How to express "image parts a test loads". Per patch set hashes already exist in `images-<dev>.sha256` (`device-images.mjs:72,86`). Pick per-test subsets from the record's `devices` and its loaded modules.
4. **Docs.** AGENTS.md "Checks" and docs/TESTING.md ("Nx gate", "Runtime areas") state the rule.
5. **Selection tooling selects no device test.** A change confined to the gate's own selection files (`tools/nx/runtime-areas.json`, `runtime-areas.mjs`, `test-subset.mjs`, `device-owners.mjs`, `gate-context.mjs`, `port-entries.mjs` and `tools/nx/tests/**`; not `device-test-keys.mjs`, which defines the device test keys and selects normally) is proven by the selector unit tests (`workspace:test-host`, nx-selection) and a `mise run test:plan` replay of a recent PR. It selects no device test and no smoke. A test newly named in an area entry is not "changed" by that entry; it runs with the next change in its area.
   - Why: the first gate-ownership gate (2026-11-28) ran 21 device halves (~1 h under load) for a tools-only change that no device run can prove.
6. **Provenance-only objects select nothing.** A `*.dko.json` whose diff against the base is only the provenance fields `tools/nx/object-hash.mjs` strips (`source_sha256`, `toolchain.cflags`) is treated as unchanged by the area and ownership selection (`gateContext.provenanceOnly`); the edited source still selects its area.
   - Why: c40beb172 changed `package.dko.json` only in `source_sha256` and selected five package areas (~173 device tasks).

## Trade-off

A platform bug that only a module's behaviour test sees is caught at the milestone run, not per PR. This is gate policy B applied to the platform.

## Proof

- Replay #789 (base `e0f5eb1d8^1`, head `bf52df926`) with `mise run test:plan`.
  - Expected: core/input and core/services/shortcuts-tests on DT2 and DN2 (plus track-manager if it packs shortcuts), plus smoke.
  - Before: about 290 tasks.
- Unit tests for the selector rules in `tools/nx` over fixture file lists: `classify`, port-users selection, key composition.
- A mutation check: a deliberate break in core/input's walker still fails input-adapter or shortcuts in the gate.
- A tools/nx-only change plans zero device tasks.

## Size

About 1 day, medium-high confidence. One lane. It touches `tools/nx` and docs only.
