//! One generator, checked: its name, label and description, and up to four parameters. Every error names the file.

use super::declaration::{RawGenerator, RawParam};
use super::limits::{DESCRIPTION_MAX_BYTES, LABEL_MAX_BYTES, PARAMS_MAX};
use super::param::{Param, ParamKind};
use super::script::Script;
use super::text;
use crate::build::module_files::ModuleFiles;
use crate::error::*;
use std::collections::HashSet;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Generator {
    name: String,
    label: String,
    description: String,
    params: Vec<Param>,
    /// `None` for a generator in C.
    script: Option<Script>,
}

impl Generator {
    /// The generator in the folder `generators/<folder>/` of the module: its `generator.toml`, checked, and the one of `generate.c` and
    /// `generate.gen` that must be there.
    pub(super) fn read(files: &dyn ModuleFiles, folder: &str) -> Result<Generator> {
        let dir = files.describe(&format!("generators/{folder}"));
        let toml = format!("generators/{folder}/generator.toml");
        let at = files.describe(&toml);
        let bytes = files
            .read(&toml)
            .ok_or_else(|| err!("{dir}: missing generator.toml"))?;
        let text = String::from_utf8(bytes).map_err(|_| err!("{at}: not UTF-8"))?;
        let generator = Self::parse(&text, folder).map_err(|e| err!("{at}: {e}"))?;
        let c = files.read(&format!("generators/{folder}/generate.c"));
        match (c, files.read(&format!("generators/{folder}/generate.gen"))) {
            (Some(_), None) => Ok(generator),
            (None, Some(source)) => {
                let compiled = files
                    .read(&format!("generators/{folder}/generate.compiled.json"))
                    .and_then(|bytes| String::from_utf8(bytes).ok())
                    .ok_or_else(|| {
                        err!("{dir}: missing generate.compiled.json: run node packages/script-lang/scripts/generate.ts")
                    })?;
                generator
                    .with_script(&compiled, &source)
                    .map_err(|e| err!("{dir}: {e}"))
            }
            (None, None) => Err(err!("{dir}: missing generate.c or generate.gen")),
            (Some(_), Some(_)) => Err(err!("{dir}: both generate.c and generate.gen: keep one")),
        }
    }

    /// The generator as a script: its params come from the script, so the `generator.toml` declares none.
    fn with_script(mut self, compiled: &str, source: &[u8]) -> Result<Generator> {
        if !self.params.is_empty() {
            return Err(err!(
                "generator.toml declares params: a script declares them in generate.gen"
            ));
        }
        let (script, params) = Script::parse(compiled, source)?;
        self.params = Self::checked_params(&params)?;
        self.script = Some(script);
        Ok(self)
    }

    fn checked_params(raw: &[RawParam]) -> Result<Vec<Param>> {
        if raw.len() > PARAMS_MAX {
            return Err(err!(
                "{} params: a generator has at most {PARAMS_MAX}",
                raw.len()
            ));
        }
        let mut names = HashSet::new();
        let mut params = vec![];
        for raw in raw {
            if !names.insert(raw.name.as_str()) {
                return Err(err!("duplicate param {:?}", raw.name));
            }
            params.push(Param::parse(raw)?);
        }
        Ok(params)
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
        text::plain("label", &raw.label, LABEL_MAX_BYTES)?;
        text::plain("description", &raw.description, DESCRIPTION_MAX_BYTES)?;
        let params = Self::checked_params(&raw.param)?;
        let generator = Generator {
            name: raw.name,
            label: raw.label,
            description: raw.description,
            params,
            script: None,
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

    pub(super) fn script(&self) -> Option<&Script> {
        self.script.as_ref()
    }
}

#[cfg(test)]
mod tests;
