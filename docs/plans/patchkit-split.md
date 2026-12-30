# Patchkit crate split

Status: proposal, 2026-12-14. Marks: [D] read once in the tree, [O] open or not verified. Nothing here is [V].

Limits of this scout: no `grep`, `wc`, `cargo` or `gh`. Line counts come from `git diff --numstat` against the root commit. "Who uses X" comes from `git diff -G"crate::X"` (a file list). Forward edges come from the `use` header of each top-level file. Inline `crate::` paths in bodies were listed only for `module.rs` (to line 567), `sdkgen.rs`, and single edges in `apply.rs`, `dkm.rs`, `build/mod.rs`. The graph is therefore [D] with gaps; phase 0 closes them.

## 1. Current structure

`packages/patchkit` is one lib (`rlib` + `cdylib`, `Cargo.toml:14`) and one bin: about 64,000 Rust lines in `src/`, 78 top-level modules (`src/lib.rs:8-98`), and 60 integration test files.

### Sizes by concern (lines, inline tests included) [D]

| Group | Modules | Lines |
| --- | --- | --- |
| Firmware image | `error` 70, `aplib` 679, `syx` 343, `devdata` 973, `firmware` 178, `dsp` 222, `bootrom` 258, `record` 204, `boot_fill` 224, `flash_rpc` 986, `port` 181 | 4,300 |
| Objects | `dko` 12, `link` 374, `objdiff` 909, `owners` 309, `protect` 508, `objstore` 367, `addrmap` 617 | 3,100 |
| Contract and declarations | `sdkgen` 4,336 with `sdkgen/`, `service_*` 874, `catalogue` 367, `fwnames` 199, `stock_keys` 316, `shortcut_decl` 525, `platform_tables` 502, `expr` 404, `tail_text` 93, `registration_floor` 80 | 7,700 |
| Build | `build/*` (largest: `sharc_obj` 1,690, `workbench/` 1,689, `wire/` 1,238, `cf` 943, `mod` 929, `rust` 853) | 9,700 |
| Module and pack | `module` 2,430, `typed` 1,103, `prim` 1,460, `relocator` 387, `register` 1,451, `dkm` 2,695, `dkmdsp` 1,539, `major3` 780, `peer_voice` 816, `pack` 821, `portfile` 1,370, `fwgen` 2,469, `dkmod/` 1,070, `syspkg` 643, `dkmsynth` 543, `services` 196, `header_decode` 214, `module_summary` 116, `dkm_identity` 111 | 20,200 |
| Apply and flash | `apply` 3,307, `verify` 541, `imageid` 126, `preflight` 336, `dspscan` 309, `explain` 218, `live` 536, `flash` 997, `fixture_card` 104 | 6,500 |
| Generators | `devgen` 3,862, `modgen` 300, `abigen` 686, `service_registry` 160, `row_layout` 128 | 5,100 |
| CLI in the lib | `svccheck` 1,411, `size_cli` 761, `coverage_cli` 284, `records_cli` 228, `budget_cli` 117, `catalog_check` 115, `wire_cli` 61, `record_rules` 68, `uses` 225, `fit` 371 | 3,600 |
| wasm | `wasm` 833 | 800 |
| Bin (already its own target) | `main` 1,537, `flash_cli` 2,157, `storedump` 618, `build_cli` 373, `workbench_cli` 65 (`main.rs:11-18`) | 4,750 |

### Dependency facts [D]

- `error` is used by about 100 files through `use crate::error::*` and the `err!` macro (`error.rs:3-5`, `lib.rs:7`).
- The firmware group has no reference to a module whose name starts outside `[abdefrs]`; the one hit is a doc comment (`devdata.rs:56`).
- `sdkgen` sits low. Its users are `abigen`, `apply`, `build/workbench/{generated,schema}`, `catalog_check`, `coverage_cli`, `devgen`, `dkm`, `module`, `pack`, `prim`, `register`, `registration_floor`, `stock_keys`, `svccheck`. They call accessors of the embedded contract: `limits_max` (`sdkgen.rs:920`), `embedded_runtime` (`:1111`), the `*_runtime` functions (`:1077-1109`), `provider_services` and `provided_exports` (`:2225-2264`). The same file holds the private `Sdk` model (`:114-137`) and the renderers.
- `build` sits below `module`: `Library` builds stale objects through `crate::build::load_object`, `read_cached_object`, `ModuleToml` and `toolchain::Env` (`module.rs:1649-1701`, `:1741`, `:1818`).
- Users of `module`: `apply`, `build/mod`, `catalog_check`, `devgen`, `dkm`, `fixture_card`, `flash`, `major3`, `modgen`, `module_summary`, `pack`, `portfile`, `prim`, `row_layout`, `services`, `size_cli`, `svccheck`, `typed`, `verify`, `wasm`.
- Users of `dkm`: `coverage_cli`, `dkm_identity`, `dkmsynth`, `flash`, `header_decode`, `major3`, `module`, `pack`, `portfile`, `services`, `syspkg`, `wasm`.
- Users of `typed`: `catalog_check`, `devgen`, `dkmdsp`, `dkmsynth`, `flash`, `major3`, `modgen`, `module`, `prim`, `register`, `wasm`.

### Cycles

Inside one would-be crate (harmless for the split):

- `module` ↔ `typed` (`module.rs:11,53-61`; `typed.rs:15`).
- `module` ↔ `dkm` (`module.rs:333,522,545,567` use `dkm::{Provided, DspFill}`; `dkm.rs:312,479` use `module::PayloadBody`).
- `prim` ↔ `relocator` (`prim.rs:9`; `relocator.rs:22`).

Across would-be crates (thin, each one item):

- S1: `build/mod.rs:765` reads `crate::module::REPO_MODULE_ROOTS`. This is the only `crate::module` reference in that file; other `build/*` files have none.
- S2: `sdkgen.rs:2234` reads `crate::portfile::PORT_SERVICE`.
- S3: `apply.rs:1448` calls `crate::devgen::check_needed_when`. This is the only `devgen` reference in `apply.rs`; its helpers are [O].
- S4: `sdkgen.rs:3030` uses `crate::catalogue::{CorePool, PlatformTable, Sources}` (a renderer; it resolves when the renderers move up).
- [O] `fwgen.rs` has a grouped `use crate::{...}` that was not read; `portfile.rs:26` needs `fwgen::{HookDecl, service_decls}`.

### Change frequency, 14 days, non-merge commits per file [D]

- `sdkgen.rs` 19 (22 with `sdkgen/`), `main.rs` 15, `apply.rs` 11, `devgen.rs` 8.
- `dkm.rs`, `module.rs`, `wasm.rs` 7 each.
- `major3`, `port`, `lib.rs`, `Cargo.toml` 6 each.
- `build/mod`, `abigen`, `addrmap`, `devdata` 5 each.
- `build/cf`, `build/rust`, `pack`, `register`, `prim`, `portfile`, `fit`, `svccheck`, `modgen`, `dkmdsp` 3 each.

The commit subjects are runtime features that change the contract and its users together (for example `94f261dd3`, `6db16dd02`, `4275e1632`). Many commits therefore touch several layers at once.

## 2. Consumers and build variants

### Consumers [D]

| Crate | Features | Uses |
| --- | --- | --- |
| `digi-engine` (`packages/emulator/engine/Cargo.toml:34-35`) | none; also `patchkit-src-id` | `apply`, `devdata`, `firmware`, `module::Library`, `port`, `verify`, `syx` (`runtime_patch.rs:14,43`); `flash::image_from_flash` (`engine/flash_boot.rs:18`); `firmware`, `devdata` (`load_offers.rs:21-25`) |
| `elektron-native-boot` (`boot/Cargo.toml:32`) | none | `src/runtime.rs`, `tests/patched_boot.rs` [O: not read] |
| `digi-control` (`control/Cargo.toml:36`) | none | only `tests/ui_session.rs` names `patchkit::` |
| `digiemu-desktop` (`apps/desktop/src-tauri/Cargo.toml:53`) | none | `flash::prepare_in_repo`, `syspkg` (`firmware.rs:5,25`); `library.rs`, `main.rs`, `dsp_quality.rs` [O] |
| `dsp-quality` (`Cargo.toml:12`) | none | `module::library_with` (`source.rs:7`); `build::sharc`, `build::sharc_obj`, `error` (`placement.rs:3-7`) |
| `dsp-fixture` (`Cargo.toml:20`) | none | `fixture_card`, `module`, `services` (`prepare.rs:8-10`) |

- No consumer names a `*gen` module (the `-G` query over all six came back empty).
- No consumer enables `record-rules`. Only the CLI build and patchkit's own tests do (`tools/nx/cargo.mjs:36`, `:491`).

### Variants that compile the lib [D]

1. CLI: `cargo build -p patchkit --features record-rules --release --target-dir dist/cargo` (`cargo.mjs:36`).
2. Unit tests: `nextest -p patchkit --lib --features record-rules --release --target-dir dist/cargo-tests` (`cargo.mjs:621`).
3. Integration tests: `nextest -p patchkit --bins --test '*' --features record-rules --release` in the rust-env target dir (`cargo.mjs:654`). The lib is built again and linked into 60 test binaries.
4. wasm32: `cargo build --release --lib -p patchkit -p dkupload -p dksample --target wasm32-unknown-unknown` (`tools/nx/wasm.mjs:194-207,252`).
5. PGO daemons, `sharc,play` (`emud-key.mjs:86-87`; `cargo.mjs:279`).
6. `daemon-nodsp`, variant `cfprof` (`cargo.mjs:305`).
7. Desktop (dev profile), `dsp-quality`, `dsp-fixture`, and the emulator crates' own tests.
8. `rust-clippy` for patchkit and every dependent (`cargo.mjs:675-681`).

- [O] No host-dkrt variant of patchkit itself was found.
- Release builds have `incremental = false` (`Cargo.toml:82`), so every edit is a full crate compile in each variant.

### What can be dropped or unified

- **`record-rules` as a feature.** It gates `record_rules.rs` (`lib.rs:67-68`), half of `records_cli.rs` (`:18`, `:48`), one check of `catalog_check.rs`, and forwards to `patchkit-src-id` (`Cargo.toml:80`; `patchkit-src-id/build.rs:125`). Put those pieces in the top CLI crate with `dk-service-rules` as a plain non-wasm dependency. Every library crate then has one feature set, so variants 1 to 3 and 6 can share artifacts where flags match ([O]: flag equality across the three target dirs).
- **The native cdylib.** `crate-type = ["rlib", "cdylib"]` (`Cargo.toml:14`) produces a dynamic library of the whole crate in native builds too. A `patchkit-wasm` crate that is the only cdylib removes it.
- **`patchkit-src-id`.** It roots at `../patchkit` (`build.rs:64-69`). Root it at the crate the engine links (`patchkit-apply`) and drop its feature.

## 3. Proposed crates

Siblings under `packages/`, as `patchkit-src-id` and `dkports` are. The same depth keeps every relative path unchanged, for example `include_str!("../../../devices/cycle-factors.json")` (`budget_cli.rs:11`), `CARGO_MANIFEST_DIR/../../devices` (`build.rs:11`) and `root()` in the tests (`tests/repack.rs:13`).

```text
patchkit-firmware
  ├─ patchkit-object
  └─ patchkit-contract
        └─ patchkit-build              (also on object)
              └─ patchkit-module
                    ├─ patchkit-apply
                    └─ patchkit-gen
                          └─ patchkit      (CLI bin, facade lib; also on apply)
patchkit-wasm                          (on apply, module, build)
```

| Crate | Owns | Lines | Share | 14-day heat |
| --- | --- | --- | --- | --- |
| `patchkit-firmware` | the image container, device facts, `Error`; `build.rs` moves here | 4,300 | 7% | low (`devdata` 5) |
| `patchkit-object` | relocatable objects: link, compare, owners, store, address map | 3,100 | 5% | low |
| `patchkit-contract` | the SDK contract and the declarations of services, shortcuts, tables; `sdkgen` whole in phase 2, model only after phase 3 | 7,700 | 12% | high |
| `patchkit-build` | module sources to objects; carries the Selache, protox, gimli and object dependencies | 9,700 | 15% | medium |
| `patchkit-module` | manifest, library, typed sections, the packed file, port file, system package | 20,200 | 32% | medium |
| `patchkit-apply` | patch, verify, preflight, flash, live diff | 6,500 | 10% | medium |
| `patchkit-gen` | the files `patchkit gen` writes | 5,100 | 8% | medium |
| `patchkit-wasm` | the C ABI for the browser | 800 | 1% | medium |
| `patchkit` | the bin, the CLI command modules, `record_rules`, facade re-exports | 3,600 + 4,750 bin | 13% | high (bin) |

How the move stays pure:

- Each crate's `lib.rs` holds docs, `mod` lines, `pub use`, and `pub(crate) use patchkit_firmware::{error, devdata, ...}` so that `crate::error::*` and `crate::dko::Dko` in moved files resolve unchanged.
- `err!` gets `#[macro_export]`, and each crate has `#[macro_use] extern crate patchkit_firmware` ([O] until compiled).
- The top `patchkit` lib re-exports every module under its old path, so the 60 files in `tests/` and outside tools compile unchanged.
- Emulator, desktop and DSP crates depend on `patchkit-apply`, `patchkit-module` and `patchkit-build` directly. This is where the daemon payoff comes from.

Seams to move first, inside the current crate, each one item with a `pub use` left behind:

- S1: `REPO_MODULE_ROOTS` to `build`.
- S2: `PORT_SERVICE` to `fwnames`.
- S3: `check_needed_when` out of `devgen` to beside `module`. Fallback: `devgen` lives in `patchkit-apply` in phase 2.
- S4: `catalogue` stays in `patchkit-contract` until phase 3.
- S5: group the `record-rules` pieces.

### Where the code misses the design bar (follow-ups, not part of the move)

- **Public fields:** `Firmware` (`firmware.rs:18-28`), `Plan` (`apply.rs:22-69`), `Manifest` (`module.rs:8-60`), `Error(pub String)` (`error.rs:9`), `DeviceInfo` (`devdata.rs:13-40`).
- **Files holding several concepts:**
  - `sdkgen.rs`: model, accessors and renderers.
  - `module.rs`: manifest model plus filesystem scan and on-demand build (`:1522-1822`).
  - `devgen.rs` 3,862, `apply.rs` 3,050, `dkm.rs` 2,695, `fwgen.rs` 2,469.
  - Six more files over 1,300 lines.
- **`error.rs`** also holds `hex`, `unhex`, `sha256_hex` (`:46-70`).
- **CLI in the library:** the `*_cli.rs` modules and `dkmod/cli.rs` (`dkmod/mod.rs:8-17`).
- **Names that are not concept nouns:** `prim` (a list of primitives P1 to P6, `prim.rs:1-4`), `major3`, `typed`.
- **Inline test module:** `record_rules.rs:49-68`.
- **Accessors:** each calls `sdk_embedded()` (`sdkgen.rs:903-931`); whether that parse is cached is [O].
- **Oversized crate:** `patchkit-module` at 20,000 lines is two concepts (module, pack). The cut needs `Provided`, `DspFill` and `PayloadBody` moved.
- **Tests:** the integration tests belong to the crate that owns the code.
- **Re-imports:** the `pub(crate) use` lines should become real crate paths.

## 4. Payoff

Nothing was measured; the proxy is line share. Serde-heavy files (`module`, `typed`, `sdkgen`, `devgen`, `fwgen`) cost more per line.

An edit recompiles its crate and all dependents:

| Edit | Today | After phase 2 | After phase 3 |
| --- | --- | --- | --- |
| `sdkgen.rs` | 100% | 89% | renderer about 25%, model 89% |
| `main.rs` | bin only | bin only | bin only |
| `apply.rs` | 100% | 24% | 24% |
| `devgen.rs` | 100% | 20% with S3 | 20% |
| `dkm.rs`, `module.rs` | 100% | 62% | 62% |
| `wasm.rs` | 100% | 1% | 1% |
| `build/*` | 100% | 77% | 77% |
| `devdata.rs`, `devices/*.toml` | 100% | 100% | 100% |

- Weighted by the commit counts above, a lib edit recompiles about 50% after phase 2 and about 40% after phase 3.
- Commits that touch several layers get the worst row, so the gain shows in the inner loop more than per commit.
- Parallel crates (`object` beside `contract`; `apply`, `gen` and `wasm` side by side) shorten cold wall time; the amount is [O].

kache across lanes:

- A lane misses only from the lowest crate that differs.
- Lanes that differ in `gen`, `wasm`, `apply` or the CLI hit on up to two thirds of the lines.
- Lanes whose bases differ in `sdk/decl`, `devices/*.toml` or `sdkgen` still miss on about 90%, and that happens every day or two.

Daemons (inferred from the key design, not measured):

- `SOURCE_GLOBS` holds `packages/patchkit/**` (`emud-key.mjs:47`), so every patchkit edit makes a new daemon key.
- With the daemon closure reduced to the crates it links, edits to `devgen`, the renderers, `wasm`, `svccheck` and the CLI no longer rebuild `digi-emud`.

Confidence: medium that the split works as drawn, medium-low on the numbers.

## 5. Verification without long suites

- **(a) Moved lines and ledger.**
  - `moved-lines.mjs` matches removed and added lines as multisets over the whole diff and sets `use`, `mod` and visibility lines aside (`moved-lines.mjs:15-17`, `:85-96`).
  - With whole-file moves the residue is manifests, `lib.rs` docs, `#[macro_export]` and tooling. `--strict` cannot be literally green, so quote the residue in the PR.
  - It does not prove the code compiles the same.
  - Ledger before and after, with `--diff --map`: moved unit tests get new ids (`test-ledger.mjs:10-11`). Seconds.
- **(b) Output-byte equality: the main proof.** Build the CLI before and after, run both over the same inputs, compare bytes:
  - `gen --check` (`project.json:129`, about two seconds).
  - `build --check --tree runtime|services` (`:95`).
  - `patchkit:device-images`: `dist/bytes/images*.sha256` and `dist/bytes/images/` plans and address maps (`cargo.mjs:134-168`).
  - `port build --all` with and without `--with-test-hooks` (`project.json:174`, `:194`); `port verify`.
  - `pack-all` for every module and device (sha256 per line, `main.rs:58-59`).
  - `syspkg build` and `envelope`.
  - Narrow device keys follow exactly these bytes (`device-test-keys.mjs:107-112`, `:205-212`), so equal bytes replay device results.
  - The wasm binary will differ; prove it with the existing wasm host tests in `apps/web/tests/`.
- **(c) objdiff.**
  - `patchkit objdiff` compares ColdFire `.dko.json` objects (`objdiff.rs:1-15`), not host binaries.
  - A symbol diff of the host binary proves nothing: mangled names carry the crate name, and inlining changes at crate borders (no LTO in `Cargo.toml:79-82`).
  - Its only hint is speed, so time one `apply` before and after.
- **(d) Tests.** Run the unit tests of each new crate once (this also proves the `cfg(test)` paths) and the integration tests once at the end through the gate.

Keys:

- The patchkit test key lists file paths (`patchkit-key.mjs:104-131`), and the daemon key hashes files by name (`emud-key.mjs:200-210`). Both change once.
- The guest key includes the crate closure text (`emud-key.mjs:317-345`, `:376`), so every device test re-keys once. Land the split with a change that re-keys the engine anyway.
- Tooling that must change:
  - `SOURCE_GLOBS` and `DAEMON_BUILD_SOURCES` together (`emud-key.mjs:32-67`; `cargo.mjs:195-226`).
  - `TEST_KEY_EXCLUDED` and the skip-by-name in `patchkitOnlyDirs` (`emud-key.mjs:99`, `:270-279`).
  - `LIB_TESTS` and `COMPILE_SOURCE` per crate (`cargo.mjs:469-507`).
  - `wasm.mjs:252`.
  - The 32 files that hard-code `packages/patchkit/src`, including the device-literals, clippy and inline-tests baselines.
- [O] Whether any module `source_sha256` reads a patchkit path. The `rust-demo` and `synth-decl` manifests mention one; `objects-check` shows it at once.

## 6. Phases

| Phase | Content | Days |
| --- | --- | --- |
| 0 | `cargo build --timings` once; full `crate::` reference listing to confirm the DAG; source-hash check; capture the before outputs and ledger | 0.5 |
| 1 | Seams S1 to S5 inside the current crate | 0.5 to 1 |
| 2 | Whole-file moves, manifests, facade, consumers retargeted, key and gate tooling, proof set | 2 to 3 |
| 3 | Cut `sdkgen` into model and renderers (item-level; coordinate with the SDK owner); optional module/pack cut | 1 to 2 |

Phases 0 to 2 are one PR with ordered commits; phase 3 is its own PR.

Risks:

- More back-edges than the six found.
- The one-time device re-key.
- Rebase friction on `Cargo.toml`, `lib.rs` and the seam items. Whole-file moves follow git renames.

Open branches that touch patchkit sources (from `git log --remotes --not origin/main`; check with `gh pr list` and `gh pr view N --json files`):

- `fix/library-services`
- `feat/st-heap-glyph-chain` (holds `chore(patchkit): cargo fmt`; land it first)
- `feat/peer-lifecycle`
- `feat/peer-events`
- `feat/signal-chain-model`
- `feat/sequencer-phase0`
- Local lanes are not visible from here.

Phase 2 needs a merge window of about half a day with patchkit frozen.

## Decisions for Em

1. **Go, and when.** Recommend yes, after the fmt branch lands and together with an engine change.
2. **Sibling crates or nested under `packages/patchkit/`.** Recommend siblings: relative paths stay, key globs change.
3. **Drop the feature `record-rules`.** Recommend yes.
4. **Consumers leave the facade in phase 2.** Recommend yes: it carries the daemon gain and costs the key-rule change.
5. **Phase 3: public fields on the contract model, or accessor methods.** Accessors fit the no-`pub`-fields rule but are not a pure move.
6. **Accept one full device re-key.**

## Conflicts between items

- Pure move against the cross-crate back-edges: five item moves are needed first.
- Facade (stable keys) against consumers on narrow crates (payoff).
- The `lib.rs` rule against the `pub(crate) use` re-imports that keep moved lines unchanged.
