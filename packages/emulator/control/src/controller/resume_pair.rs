//! `firmware.load`'s `resume_pair {token, main, core, snap, dsp}`: a snapshot pair from outside the store.

use super::*;
use crate::engine::ImportPair;

pub(super) fn parse_resume_pair(value: Option<&Value>) -> Result<Option<ImportPair>, RpcError> {
    let Some(value) = value else {
        return Ok(None);
    };
    let field = |name: &str| {
        value[name]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| RpcError::bad_params(format!("resume_pair.{name} is a string")))
    };
    Ok(Some(ImportPair::new(
        field("token")?.to_string(),
        field("main")?.to_string(),
        field("core")?.to_string(),
        field("snap")?.into(),
        field("dsp")?.into(),
    )))
}
