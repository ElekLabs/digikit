# The toolchain image of the CI object build (docs/LAYOUT.md "The objects store"): the m68k-elf GCC, the pinned nightly Rust and the
# rustc_codegen_gcc back end with its libgccjit, built exactly as `tools/patchkit/pk_toolchains.py` builds them on a developer's machine
# from the revisions of `tools/patchkit/toolchain/pins.toml`. Only installed artifacts stay (no sources, no build trees).
#
# Build (the build context is the repository root; the tag names the pins and the recipe, see tools/ci/toolchain-tag.sh):
#   docker build --platform linux/amd64 -f tools/ci/toolchain.Dockerfile -t ghcr.io/eleklabs/digikit-toolchain:$(tools/ci/toolchain-tag.sh) .
# The workflow .github/workflows/toolchain-image.yml builds and pushes it. Sources and licences: tools/ci/TOOLCHAIN-SOURCES.md.
#
# Reproducibility: every input is pinned, and a change of any pin below changes the tag (the tag hashes this file). The base image is
# pinned by digest; the Ubuntu packages come from a dated snapshot of the archive (so a rebuild gives the same package versions);
# rustup, mise and uv are fixed releases checked against their published sha256; the Rust toolchain, GCC and codegen-gcc are the
# revisions of tools/patchkit/toolchain/pins.toml.
ARG UBUNTU_DIGEST=sha256:168a88cc61bdd95c8f871e3903d4e0a525e340c2b28a70dadd6d1503ecc7c391
FROM ubuntu:24.04@${UBUNTU_DIGEST} AS base
# The archive as it was at this time (https://snapshot.ubuntu.com/). apt checks the signed metadata against the Ubuntu keyring; the https
# peer is not verified here only because the base image holds no CA certificates before its first install.
ARG UBUNTU_SNAPSHOT=20261214T000000Z
RUN rm -f /etc/apt/sources.list \
    && printf 'Types: deb\nURIs: https://snapshot.ubuntu.com/ubuntu/%s\nSuites: noble noble-updates noble-security\nComponents: main universe\nSigned-By: /usr/share/keyrings/ubuntu-archive-keyring.gpg\n' "$UBUNTU_SNAPSHOT" > /etc/apt/sources.list.d/ubuntu.sources \
    && printf 'Acquire::Retries "8";\nAcquire::Check-Valid-Until "false";\nAcquire::https::Verify-Peer "false";\n' > /etc/apt/apt.conf.d/99snapshot

FROM base AS build
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update -qq && apt-get install -y -qq --no-install-recommends \
    build-essential perl bison flex texinfo make xz-utils curl ca-certificates git python3 pkg-config \
    libgmp-dev libmpfr-dev libmpc-dev libisl-dev libzstd-dev
ENV RUSTUP_HOME=/opt/rustup CARGO_HOME=/opt/cargo PATH=/opt/cargo/bin:$PATH
ARG RUSTUP_VERSION=1.29.3
ARG RUSTUP_SHA256=b1c8cb14e30889e7e2999e6b69e62d9e9b9ffc0f4df8180564d306d9680e6c55
RUN curl -fsSL -o /tmp/rustup-init "https://static.rust-lang.org/rustup/archive/${RUSTUP_VERSION}/x86_64-unknown-linux-gnu/rustup-init" \
    && echo "${RUSTUP_SHA256}  /tmp/rustup-init" | sha256sum -c - \
    && chmod +x /tmp/rustup-init \
    && /tmp/rustup-init -y --profile minimal --default-toolchain none --no-modify-path \
    && rm /tmp/rustup-init
# only the recipe: the files pk_toolchains.py reads
WORKDIR /opt/digikit
COPY tools/__init__.py tools/
COPY tools/patchkit/__init__.py tools/patchkit/pk_toolchains.py tools/patchkit/
COPY tools/patchkit/toolchain tools/patchkit/toolchain
# PK_NO_ISACHECK: the libgcc ISA check needs the patchkit binary, which this image does not build. The check is not lost: every
# object build in this image (tools/nx/ci-objects.mjs) runs `patchkit dko isa-check` on libgcc-cf54418.a right after building patchkit
RUN PK_NO_ISACHECK=1 python3 -m tools.patchkit.pk_toolchains m68k
RUN python3 -m tools.patchkit.pk_toolchains codegen-gcc

# Installed artifacts only: tools/ci/prune-toolchains.sh drops what the build left behind (sources, build trees, downloads).
FROM build AS prune
COPY tools/ci/prune-toolchains.sh /opt/prune-toolchains.sh
RUN bash /opt/prune-toolchains.sh /opt/digikit/out/tools /opt/rustup

FROM base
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
# mise and uv, which the object build uses for the project's Rust and Node and for the Python tools (fixed releases)
ARG MISE_VERSION=v2026.12.8
ARG MISE_SHA256=c2857f0ac537563ddd883127d8f7f8278d9cce7bf3705559eb4bf19ff7116b1d
ARG UV_VERSION=0.13.15
ARG UV_SHA256=0bfe1e1319fcf977189b2cae1e39de6525f9412714a580b5c6d209d03e7dceab
ENV MISE_DATA_DIR=/opt/mise
RUN mkdir -p /opt/bin \
    && curl -fsSL -o /opt/bin/mise "https://github.com/jdx/mise/releases/download/${MISE_VERSION}/mise-${MISE_VERSION}-linux-x64" \
    && echo "${MISE_SHA256}  /opt/bin/mise" | sha256sum -c - \
    && chmod +x /opt/bin/mise \
    && curl -fsSL -o /tmp/uv.tar.gz "https://github.com/astral-sh/uv/releases/download/${UV_VERSION}/uv-x86_64-unknown-linux-gnu.tar.gz" \
    && echo "${UV_SHA256}  /tmp/uv.tar.gz" | sha256sum -c - \
    && tar -xzf /tmp/uv.tar.gz -C /opt/bin --strip-components=1 \
    && rm /tmp/uv.tar.gz
# DIGI_CI_CACHE: tools/ci-objects.mjs links out/tools to $DIGI_CI_CACHE/tools and builds patchkit into $DIGI_CI_CACHE/target
ENV RUSTUP_HOME=/opt/rustup CARGO_HOME=/opt/cargo DIGI_CI_CACHE=/opt/digikit/out \
    PATH=/opt/bin:/opt/mise/shims:/opt/cargo/bin:$PATH
