//! The protocol numbers of `[protocol]`, `[load]`, `[log]` and `[spans]`, written per message family for the three hosts: the Python package
//! `tools/device/dkproto/`, the Rust module `packages/dkupload/src/gen_proto/` and the TypeScript folder `packages/dk-session/src/gen_proto/`.
//! Each language has a barrel (`__init__.py`, `gen_proto.rs`, `gen_proto.ts`) that only re-exports the family files, so importers do not name a family.

mod python;
mod rust;
mod typescript;

use super::*;

pub(super) use rust::proto_consts;

/// Every output of the protocol numbers: (path relative to the repository root, text), the family files and the barrels.
pub(super) fn files(sdk: &Sdk) -> Vec<(String, String)> {
    let mut out = python::files(sdk);
    out.extend(rust::files(sdk));
    out.extend(typescript::files(sdk));
    out
}
