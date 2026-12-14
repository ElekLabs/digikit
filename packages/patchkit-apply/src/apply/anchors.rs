//! The anchors of a port against the stock image they were resolved from: `patchkit port verify`, with the same check `apply` makes for the anchors a patch uses
//! (`verify_anchor`: the sha256 of the bytes at the anchor). Nothing is patched, booted or resolved.

use super::{Mem, verify_anchor};
use crate::error::*;
use crate::firmware::Firmware;
use crate::port::Registry;

/// The result of one image: the port it belongs to, how many anchors were checked and every difference found.
pub struct PortCheck {
    pub port: String,
    pub checked: usize,
    pub problems: Vec<String>,
}

/// Every anchor of the port of the stock image `fw_bytes` against the image: its bytes must hash to the committed sha256 (the anchors of kind `sites` are checked by
/// the parameter framework against its own scan), and every hook must name a declared site anchor. All differences are reported, not the first. `None` when the
/// image is no firmware or no port belongs to it.
pub fn verify_port(fw_bytes: &[u8], reg: &Registry) -> Result<Option<PortCheck>> {
    let Ok(fw) = Firmware::parse(fw_bytes) else {
        return Ok(None);
    };
    let Some(port) = reg.find(&fw.syx_sha256) else {
        return Ok(None);
    };
    let mem = Mem::load(&fw, port)?;
    let mut problems = vec![];
    let mut checked = 0;
    for a in port.anchor.iter().filter(|a| a.kind != "sites") {
        checked += 1;
        if let Err(e) = verify_anchor(&mem, a) {
            problems.push(format!("{}: {}", port.id(), e.0));
        }
    }
    for h in &port.hook {
        if port.anchor(&h.site).is_none() {
            problems.push(format!(
                "{}: hook {}: its site {} is not an anchor of the port",
                port.id(),
                h.name,
                h.site
            ));
        }
    }
    Ok(Some(PortCheck {
        port: port.id(),
        checked,
        problems,
    }))
}
