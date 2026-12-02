# Rust build cache trial: sccache, duplicated target dirs, incremental release

Marks: **[D]** measured once on a busy machine, **[O]** open. Nothing here changes a default build. Trial of 2026-12-02 at origin/main 920e2443a, Rust 1.98.1 (pinned in `mise.toml`), sccache 0.19.0 (mise's aqua build run by path; `mise.toml` untouched), Apple M-series, 16 cores.

## Result

- A fresh lane's cold Rust set costs about 3060 CPU-seconds (51 minutes of CPU, 18 minutes of wall at load 36 to 55) before it reaches `sharc-gen`. **[D]**
- Every cargo target dir compiles the crates again: a lane that has run a gate holds each registry crate in 1.7 (small lane) to 4.0 (full lane) profile dirs. **[D]**
- sccache saves 19% of CPU on a warm rebuild of the same lane path (2468 against 3056 CPU-seconds) and 6% on the cold fill. It does not help a new lane: a fresh path got 0 of 97 Rust hits, with and without `SCCACHE_BASEDIRS`. So it does not do what it was proposed for. **[D]**
- Incremental release cuts a one-line rebuild of the largest crate from 221 to 269 CPU-seconds (51 to 100 s wall) to 5.4 to 5.8 CPU-seconds (3.4 to 4.2 s wall), for 1.8 to 3.2 times the target dir. Emulator speed under incremental is not measured. **[D]**, **[O]**
- Recommendation: do not adopt sccache; offer incremental release as an opt-in environment switch for one lane's edit loop, after the instruction-count check; fewer target dirs is the cheaper lever (last section).

## Measurement conditions

Other sessions ran gates and builds throughout, so wall time is context only. CPU is user plus sys from `/usr/bin/time -l`. For the sccache runs the sccache server ran under `time -l` too (rustc runs as the server's child), and its CPU is added. Load and busy percent were read from `node tools/nx/status.mjs --json` before and after each stage: load 15 to 62, busy 21 to 100%. Builds ran under `nice -n 10`, one at a time, nothing took the benchlock. PGO builds (`-Cprofile-use`) and `--gen` builds (`sharc-gen`, the core libraries, `sharc-rig`) are out of the set: `sharc-gen` is a four-minute compile of one crate and would dominate every number.

## The cold lane set

Run in a fresh worktree (`tools/devtools/lane.sh bc-trial-a origin/main`; `out/`, firmware and the virtualenv are links), from the repository root, all `--release --locked --offline`:

| Stage | Command | What a gate builds from it |
| --- | --- | --- |
| s1 | `node tools/nx/rust-env.mjs -- cargo build -p patchkit --features record-rules --release --offline --locked --timings --target-dir dist/cargo` | the patchkit CLI target (`CLI.patchkit` in `tools/nx/cargo.mjs`) |
| s2 | `rustup run $RUST cargo nextest run --no-run -p <the HERMETIC crates without the two that link the core> --release --locked --offline --target-dir dist/cargo-tests` | the cached `rust-tests` of hermetic crates (one invocation; the gate runs one per crate, which unifies fewer features and costs more) |
| s3 | `node tools/nx/rust-env.mjs -- cargo nextest run --no-run -p <the 41 workspace members that do not depend on `sharc-gen`> --release --locked --offline` | host and uncached tests in `dist/native-target/nogen` |
| s4 | `node tools/nx/rust-env.mjs -- cargo build --release --locked --offline --timings -p digi-control -p digi-coupled` | the `digi-emud` and `coupled-run` hosts (`verify_build daemons` normally restores these from the shared store) |
| s3b | s3 without `-p patchkit` | s3 stops at `patchkit`'s integration tests (they need the crate's own features, which `LIB_TESTS` passes); s3b finishes the rest |

The crate lists are in the trial script's `NG` and `H` variables, which are `cargo metadata` output (members minus the reverse closure of `sharc-gen`) and `Object.keys(HERMETIC)` of `tools/nx/cargo.mjs`.

## Baseline (no wrapper)

| Stage | Crates compiled | CPU s | Wall s |
| --- | ---: | ---: | ---: |
| s1 | 101 | 523 | 197 |
| s2 | 92 | 601 | 223 |
| s3 (stopped at one test target) | 136 | 1319 | 356 |
| s4 | 13 | 290 | 114 |
| s3b | 2 | 323 | 183 |
| Total | 344 | 3056 | 1072 |

Peak resident set 2.2 GB (s3). Target dirs: `dist/cargo` 363 MB, `dist/cargo-tests` 378 MB, `nogen` 775 MB. Largest units (from `--timings`): `patchkit` lib 77 to 109 s, `prost-reflect` 38 s, `dkprof` 32 s, `patchkit` bin 19 s, `elektron-native-boot` 19 s, `digi-control` 18 s, `device-profile` 15 s, `regex-automata` 14 s.

## Duplication across target dirs

Counted from the fingerprint dirs and `deps/*.d` files of each profile dir (name and version from the source path). A unit is one compiled lib, bin or build script; the count also holds host and target variants, other feature sets and stale fingerprints left by earlier hashes in the same dir, so it overstates what one gate rebuilds. Profile dirs per crate is the cleaner figure.

| Lane | Profile dirs | Units | Unique crate and version | Factor | Registry crates: dirs per crate |
| --- | ---: | ---: | ---: | ---: | ---: |
| gate-throughput (`cargo`, `nogen`, `generic`) | 3 | 457 | 154 | 3.0 | 1.71 |
| package-from-need (`cargo`, `cargo-tests`, `nogen`, `prod`, `generic`, PGO and wasm variants) | 15 | 4518 | 399 | 11.3 | 4.04 |

`serde_core`, `serde_json`, `anyhow`, `quote` and `libc` are compiled 36 to 53 times in the second lane. That lane's `nogen` dir is 21 GB and `check-desktop-clean` 5.5 GB.

## sccache

Setup: `RUSTC_WRAPPER=<pinned sccache>`, `SCCACHE_DIR` in the clone's `.git`, `CARGO_INCREMENTAL=0`, server on its own port, the same five stages in lane bc-trial-b, then the target dirs deleted and the stages run again.

| Run | Client CPU s | Server CPU s | Total CPU s | Wall s | Rust hits / misses | Cache dir |
| --- | ---: | ---: | ---: | ---: | --- | --- |
| cold fill | 2192 | 681 | 2873 (-6% against 3056) | 839 | 67 / 264 (20%) | 173 MB |
| warm (target dirs deleted) | 2424 | 44 | 2468 (-19%) | 749 | 331 / 0 (100%) | |

The cacheable work is only part of the set: 494 calls were non-cacheable (343 with the reason `crate-type`, which I read as the test units, since they pass none; 105 binaries, 14 cdylibs, 11 proc-macros, 21 other). Those run in the client and are most of the CPU: s3 (test binaries) saved 11% warm, s1 (a library chain plus one binary) saved 46%. **[D]**

Sharing between lanes: patchkit's s1 in lanes at new paths (`bc-trial-c` with `SCCACHE_BASEDIRS` naming all four lanes, `bc-trial-d` without it) missed 97 of 97 Rust compiles, although lanes a and b had filled the cache with the same sources. Rebuilding in the same path hit (97 of 97 with the target dir name unchanged, 81 of 97 with another). So the cache pays only after a target dir is deleted in place, not for a new worktree, which is the cold-lane cost. Why paths enter the key is not verified; sccache's README describes `SCCACHE_BASEDIRS` for preprocessed sources and arguments and says nothing about rustc. **[O]**

PGO: sccache's README (0.19.0, read locally) does not say whether `-Cprofile-use=FILE` hashes the file's content or only the argument text. **Unverified**, so a PGO build must stay outside any wrapper (`tools/nx/cargo.mjs` already lists `RUSTC_WRAPPER` as a task input, so a wrapper changes those keys either way). The README also states that incrementally compiled crates cannot be cached, so sccache and incremental release exclude each other for workspace crates.

## Incremental release

`CARGO_PROFILE_RELEASE_INCREMENTAL` false against true in bc-trial-a, primed once, then two edits (a constant appended to the crate's root file, which changes the crate and no code), `--release --timings`. The first edit is the one that matters; the second repeats it.

| Crate (file) | Incremental | Prime | Edit 1 | Edit 2 | Target dir |
| --- | --- | --- | --- | --- | --- |
| `digi-control` (`controller.rs`), `-p digi-control -p digi-coupled` | off | no-op | 18.4+0.7 CPU s, 6.6 s wall | 19.7+0.8 CPU s, 8.2 s | 780 MB |
| | on | 313+12 CPU s, 64 s | 0.8+0.9 CPU s, 0.9 s | 0.7+1.0 CPU s, 0.9 s | 1430 MB, +33 MB per edit |
| `patchkit` (`lib.rs`, the largest crate), CLI build | off | no-op | 216+5 CPU s, 51 s | 262+7 CPU s, 100 s | 366 MB |
| | on | 374+15 CPU s, 87 s | 2.8+2.6 CPU s, 3.4 s | 3.3+2.6 CPU s, 4.2 s | 1160 MB (+208 MB on the first edit) |

Only the crate itself rebuilt; its dependents here are binaries in the same package. Caveats: an appended constant is the best case for incremental reuse (an edit inside a function recompiles its codegen units); switching the setting rebuilds every workspace crate once (the prime row); load was 15 to 21 for these runs. The speed of an incrementally built emulator is **not measured**: incremental release produces more codegen units and less inlining, and the instruction-count A/B (`tools/devtools/sharc_cells.py`) belongs in a quiet window. **[O]**

## Recommendation and risks

1. **sccache: do not adopt.** It lowers CPU by about a fifth in the one case it covers (same lane path, target dir deleted), nothing for a new lane, and the heavy units (test binaries, bins, proc-macros) are uncacheable. Costs: a server per user, a cache outside `dist/`, a key input for every Nx cargo target (`RUSTC_WRAPPER`), and an unverified PGO behaviour. Exclude PGO, `--gen` and anything timed in any case. Revisit only if a rustc-aware path normalisation is verified to share across lanes.
2. **Incremental release: opt-in for local iteration only.** Per lane, `CARGO_PROFILE_RELEASE_INCREMENTAL=true` in the shell of an edit-and-run loop on host crates; not in `Cargo.toml`, not in the gate, not for PGO, `coupled_ab`, timing or the shared daemon store (its key must not move). Risks: the speed of the binary (open until the A/B), 1.8 to 3.2 times the target dir, and a one-time rebuild per switch.
3. **Cheaper than either: fewer target dirs.** The same crate and version is compiled once for `dist/cargo`, once for `dist/cargo-tests` and once per `nogen`, `prod`, variant and PGO dir. Pointing the hermetic nextest runs and the patchkit CLI at the `nogen` dir would remove two of the three copies of the registry crates in a lane; this trial did not measure it, and `tools/nx/cargo.mjs` keeps `dist/cargo` and `dist/cargo-tests` apart on purpose (concurrent cargo locks, install by copy). **[O]**
