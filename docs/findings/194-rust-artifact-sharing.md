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
- Recommendation: drop clone seeding and use kache (Adopted). A new lane takes most crates from the store: 144 of 151 for the patchkit chain, 10 of 13 for the `--gen` crates (about 19 minutes of compile), and 146 of 160 for a PGO daemon build once the profile path is resolved.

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

## PGO and --gen variants

Trial of 2026-12-11 at 30935f9c2, same two worktrees, empty target dirs, `-j 4`, nice 10 under the benchlock.

- `--gen` (`node tools/nx/rust-env.mjs --gen -- cargo build -p sharc-rig --release`, default DN2 gen dir through the lane's `out` symlink). The first lane built 13 crates in 18 min 35 s, which includes sharc-gen (718 MiB in the store). The second lane took 10 of 13 from the store and compiled 3 (sharc-native, a cdylib, and two build-script runs). It finished in 27.5 s. sharc-gen's key was the same in both lanes, so the per-lane `SHARC_GEN_DIR` path is not in its key. **[D]**
- PGO (the patchkit chain with `-Cprofile-use=<lane>/out/native/pgo/both/aarch64-apple-darwin/current.profdata -Cllvm-args=-no-pgo-warn-mismatch`, the flags `tools/devtools/core_store.py` sets). The second lane had 0 hits out of 151 and compiled everything again, dependency crates included. A trace (`KACHE_LOG=trace`) shows the key holds the raw lane path (`codegen:profile-use=/Users/em/src/digi/lanes/<lane>/out/...`). kache neither normalises it nor resolves the symlink, so each lane gets its own key. **[D]**
- PGO after the fix (2026-12-11, commit 527516d76: `tools/emulator/native_pgo.py` `profile_use_flags` resolves the profile path, so every lane passes the main tree's content-named `out/native/pgo/<dev>/<triple>/profiles/<sha>.profdata`). `uv run python -m tools.patchkit.pk_emud_pgo build --device dn2` was run in two lanes, at nice 10 with `DIGI_QOS=full`. The first lane compiled 162 units and the store filled. The second took 146 of 160 crates from the store (91.3 %) and compiled 14, which are not broken down; it restored 344 MiB by clone, with no copy. **[D]**
- Sizes by `du`: store 1.7 GB; PGO target 380 MB per lane; gen target 863 to 868 MB per lane.

## Open

- The profile path must stay content-named (`profiles/<sha>.profdata`), because kache keys on the flag text, not the profile's contents. A path through the `current.profdata` symlink would keep the same key after a profile update and serve crates built with the old profile. **[O]**
- `KACHE_EXPLAIN_MISS=1` recorded no reason for 147 of the 151 PGO misses; `KACHE_LOG=trace` shows the key inputs instead.
- Daemon lifecycle with many sessions sharing one daemon and one store; store size cap (default 5% of the disk, at most 100 GiB). **[O]**
- The wrapper is a task input (`tools/nx/cargo.mjs`), so enabling it changes the cargo task keys once.
- The touch run had one duplicate store and one extra compile, both unexplained. **[O]**
- kache is young (2.x releases from November and December 2026), Apache-2.0, installed from a third-party Homebrew tap.

## Adopted

`mise.toml` sources `tools/devtools/kache_env.sh`, which sets cargo's `CARGO_BUILD_RUSTC_WRAPPER=kache` only when kache is on PATH and no `RUSTC_WRAPPER` is set. `DIGI_KACHE=0` turns it off, and without kache nothing changes. The other settings (`local_only`, the 40 GiB `local_max_size`, `trust_codegen_backends`, `key_env_vars`, `explain_miss`) live in the tracked `.kache.toml` at the repo root, not in the environment of whichever build starts the daemon. Every launcher passes it to cargo. It is `CARGO_BUILD_RUSTC_WRAPPER` and not `RUSTC_WRAPPER` on purpose: the Nx cargo key (`tools/nx/cargo.mjs`), the patchkit key (`tools/nx/patchkit-key.mjs`) and the stored-core key (`tools/devtools/core_store.py`) read `RUSTC_WRAPPER` and no key reads the cargo variable, and kache's artifacts differ from a plain build only in remapped embedded paths. Turning it on therefore changes no key and rebuilds nothing; a wrapper set through `RUSTC_WRAPPER` stays keyed. Check: `kache stats --last-build` after a `cargo build -p dkheader --release` with only `CARGO_BUILD_RUSTC_WRAPPER=kache` showed the crate compiled and stored by kache. Hash proof: `task-hash` (`NX_DAEMON=false`, through `mise exec`) of `patchkit:cli` and `gate-smoke:smoke` is identical with `DIGI_KACHE=0` and with kache on (`CARGO_BUILD_RUSTC_WRAPPER=kache` in `mise env`): 14594182645968426243 and 9689988238180465949 in both states. **[V]**
`profile_use_flags` and the `wb` task resolve the profile path so PGO builds share. Setup is in [TOOLS.md](../TOOLS.md) (`tools/nx/rust-env.mjs`).
