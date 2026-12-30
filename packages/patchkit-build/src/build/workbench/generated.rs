//! What the build makes from a module's Workbench declaration: the C headers (`workbench_descriptor.h` from `workbench.toml`, `workbench_queries.h` and
//! `.c` from `workbench/*.proto`, the parameters, wrappers and table of `generators/*/generator.toml`), the least runtime they need and the digest that keys the module build on them. The native build writes the files to a
//! temporary include folder (`Header`); the browser and the desktop app, which compile a `.dkmod` in memory, ask for them through `patchkit.wasm`.

use super::c_header::CHeader;
use super::generators::Generators;
use super::schema::{Schema, declares_queries};
use crate::build::module_files::ModuleFiles;
use crate::build::wire::{self, Queries};
use crate::error::*;
use sha2::{Digest, Sha256};

pub struct Generated {
    /// Name and text of each generated file, descriptor header first.
    pub files: Vec<(String, String)>,
    /// The least runtime the descriptor and the queries need (0: any).
    pub runtime_floor: u32,
    /// The binary descriptor of `workbench.toml`, which the protected-window check leaves out of its scan (`None` without a declaration).
    pub descriptor: Option<Vec<u8>>,
    /// The names of the generated C sources, which are compiled with the module's first ColdFire C object: the query source and the generators' wrappers
    /// and table (empty without them).
    pub sources: Vec<String>,
    /// Hashes the declaration and the generated text (not where they are written): the part of the build key the declaration adds.
    pub digest: [u8; 32],
}

/// The generated files of the module whose files are `files`; `None` when it has none of `workbench.toml`, `workbench/*.proto` and `generators/*/`. `options` gives the text of
/// `dk/options.proto` (asked only for a module with queries); `name` is `[module] name`.
pub fn generate(
    files: &dyn ModuleFiles,
    options: &dyn Fn() -> Result<String>,
    id: &str,
    name: Option<&str>,
) -> Result<Option<Generated>> {
    let schema = Schema::read_files(files, id, name)?;
    let queries = if declares_queries(files) {
        Queries::read_files(files, &options()?)?
    } else {
        None
    };
    let generators = Generators::read(files)?;
    if schema.is_none() && queries.is_none() && generators.is_none() {
        return Ok(None);
    }
    let mut out = vec![];
    // The temporary include location varies between calls. Hash the declaration and generated content only.
    let mut digest = Sha256::new();
    let mut runtime_floor = 0;
    let mut descriptor = None;
    if let Some(schema) = &schema {
        let header = CHeader::render(schema);
        digest.update(schema.source().as_bytes());
        digest.update(b"\0");
        digest.update(header.as_bytes());
        out.push((super::DESCRIPTOR_HEADER.to_string(), header));
        runtime_floor = schema.runtime_floor();
        descriptor = Some(schema.descriptor().to_vec());
    }
    let mut sources = vec![];
    if let Some(queries) = &queries {
        out.push((wire::HEADER.to_string(), queries.header().to_string()));
        out.push((wire::SOURCE.to_string(), queries.source().to_string()));
        sources.push(wire::SOURCE.to_string());
        digest.update(b"\0queries");
        digest.update(queries.digest());
        runtime_floor = runtime_floor.max(crate::sdkgen::workbench_queries_runtime());
    }
    if let Some(generators) = &generators {
        digest.update(b"\0generators");
        for (name, text) in generators.c_files() {
            digest.update(name.as_bytes());
            digest.update(b"\0");
            digest.update(text.as_bytes());
            digest.update(b"\0");
            out.push((name, text));
        }
        sources.extend(generators.sources());
    }
    Ok(Some(Generated {
        files: out,
        runtime_floor,
        descriptor,
        sources,
        digest: digest.finalize().into(),
    }))
}

#[cfg(test)]
mod tests;
