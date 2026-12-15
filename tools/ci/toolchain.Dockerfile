# The toolchain image of the CI object build (docs/LAYOUT.md "The objects store"): the m68k-elf GCC, the pinned nightly Rust and the
# rustc_codegen_gcc back end with its libgccjit, built exactly as `tools/patchkit/pk_toolchains.py` builds them on a developer's machine
# from the revisions of `tools/patchkit/toolchain/pins.toml`. Only installed artifacts stay (no sources, no build trees).
#
# Build (the build context is the repository root; the tag names the pins and the recipe, see tools/ci/toolchain-tag.sh):
#   docker build --platform linux/amd64 -f tools/ci/toolchain.Dockerfile -t ghcr.io/eleklabs/digikit-toolchain:$(tools/ci/toolchain-tag.sh) .
# The workflow .github/workflows/toolchain-image.yml builds and pushes it. Sources and licences: tools/ci/TOOLCHAIN-SOURCES.md.
FROM ubuntu:24.04 AS build
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update -qq && apt-get install -y -qq --no-install-recommends \
    build-essential perl bison flex texinfo make xz-utils curl ca-certificates git python3 pkg-config \
    libgmp-dev libmpfr-dev libmpc-dev libisl-dev libzstd-dev
ENV RUSTUP_HOME=/opt/rustup CARGO_HOME=/opt/cargo PATH=/opt/cargo/bin:$PATH
RUN curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain none --no-modify-path
# only the recipe: the files pk_toolchains.py reads
WORKDIR /opt/digikit
COPY tools/__init__.py tools/
COPY tools/patchkit/__init__.py tools/patchkit/pk_toolchains.py tools/patchkit/
COPY tools/patchkit/toolchain tools/patchkit/toolchain
# PK_NO_ISACHECK: the libgcc ISA check needs the patchkit binary, which this image does not build
RUN PK_NO_ISACHECK=1 python3 -m tools.patchkit.pk_toolchains m68k
RUN python3 -m tools.patchkit.pk_toolchains codegen-gcc

# Installed artifacts only: tools/ci/prune-toolchains.sh drops what the build left behind (sources, build trees, downloads) and what the
# pinned nightly carries beyond the back end's needs.
FROM build AS prune
COPY tools/ci/prune-toolchains.sh /opt/prune-toolchains.sh
RUN bash /opt/prune-toolchains.sh /opt/digikit/out/tools /opt/rustup

FROM ubuntu:24.04
ARG SOURCE_URL=https://github.com/ElekLabs/digikit
LABEL org.opencontainers.image.title="digikit-toolchain" \
      org.opencontainers.image.description="m68k-elf GCC, pinned nightly Rust and rustc_codegen_gcc (libgccjit) for the digikit core objects" \
      org.opencontainers.image.source="${SOURCE_URL}" \
      org.opencontainers.image.url="${SOURCE_URL}" \
      org.opencontainers.image.documentation="${SOURCE_URL}/blob/main/tools/ci/TOOLCHAIN-SOURCES.md" \
      org.opencontainers.image.licenses="GPL-3.0-or-later AND GPL-3.0-with-GCC-exception AND MIT AND Apache-2.0" \
      org.digikit.recipe="${SOURCE_URL}/blob/main/tools/ci/toolchain.Dockerfile" \
      org.digikit.sources="${SOURCE_URL}/blob/main/tools/ci/TOOLCHAIN-SOURCES.md" \
      org.digikit.upstream="binutils 2.47 https://ftp.gnu.org/gnu/binutils/binutils-2.47.tar.xz; gcc 16.2.0 https://ftp.gnu.org/gnu/gcc/gcc-16.2.0/gcc-16.2.0.tar.xz; libgccjit https://github.com/rust-lang/gcc; rustc_codegen_gcc https://github.com/rust-lang/rustc_codegen_gcc; exact revisions in tools/patchkit/toolchain/pins.toml"
ENV DEBIAN_FRONTEND=noninteractive
# What a CI object build needs around the toolchains: the C and linker for cargo, libgccjit's runtime libraries, git for checkout and the
# objects branch, and the audio headers of the default patchkit features (the packages the Pages workflow installs).
RUN apt-get update -qq && apt-get install -y -qq --no-install-recommends \
    build-essential make xz-utils clang pkg-config curl ca-certificates git python3 unzip \
    libgmp10 libmpfr6 libmpc3 libisl23 libzstd1 libasound2-dev \
    && rm -rf /var/lib/apt/lists/*
COPY --from=prune /opt/rustup /opt/rustup
COPY --from=prune /opt/cargo /opt/cargo
COPY --from=prune /opt/digikit/out/tools /opt/digikit/out/tools
COPY tools/ci/TOOLCHAIN-SOURCES.md tools/patchkit/toolchain/pins.toml /usr/share/doc/digikit-toolchain/
COPY tools/patchkit/toolchain/*.patch /usr/share/doc/digikit-toolchain/patches/
# mise and uv, which the object build uses for the project's Rust and Node and for the Python tools (their current releases)
ENV MISE_DATA_DIR=/opt/mise UV_INSTALL_DIR=/opt/bin UV_NO_MODIFY_PATH=1 MISE_INSTALL_PATH=/opt/bin/mise
RUN mkdir -p /opt/bin && curl -fsSL https://mise.run | sh && curl -fsSL https://astral.sh/uv/install.sh | sh
# DIGI_CI_CACHE: tools/ci-objects.mjs links out/tools to $DIGI_CI_CACHE/tools and builds patchkit into $DIGI_CI_CACHE/target
ENV RUSTUP_HOME=/opt/rustup CARGO_HOME=/opt/cargo DIGI_CI_CACHE=/opt/digikit/out \
    PATH=/opt/bin:/opt/mise/shims:/opt/cargo/bin:$PATH
