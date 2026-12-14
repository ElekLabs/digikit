# Python test triage (plan, 2026-11-02)

Status: triage done (read-only scouts, 2026-11-02); duplicate checks done; small deletions in the
first batch. Device-scenario migration not started.

## Why

The Python tools form one import cycle (finding 104), so Nx cannot select or cache Python tests by
owner. Most cross-owner imports and all expensive Python gate time come from the Python
device-testing stack: scenario runners, harness and proofs. Moving that stack to TypeScript deletes
it; the remaining Python tests stay as they are.

## Triage of the 253 Python test files (about 58 000 lines)

| Destination | Files | Lines | Content |
| --- | --- | --- | --- |
| Keep in Python | about 203 | about 53 000 | Python SHARC core, transpiler and generators (source of truth of the Rust core), hardware-measured facts, dev tools on the gate path, firmware and RE analysis, Python patchkit logic and in-process core integration tests |
| Move to TypeScript device tests | about 25 | about 3 000 | `tests/digikit` scenario wrappers (kinds: upload, settings, menu, safe/cut, equiv, roundtrip, debug/card/crash), smoke, `tests/emulator/test_coupled_patched.py`, `test_bootstrap.py`, `tests/control/test_runtime_load.py`, the device tests of `tests/control/test_digi_client.py`, patchkit boot tests (`test_patchkit_dkrt_boot.py`, `test_patchkit_dkrt_machine.py`, `test_patchkit_expansion.py`, `test_patchkit_rust.py`, `test_modcheck_device.py`), `tests/sharc/integration/test_sharc_golden.py` |
| Duplicates | 0 whole files | | Rust covers individual functions only; the Python transfer and protocol code (`tools/device/dkupload.py`, `dksettings.py`) duplicates Rust and TypeScript implementations, not just tests |
| Delete | 2 files and 2 functions | | `test_pk_proofs.py` (argv pins), freqshift `test_runtime_routing.py` (router), and the two functions whose assertions Rust repeats (`codec.rs` rebuild, `dkmdsp.rs` effect record) |

Kept after review: `test_pk_types.py` (type-number registry contract), `test_sharc_dsp_facts.py`
(59 values captured on hardware), `test_pcm_pin.py` (PCM pins need Em's approval).

## Order

1. Migrate the device scenarios family by family, as the FX work did: assertion ledger, TypeScript
   test on the shared helpers, proof on both devices, then delete the Python test, its scenario
   TOMLs and the runner code only it uses. Start with upload.
2. When the last Python consumer of `dkupload.py` and `dksettings.py` is gone, switch to the TypeScript or Rust implementation and
   delete the Python one with its tests.
3. Tests of pure analysis tools used by hand (for example `tests/sharc/analysis`, coldfire analysis,
   DSP analysis, probe tooling): proposed for deletion. A scout first separates them from tools that
   production code imports or mise build tasks run (those keep their tests).
4. Measure the Python tool graph again (finding 104) after steps 1 and 2.

## Migration status (2026-11-02)

TypeScript ports exist for upload (all but upload-rust), settings, roundtrip, equiv, card-safety,
card-small, debug-log (in `debug-module.test.ts`), debug-guard, crash-capture, safe-fault,
safe-late-fault and cut-selection. Shared helpers: `card-kit.ts` (cards, guest reads, mailbox),
`card-rig.ts` (one reusable card fixture with the common close checks), `write-safety.ts` (zero-copy
cards: a hard link to a shared base plus `overlay.bin`), `device-data.ts`, `fx-live.ts` (PCM).
Each file has a `runtimeAcceptance` record, and a module's device tests run with
`pnpm nx:pilot run <module-id>:test-device`. Proof state and open items:
[handover](../handovers/HANDOVER-2026-11-02-scenario-migration.md). The Python scenarios card-torn,
cut-selection and upload quick, ops, folders, stock, txfull, screenshot, playback, cut and clear-cut are
deleted (proven in TypeScript on DT2 and DN2, 2026-11-03). upload-rust stays in Python, and so do the
families not yet ported.

## Python integration tests out (2026-12-14)

Python files with integration-marked tests that duplicate or belong below Python are removed. Each
deleted assertion names its covering test; the rest is ported to the lowest level that sees it.

Ported to the SHARC-only rig (`runtime/platform/dsp-voice/tests/`):

| Removed | Now |
| --- | --- |
| `test_dsp_guard_contract.py` | `dsp-guard-contract.rig.test.ts` (contract guard, clamp, latched word, source track; both devices) |
| `test_dsp_voice_stereo.py` | `dsp-stereo-pair-machine.rig.test.ts` (the odd voice keeps R, guard on R, pair gate) |
| `test_dsp_voice_stereo_dn2.py` | `dsp-stereo-slot-machine.rig.test.ts` (R stage, stamp, cap, health word); its "private observer" refusal is the generic `conflicts.rs` "both claim" case |
| `test_dsp_voice_input.py` | `dsp-voice-input.rig.test.ts` (words and gate handed to a machine) |
| `test_dsp_voice.py` | an `it` in `dsp-voice.rig.test.ts` (no same-DAG store through an index register); the assembler's refusal is `sharc_legal.rs` and `dspscan.rs` |
| `test_sine.py` | `dsp-voice-wrapper-fallthrough.rig.test.ts` (DN2 fall-through; DT2 is `dsp-voice.rig.test.ts`) |

Ported to Rust: the loader's segment copy and bss zeroing, `packages/patchkit/tests/expansion_segments.rs`
(from `test_patchkit_expansion.py`).

Deleted with a named cover: `test_dkm_layout.py` (objects: module build checks, `tools/nx/module-build.mjs`; the
DSP section layout of the packed pluck is `modules/machine/digikit/pluck/tests/dkm-layout.integration.test.ts`), `test_patchkit.py` (codec: `codec.rs`
`rebuilding_a_stock_image_reproduces_it_byte_for_byte`; no-port refusal: `conflicts.rs` `a_patched_image_has_no_port`;
sections 2, 4, 8: `conflicts.rs` `sections_2_4_and_8_can_never_change`; the Python oracle comparisons were tooling),
`test_pk_prims.py` (`prims.rs` rows, section copy and hook tail), `test_pk_cf.py` (`build.rs` link and relocations),
`test_pk_sharc.py` (`sharc_obj.rs` tests), `test_fx_send.py` (the anchors against the image are
`test_pk_current.py`, the hook on the real image is the send-bus and track-send-pcm device tests of `services/fx/tests/send`; the send route is `fx-send.rig.test.ts`), the two integration tests of `test_patch_base.py`
(`packages/emulator/boot/tests/patched_boot.rs`), and the committed-objects test of `test_dyn_fx.py`.

Not covered by a Rust or TypeScript test after this change, and left for a later pass: running C compiled
for the ColdFire or the SHARC (adler32, bss across calls, a firmware call) on the core; a patched image's
`test/cf-demo` function and the expansion-region placement of the machine shims; the header, DSP-section
and DN2 pack assertions of `test_dyn_fx.py` (the file stays, minus its objects test; the Rust side belongs
in `packages/patchkit/tests` once its fixtures land).
