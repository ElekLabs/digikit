# Sharing compiled Rust crates across lanes: clone seeding and kache

Marks: **[D]** measured once on a busy machine, **[O]** open. Nothing here changes a default build. Trial of 2026-12-11 at e96d4e555. Rust 1.98.1 (`mise.toml`), kache 2.5.1 (Homebrew tap `kunobi-ninja/kunobi`, prebuilt), Apple M-series with 16 cores, load 21 to 35. Follows [182](182-rust-build-cache-trial.md): sccache got 0 of 97 hits in a new lane.

## Result

- kache lets a new lane reuse crates that another lane compiled. `cargo build -p patchkit --features record-rules --release`, run in a second worktree with an empty target dir, took 144 of 151 units from the store and compiled 7. **[D]**
- The 7 misses are checkout-bound units:
  - patchkit: the library in 48 s, the binary in 8 s.
  - device_profile, and plusdrive_format, which depends on it.
  - three build-script runs.

  These crates' build scripts or `include_str!` use absolute checkout paths. kache rebuilds them in each checkout, which is the safe behaviour. **[D]**
- In the second lane, every `rerun-if-changed` path in the device-profile and patchkit build outputs points into that lane. None points into the first lane or the main tree. **[D]**
- kache keys on content, not mtime. Touching `packages/dkheader/src/lib.rs` made cargo rebuild 14 units, and every one came from the store, in 1.3 s. **[D]**
- Seeding a lane by cloning a warm target dir with APFS (`cp -c -R`) does not work: **[D]**
  - `cp -c` keeps the original mtimes. A lane's newer checkout then looks newer than the artifacts, so its crates rebuild. Touching the clone instead would hide real staleness.
  - All 290 dep-info files and 7 build-script outputs keep the source tree's absolute path. device-profile's `rerun-if-changed` watches the main tree's `devices/*.toml`, so a lane's device edit could go unseen and leave a stale build. The touch test that would confirm this was not run. **[O]**
  - PGO builds put `-Cprofile-use=<tree>/out/native/pgo/...` in RUSTFLAGS. That path differs per tree, so cargo flags every unit `RustflagsChanged`.
- Recommendation: drop clone seeding, and offer kache as an opt-in wrapper (Proposal).

## Method: clone seeding

- `dist/cargo` from the main tree was cloned twice: into scratch for the control (cwd = main tree) and into the lane for the test.
- Counts come from `CARGO_LOG=cargo::core::compiler::fingerprint=info` with `-j1`, stopped at the first `Compiling` line. Cargo computes every fingerprint before the first job, so the count is complete by then.
- The control had 26 dirty units:
  - `RustflagsChanged` x4 (patchkit, dkprof, dkupload, dksample). The warm dir was built with the PGO flags, and the count command sets none.
  - `StaleItem ChangedFile` x7.
  - `StaleDepFingerprint` x15.
- The lane count and the touch test were not run, because the load was above 24. **[O]**
- 161 of the 163 fingerprint files that contain the main tree's path are registry crates; their `rustflags` field holds the PGO profile path.

## Method: kache

- Environment:
  - `RUSTC_WRAPPER=kache`
  - `KACHE_CACHE_DIR` and `KACHE_RUNTIME_DIR`, both in scratch
  - `KACHE_LOCAL_ONLY=1`
  - `KACHE_EXPLAIN_MISS=1`
  - no `kache init`
- Command: `node tools/nx/rust-env.mjs -- cargo build -p patchkit --features record-rules --release -j 4`, with an empty `CARGO_TARGET_DIR` in each lane, at nice 10 under the benchlock.
- Counts come from `kache stats --last-build`, and miss reasons from `kache explain`.
- Run A, in the first lane: 0 hits, 156 compiled, 151 stored, 5 passthroughs (build-script probes); 3 minutes of wall time.
- Run B, in the second lane: 144 of 151 hits; 1 minute 9 s of wall time. The machine was busy, so this is not a timing.
- Sizes by `du`, which overstates on copy-on-write: store 353 MB, each target dir 383 MB.
- The daemon (`kache-engine daemon run`) starts on first use, and no environment variable avoids it. Its socket was isolated with `KACHE_RUNTIME_DIR`, and it was stopped after the trial.

## Open

- PGO builds (`-Cprofile-use`): untested. In a lane the profile path is under `out/`, which is a symlink to the main tree, and whether kache normalises it is unknown. **[O]**
- The `--gen` variants (`sharc-gen`, `SHARC_GEN_DIR` outside the workspace) hold the largest crates and are untested. **[O]**
- Daemon lifecycle with many sessions sharing one daemon and one store; store size cap (default 5% of the disk, at most 100 GiB). **[O]**
- The wrapper is a task input (`tools/nx/cargo.mjs`), so enabling it changes the cargo task keys once.
- The touch run had one duplicate store and one extra compile, both unexplained. **[O]**
- kache is young (2.x releases from November and December 2026), Apache-2.0, installed from a third-party Homebrew tap.

## Proposal (not built)

`tools/nx/rust-env.mjs` sets `RUSTC_WRAPPER=kache` and `KACHE_LOCAL_ONLY=1` when `DIGI_KACHE=1` and kache is on PATH: opt-in at first, with a shared store. Before it becomes the default, measure the PGO and `--gen` variants the same way.
