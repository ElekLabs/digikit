//! One generator, checked: its name, label and description, and up to four parameters. Every error names the file.

use super::declaration::RawGenerator;
use super::param::{Param, ParamKind};
use super::text;
use crate::build::module_files::ModuleFiles;
use crate::error::*;
use std::collections::HashSet;

/// The most parameters a generator has: the table passes the values as an array of this many numbers.
pub(super) const MAX_PARAMS: usize = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Generator {
    name: String,
    label: String,
    description: String,
    params: Vec<Param>,
}

impl Generator {
    /// The generator in the folder `generators/<folder>/` of the module: its `generator.toml`, checked, and the `generate.c` that must be there.
    pub(super) fn read(files: &dyn ModuleFiles, folder: &str) -> Result<Generator> {
        let toml = format!("generators/{folder}/generator.toml");
        let source = format!("generators/{folder}/generate.c");
        let at = files.describe(&toml);
        let bytes = files.read(&toml).ok_or_else(|| {
            err!(
                "{}: missing generator.toml",
                files.describe(&format!("generators/{folder}"))
            )
        })?;
        let text = String::from_utf8(bytes).map_err(|_| err!("{at}: not UTF-8"))?;
        let generator = Self::parse(&text, folder).map_err(|e| err!("{at}: {e}"))?;
        if files.read(&source).is_none() {
            return Err(err!(
                "{}: missing generate.c",
                files.describe(&format!("generators/{folder}"))
            ));
        }
        Ok(generator)
    }

    /// The checked generator of the text of its `generator.toml`, which sits in the folder `folder`: its name is the folder's.
    pub(super) fn parse(source: &str, folder: &str) -> Result<Generator> {
        let raw: RawGenerator = toml::from_str(source).map_err(|e| err!("{e}"))?;
        text::name("name", &raw.name)?;
        if raw.name != folder {
            return Err(err!(
                "name {:?} must be the name of its folder {folder:?}",
                raw.name
            ));
        }
        text::plain("label", &raw.label, text::LABEL_MAX_BYTES)?;
        text::plain("description", &raw.description, text::DESCRIPTION_MAX_BYTES)?;
        if raw.param.len() > MAX_PARAMS {
            return Err(err!(
                "{} params: a generator has at most {MAX_PARAMS}",
                raw.param.len()
            ));
        }
        let mut names = HashSet::new();
        let mut params = vec![];
        for raw in &raw.param {
            if !names.insert(raw.name.as_str()) {
                return Err(err!("duplicate param {:?}", raw.name));
            }
            params.push(Param::parse(raw)?);
        }
        let generator = Generator {
            name: raw.name,
            label: raw.label,
            description: raw.description,
            params,
        };
        generator.check_constants()?;
        Ok(generator)
    }

    /// The C names of the choices (of one parameter or of two) may not meet: the error names the parameter and the label of both.
    fn check_constants(&self) -> Result<()> {
        let mut seen = std::collections::HashMap::new();
        for param in &self.params {
            if let ParamKind::Choice { labels, .. } = param.kind() {
                for label in labels {
                    let constant = self.constant(param, label.ident().upper());
                    let here = format!("choice {:?} of param {:?}", label.text(), param.name());
                    if let Some(first) = seen.insert(constant.clone(), here.clone()) {
                        return Err(err!("{here} and {first} both give the C name {constant}"));
                    }
                }
            }
        }
        Ok(())
    }

    /// The enum constant of a choice of `param`: `<GENERATOR>_<PARAM>_<LABEL>`.
    pub(super) fn constant(&self, param: &Param, label: &str) -> String {
        format!(
            "{}_{}_{label}",
            self.name.to_ascii_uppercase(),
            param.name().to_ascii_uppercase()
        )
    }

    pub(super) fn name(&self) -> &str {
        &self.name
    }

    pub(super) fn label(&self) -> &str {
        &self.label
    }

    pub(super) fn description(&self) -> &str {
        &self.description
    }

    pub(super) fn params(&self) -> &[Param] {
        &self.params
    }
}

#[cfg(test)]
mod tests;
