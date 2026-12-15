#!/usr/bin/env bash
# Leaves installed artifacts only (tools/ci/toolchain.Dockerfile): drops the sources, build trees and downloads of out/tools, and the
# nightly components that only building the back end needed. Keeps libgccjit (the one real file the `jitlib` links point at).
#   tools/ci/prune-toolchains.sh TOOLS_DIR RUSTUP_HOME
set -euo pipefail
tools="$1"
export RUSTUP_HOME="$2"
cg="$tools/codegen-gcc"
# libgccjit: jitlib links to gcc-build/gcc/libgccjit.so.0; make it a real file there and relink
real="$(readlink -f "$cg/jitlib/libgccjit.so")"
cp "$real" "$cg/jitlib/libgccjit.so.0.real"
rm -f "$cg/jitlib/libgccjit.so" "$cg/jitlib/libgccjit.so.0"
mv "$cg/jitlib/libgccjit.so.0.real" "$cg/jitlib/libgccjit.so.0"
ln -s libgccjit.so.0 "$cg/jitlib/libgccjit.so"
strip --strip-unneeded "$cg/jitlib/libgccjit.so.0" || true
# the back end library only (the cargo target dir around it is build output)
be="$cg/rustc_codegen_gcc/target/debug/librustc_codegen_gcc.so"
cp "$be" /tmp/be.so
rm -rf "$cg/rustc_codegen_gcc/target" "$cg/gcc-src" "$cg/gcc-build"
mkdir -p "$(dirname "$be")"
mv /tmp/be.so "$be"
# the back end's own sources are not read by a module build either
rm -rf "$cg/rustc_codegen_gcc/.git" "$cg/rustc_codegen_gcc/tests" "$cg/rustc_codegen_gcc/example"
rm -rf "$tools/src" "$tools/build" "$tools/dl"
# the nightly keeps rustc, std and rust-src; rustc-dev (the compiler's crates) was needed only to link the back end
nightly="$(sed -n 's/^rust_nightly = "\(.*\)".*/\1/p' /opt/digikit/tools/patchkit/toolchain/pins.toml)"
/opt/cargo/bin/rustup component remove --toolchain "$nightly" rustc-dev || true
# nothing keeps the downloaded toolchain archives and caches
rm -rf "$RUSTUP_HOME/downloads" "$RUSTUP_HOME/tmp" /opt/cargo/registry
du -sh "$tools"/* "$RUSTUP_HOME"/toolchains/* /opt/cargo || true
