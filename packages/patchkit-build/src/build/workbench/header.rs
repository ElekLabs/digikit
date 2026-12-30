//! The temporary include directory that holds the generated files of a build: `workbench_descriptor.h` (the settings), the query files
//! (`workbench_queries.h` and `.c`), the generators (parameters, wrappers, table) and, for a module that includes `dk_glyphs.h`, the glyph data (`dk_glyphs.h` and `.c`), and the digest
//! that keys the object cache on them.

use super::generated::generate;
use crate::build::glyphs;
use crate::build::module_files::DirFiles;
use crate::build::toolchain::TempDir;
use crate::build::wire;
use crate::error::*;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

pub(in crate::build) struct Header {
    include: TempDir,
    digest: [u8; 32],
    sources: Vec<PathBuf>,
    glyphs: Option<PathBuf>,
    glyph_names: Vec<String>,
}

impl Header {
    /// The generated files of the module in `moddir`: its settings (`workbench.toml`), its queries (`workbench/*.proto`) and, when a source
    /// includes `dk_glyphs.h`, its glyph data (node renders the glyphs once per call); `None` when it has none of them. `root` is the repository.
    pub(in crate::build) fn read(
        root: &Path,
        moddir: &Path,
        id: &str,
        name: Option<&str>,
    ) -> Result<Option<Self>> {
        let options = || {
            let path = root.join("sdk/proto").join(wire::OPTIONS_PROTO);
            std::fs::read_to_string(&path).map_err(|e| err!("{}: {e}", path.display()))
        };
        let generated = generate(&DirFiles(moddir), &options, id, name)?;
        let uses = glyphs::uses_of(moddir);
        let glyph_files = if uses.includes {
            Some(glyphs::generate(&glyphs::read_json(root, moddir)?)?)
        } else {
            None
        };
        if generated.is_none() && glyph_files.is_none() {
            return Ok(None);
        }
        let include = TempDir::new("pk-workbench-")?;
        let files = generated
            .iter()
            .flat_map(|g| g.files.iter())
            .chain(glyph_files.iter().flat_map(|g| g.files.iter()));
        for (file, text) in files {
            let path = include.path().join(file);
            std::fs::write(&path, text).map_err(|e| err!("{}: {e}", path.display()))?;
        }
        // The workbench digest alone when there are no glyphs, so a module that draws none keeps its object-cache keys.
        let digest = match (&generated, &glyph_files) {
            (Some(g), None) => g.digest,
            (g, Some(glyph)) => {
                let mut h = Sha256::new();
                if let Some(g) = g {
                    h.update(g.digest);
                }
                h.update(b"\0glyphs");
                h.update(glyph.digest);
                // The names link glyphs into the object that takes the source, so they key its build too.
                for name in &uses.names {
                    h.update(b"\0");
                    h.update(name.as_bytes());
                }
                h.finalize().into()
            }
            (None, None) => unreachable!("returned above"),
        };
        Ok(Some(Self {
            sources: generated
                .iter()
                .flat_map(|g| g.sources.iter())
                .map(|s| include.path().join(s))
                .collect(),
            glyphs: glyph_files.map(|_| include.path().join(glyphs::SOURCE)),
            glyph_names: uses.names,
            include,
            digest,
        }))
    }

    /// The generated C sources (the queries, the generators' wrappers and table), which are compiled with the module.
    pub(in crate::build) fn generated_sources(&self) -> &[PathBuf] {
        &self.sources
    }

    /// The generated glyph source. It is compiled apart and only the glyphs the module names are linked in (`cf::proto_of_sources`).
    pub(in crate::build) fn glyphs_source(&self) -> Option<&Path> {
        self.glyphs.as_deref()
    }

    /// The `dk_glyph_*` names the module's sources spell: the glyphs its objects link from the glyph source.
    pub(in crate::build) fn glyph_names(&self) -> &[String] {
        &self.glyph_names
    }

    pub(in crate::build) fn dir(&self) -> &Path {
        self.include.path()
    }

    pub(in crate::build) fn digest(&self) -> &[u8; 32] {
        &self.digest
    }
}
