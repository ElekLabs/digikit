//! A script generator as the build reads it: `generate.compiled.json` beside `generate.gen`.
//! `packages/script-lang/scripts/generate.ts` writes it, so a module build needs no JavaScript.
//! The build checks that the file matches the source.

use super::declaration::{RawKind, RawParam};
use crate::error::*;
use serde::Deserialize;
use sha2::{Digest, Sha256};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Compiled {
    /// The SHA-256 of the source `generate.gen`.
    source: String,
    params: Vec<CompiledParam>,
    /// The script reads `ctx.trigs`.
    trigs: bool,
    bytecode: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CompiledParam {
    name: String,
    min: i64,
    /// A number, or the word `length`.
    max: serde_json::Value,
    default: i64,
}

/// A compiled script: its bytes, and whether it reads the trigs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Script {
    bytes: Vec<u8>,
    trigs: bool,
}

impl Script {
    /// Reads `compiled` (the text of `generate.compiled.json`) for `source`.
    /// Returns the script and its params, as a `generator.toml` declares them; the label is the
    /// capitalised name.
    /// Fails when the file was made from another source.
    pub(super) fn parse(compiled: &str, source: &[u8]) -> Result<(Script, Vec<RawParam>)> {
        let compiled: Compiled = serde_json::from_str(compiled).map_err(|e| err!("{e}"))?;
        if compiled.source != crate::error::hex(&Sha256::digest(source)) {
            return Err(err!(
                "generate.gen changed since it was compiled: run node packages/script-lang/scripts/generate.ts"
            ));
        }
        let bytes = bytes_of(&compiled.bytecode)?;
        let params = compiled
            .params
            .into_iter()
            .map(CompiledParam::declared)
            .collect::<Result<_>>()?;
        let script = Script {
            bytes,
            trigs: compiled.trigs,
        };
        Ok((script, params))
    }

    pub(super) fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub(super) fn reads_trigs(&self) -> bool {
        self.trigs
    }
}

impl CompiledParam {
    fn declared(self) -> Result<RawParam> {
        let max = match &self.max {
            serde_json::Value::String(word) => toml::Value::String(word.clone()),
            number => toml::Value::Integer(
                number
                    .as_i64()
                    .ok_or_else(|| err!("param {:?}: max {number}", self.name))?,
            ),
        };
        let mut label = self.name.clone();
        if let Some(first) = label.get_mut(..1) {
            first.make_ascii_uppercase();
        }
        Ok(RawParam {
            name: self.name,
            label,
            kind: RawKind::Value,
            min: Some(i32::try_from(self.min).map_err(|_| err!("min {} is out of range", self.min))?),
            max: Some(max),
            choices: None,
            default: Some(toml::Value::Integer(self.default)),
        })
    }
}

fn bytes_of(hex: &str) -> Result<Vec<u8>> {
    let digit = |c: u8| {
        char::from(c)
            .to_digit(16)
            .ok_or_else(|| err!("bytecode is not hex"))
    };
    if hex.is_empty() || !hex.len().is_multiple_of(2) {
        return Err(err!("bytecode is not hex"));
    }
    hex.as_bytes()
        .chunks(2)
        .map(|pair| Ok((digit(pair[0])? * 16 + digit(pair[1])?) as u8))
        .collect()
}
