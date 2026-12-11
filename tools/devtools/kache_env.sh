# Sourced by mise ([env] _.source in mise.toml). Turns on the kache crate cache when kache is
# installed, so worktrees share compiled crates (docs/findings/194-rust-artifact-sharing.md).
# DIGI_KACHE=0 keeps it off; a RUSTC_WRAPPER other than kache is left alone.
if [ "${DIGI_KACHE:-1}" != "0" ] && [ "${RUSTC_WRAPPER:-kache}" = "kache" ] \
  && command -v kache >/dev/null 2>&1; then
  export RUSTC_WRAPPER=kache
  export KACHE_LOCAL_ONLY=1
fi
