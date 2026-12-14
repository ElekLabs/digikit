# Sourced by mise ([env] _.source in mise.toml). Turns on the kache crate cache when kache is
# installed, so worktrees share compiled crates (docs/findings/194-rust-artifact-sharing.md).
# It sets CARGO_BUILD_RUSTC_WRAPPER, cargo's build.rustc-wrapper, and not RUSTC_WRAPPER: no cache
# key reads the former (Nx cargo key, patchkit key, stored-core key all read RUSTC_WRAPPER), on
# purpose, because kache's artifacts differ from a plain build only in remapped embedded paths.
# DIGI_KACHE=0 keeps it off. A RUSTC_WRAPPER of the user's own wins in cargo and stays keyed.
if [ "${DIGI_KACHE:-1}" != "0" ] && [ -z "${RUSTC_WRAPPER:-}" ] \
  && [ "${CARGO_BUILD_RUSTC_WRAPPER:-kache}" = "kache" ] \
  && command -v kache >/dev/null 2>&1; then
  export CARGO_BUILD_RUSTC_WRAPPER=kache
  export KACHE_LOCAL_ONLY=1
  # The store's cap; kache's default is 5% of the disk (up to 100 GiB), too much on a nearly full disk.
  # The daemon reads it when it starts, from the build that starts it.
  export KACHE_MAX_SIZE=40GiB
  # ColdFire compiles load the GCC codegen backend (-Zcodegen-backend=<path>); kache then keys the backend by
  # content. The libgccjit and assembler it loads are keyed through DK_CODEGEN_TOOLCHAIN_SHA256
  # (patchkit toolchain.rs, codegen_gcc_env).
  export KACHE_TRUST_CODEGEN_BACKENDS=1
  export KACHE_KEY_ENV_VARS=DK_CODEGEN_TOOLCHAIN_SHA256
  # A miss prints its cause (which key input differed) in the build output.
  export KACHE_EXPLAIN_MISS=1
fi
