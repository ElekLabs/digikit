//! `patchkit-tools records --check FILE|-` and `--problems FILE|-`: the rule of each record kind's owning service over a record block
//! (`record_rules`). The decoder of the block is `patchkit records --json`; the rule needs the service crates, which `patchkit` does not link.

use crate::record_rules;
use patchkit::error::*;
use patchkit::records_cli::read_block;
use patchkit::register;

/// One kind (service hash, local kind) with its record bodies.
type KindBodies<'a> = ((u32, u32), Vec<&'a [u8]>);

/// The records of the block BYTES grouped by kind, each kind's bodies in file order. The block's layout is the register table's (header of 16 bytes, then for each record the service hash, the local kind and the length as two 16-bit halves, and the body).
fn bodies_by_kind(bytes: &[u8]) -> Result<Vec<KindBodies<'_>>> {
    let word = |at: usize| -> Result<u32> {
        bytes
            .get(at..at + 4)
            .map(|b| u32::from_be_bytes(b.try_into().unwrap()))
            .ok_or_else(|| Error("record block: read past the end".into()))
    };
    if word(0)? != register::MAGIC || word(4)? != register::VERSION {
        return Err(Error("record block: magic or version".into()));
    }
    let mut groups: Vec<KindBodies<'_>> = vec![];
    let mut at = register::HEADER;
    for _ in 0..word(12)? {
        let (service, kind_len) = (word(at)?, word(at + 4)?);
        let (kind, len) = (kind_len >> 16, (kind_len & 0xffff) as usize);
        let body = bytes
            .get(at + 8..at + len)
            .filter(|_| len >= 8)
            .ok_or_else(|| Error("record block: a record runs past the end".into()))?;
        match groups.iter_mut().find(|g| g.0 == (service, kind)) {
            Some(g) => g.1.push(body),
            None => groups.push(((service, kind), vec![body])),
        }
        at += len;
    }
    Ok(groups)
}

/// The problems the owning services find in the block BYTES, one sentence each (empty when the block is good).
pub fn block_problems(bytes: &[u8]) -> Result<Vec<String>> {
    let mut out = vec![];
    for ((service, kind), bodies) in bodies_by_kind(bytes)? {
        let name = dkheader::KIND_NAMES
            .iter()
            .find(|k| (k.1, k.2) == (service, kind))
            .map_or("?", |k| k.0);
        for p in record_rules::validate(service, kind, &bodies) {
            out.push(format!("{name}: {p}"));
        }
    }
    Ok(out)
}

const USAGE: &str = "usage: patchkit-tools records (--check | --problems) FILE|-";

/// The subcommand: arguments after `records`.
pub fn run(rest: &[String]) -> Result<()> {
    let files: Vec<&String> = rest.iter().filter(|a| !a.starts_with("--")).collect();
    let [f] = files.as_slice() else {
        return Err(Error(USAGE.into()));
    };
    let problems = block_problems(&read_block(f)?)?;
    if rest.iter().any(|a| a == "--problems") {
        println!("{}", serde_json::json!(problems));
    } else if rest.iter().any(|a| a == "--check") {
        if !problems.is_empty() {
            return Err(Error(format!(
                "the records are refused:\n  {}",
                problems.join("\n  ")
            )));
        }
        println!("records ok");
    } else {
        return Err(Error(USAGE.into()));
    }
    Ok(())
}
