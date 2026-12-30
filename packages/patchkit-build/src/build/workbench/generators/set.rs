//! The generators of one module, found by convention: every folder of `generators/` is one, in the order of the folder names.

use super::generator::Generator;
use super::{c_limits, c_params, c_table, c_wrapper, ts_schema};
use crate::build::module_files::ModuleFiles;
use crate::error::*;

#[derive(Debug)]
pub(in crate::build) struct Generators {
    list: Vec<Generator>,
}

impl Generators {
    /// The checked generators of the module; `None` when it has no `generators/` folder with a generator in it. Fails with the first broken rule,
    /// naming its file.
    pub(in crate::build) fn read(files: &dyn ModuleFiles) -> Result<Option<Generators>> {
        let list = files
            .folders("generators")
            .iter()
            .map(|folder| Generator::read(files, folder))
            .collect::<Result<Vec<_>>>()?;
        Ok((!list.is_empty()).then_some(Generators { list }))
    }

    /// The generated C files, name and text: the limits header, for each generator its parameters header and its wrapper, then the table.
    pub(in crate::build) fn c_files(&self) -> Vec<(String, String)> {
        let mut files = vec![(c_limits::FILE.to_string(), c_limits::render())];
        for g in self.list.iter().filter(|g| g.script().is_none()) {
            files.push((c_params::file_name(g), c_params::render(g)));
            files.push((c_wrapper::file_name(g), c_wrapper::render(g)));
        }
        files.push((c_table::FILE.to_string(), c_table::render(&self.list)));
        files
    }

    /// The names of the C files in `c_files` that are compiled with the module: the wrappers and the table.
    pub(in crate::build) fn sources(&self) -> Vec<String> {
        self.c_files()
            .into_iter()
            .map(|(name, _)| name)
            .filter(|name| name.ends_with(".c"))
            .collect()
    }

    /// The text of `workbench/gen/generators.ts`.
    pub(in crate::build) fn ts(&self) -> String {
        ts_schema::render(&self.list)
    }
}

#[cfg(test)]
mod tests;
