# Toolchain image: sources and licences

The image `ghcr.io/eleklabs/digikit-toolchain` (recipe: `tools/ci/toolchain.Dockerfile`, tag: `tools/ci/toolchain-tag.sh`) holds the compilers that
build the core objects of digikit in CI. It is built from public sources at the revisions pinned in `tools/patchkit/toolchain/pins.toml`; the
build is `tools/patchkit/pk_toolchains.py m68k` and `codegen-gcc`, the same recipe a developer's machine runs. Nothing in it is proprietary and no
firmware is in it.

## What is in it and where its source is

| Component | Version | Licence | Exact source |
| --- | --- | --- | --- |
| GNU binutils (m68k-elf `as`, `ld`, ...) | 2.47 | GPL-3.0-or-later | https://ftp.gnu.org/gnu/binutils/binutils-2.47.tar.xz (sha256 in `pk_toolchains.py`) |
| GCC for m68k-elf, with libgcc for the MCF54418 | 16.2.0 | GPL-3.0-or-later with the GCC Runtime Library Exception | https://ftp.gnu.org/gnu/gcc/gcc-16.2.0/gcc-16.2.0.tar.xz (sha256 in `pk_toolchains.py`) |
| libgccjit (rust-lang GCC fork), built for m68k-elf | `gcc_jit_rev` of `pins.toml` | GPL-3.0-or-later with the GCC Runtime Library Exception | https://github.com/rust-lang/gcc at that commit |
| rustc_codegen_gcc, with the patch `rustc_codegen_gcc-driver-mcpu.patch` | `cg_rev` of `pins.toml` | MIT OR Apache-2.0 | https://github.com/rust-lang/rustc_codegen_gcc at that commit |
| Rust nightly (rustc, std, rust-src) and rustup | `rust_nightly` of `pins.toml` | MIT OR Apache-2.0 | https://github.com/rust-lang/rust, https://static.rust-lang.org/dist/ |
| mise, uv | current release at the image build | MIT, MIT OR Apache-2.0 | https://github.com/jdx/mise, https://github.com/astral-sh/uv |
| Ubuntu 24.04 base and its packages | as of the build | their own licences | `apt-get source PACKAGE` on Ubuntu 24.04, https://archive.ubuntu.com/ubuntu/ |

The GNU components are built unmodified from their release tarballs. libgccjit and the back end are built from the fork's git commits; the
only changes are the patches in `tools/patchkit/toolchain/` (also in the image at `/usr/share/doc/digikit-toolchain/patches/`).

## Getting the corresponding source

The commits and releases above are public and pinned, so the source of every GPL component is at the URL in the table, at the version named
in `pins.toml` and `pk_toolchains.py` of the repository commit that the image tag was built from (the tag is a hash of those files). To
rebuild the image from them: `docker build --platform linux/amd64 -f tools/ci/toolchain.Dockerfile .` at the repository root.
For a copy on any other medium, ask the maintainers through https://github.com/ElekLabs/digikit/issues.

## What the build removes

The image keeps installed artifacts only: no sources, build trees or downloads (`tools/ci/prune-toolchains.sh`). libgccjit is kept as one
shared library; the Rust nightly is kept whole (its components are `rustc`, `cargo`, `rust-std`, `rust-src`, `rustc-dev` and `llvm-tools`).
