# Sourced by mise ([env] _.source in mise.toml). Turns on the kache crate cache when kache is
# installed, so worktrees share compiled crates (docs/findings/194-rust-artifact-sharing.md).
# It sets CARGO_BUILD_RUSTC_WRAPPER, cargo's build.rustc-wrapper, and not RUSTC_WRAPPER: no cache
# key reads the former (Nx cargo key, patchkit key, stored-core key all read RUSTC_WRAPPER), on
# purpose, because kache's artifacts differ from a plain build only in remapped embedded paths.
# kache's own settings (cap, local-only, codegen-backend trust, key env vars, miss explanations) live
# in the tracked .kache.toml at the repo root, so the shared daemon behaves the same whichever lane
# starts it. KACHE_CONFIG points at the main tree's copy, so a pruned lane never removes the
# daemon's config path. DIGI_KACHE=0 keeps it off. A RUSTC_WRAPPER of the user's own wins in cargo and stays keyed.
if [ "${DIGI_KACHE:-1}" != "0" ] && [ -z "${RUSTC_WRAPPER:-}" ] \
  && [ "${CARGO_BUILD_RUSTC_WRAPPER:-kache}" = "kache" ] \
  && command -v kache >/dev/null 2>&1; then
  export CARGO_BUILD_RUSTC_WRAPPER=kache
  _kache_common=$(git rev-parse --path-format=absolute --git-common-dir 2>/dev/null) || _kache_common=
  if [ -n "$_kache_common" ] && [ -f "${_kache_common%/.git}/.kache.toml" ]; then
    export KACHE_CONFIG="${_kache_common%/.git}/.kache.toml"
  fi
  unset _kache_common
fi
