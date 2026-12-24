//! The port of one firmware: its types and the parse of a whole port from text.

use crate::error::*;
use crate::space::Space;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Port {
    pub port: PortInfo,
    pub limits: Limits,
    #[serde(default)]
    pub region: Vec<Region>,
    #[serde(default)]
    pub anchor: Vec<Anchor>,
    #[serde(default)]
    pub hook: Vec<Hook>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PortInfo {
    pub device: String,
    pub version: String,
    pub syx_sha256: String,
    pub main_sha256: String,
    /// The DSP section's hash; absent in the port of a device without a DSP.
    #[serde(default)]
    pub dsp_sha256: Option<String>,
    pub resolved_by: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Limits {
    pub container_max: u64,
    /// 0 on a device without a DSP; a port with a DSP must state both (`Port::parse` refuses a port that leaves one out).
    #[serde(default)]
    pub dsp_stored_max: u64,
    #[serde(default)]
    pub dsp_depacked_max: u64,
    pub main_staged_max: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Region {
    pub name: String,
    pub cpu: String,
    pub start: u64,
    pub end: u64,
    #[serde(default)]
    pub excludes: Vec<[u64; 2]>,
    pub mark: String,
}

fn code() -> String {
    "code".into()
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Anchor {
    pub name: String,
    pub cpu: String,
    /// The image the bytes are read from; absent for MAIN's.
    #[serde(default, skip_serializing_if = "Space::is_main")]
    pub space: Space,
    /// `code` (bytes at `addr`), `data` (likewise) or `value` (`addr` is a number read from the
    /// `len` bytes at `src`, for example the operand of an instruction).
    #[serde(default = "code")]
    pub kind: String,
    pub addr: u64,
    /// SHARC code: the short-word (pc) address.
    #[serde(default)]
    pub pm: Option<u64>,
    pub len: u64,
    pub sha256: String,
    #[serde(default)]
    pub src: Option<u64>,
    pub mark: String,
    pub rule: String,
}

/// A declared hook point: the site anchor, a byte offset from it and how the displaced code is handled.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Hook {
    pub name: String,
    pub site: String,
    #[serde(default)]
    pub offset: i64,
    /// `before` (displaced instructions still run), `replace` (they are dropped) or `retarget`
    pub mode: String,
    /// `regs.clobbers` of the declaration (ports/fw), as written: registers or ranges like `d0-d1`. A guarded stub's scratch register is one of them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clobbers: Vec<String>,
    /// The site facts of a hook that a service uses (`ports/fw` `users`), written by `port_resolve` from the local firmware (`patchkit port-facts`); a hook of
    /// no service has none. No firmware bytes: a length, a kind and a truncated hash. `len` is the bytes of the displaced whole instructions (at least 6, the jump).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub len: Option<u32>,
    /// `raw` (the service redoes the instructions), `tail` (`tail = true` of the declaration) or `stock` (`stock = true`): the last two copy the displaced bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// The first 8 bytes of the sha256 of the displaced bytes, as 16 hex digits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check: Option<String>,
    /// The tail recipe of a relay hook (`ports/fw` `relay = true`): the steps the runtime builds the tail from at claim (`tail_text`: `"copy <offset> <len>"`, `"jsr <address>"`,
    /// `"jmp <address>"`), decided by `Relocator` and written by `port_resolve` (`patchkit port facts`) with the other site facts. Offsets and addresses: no firmware bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tail: Option<Vec<String>>,
    /// Where a `Consumed` action resumes in the built tail (a byte offset; 0 for a relay hook that does not `consumes`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resume: Option<u32>,
    /// Reserved: re-encodings that the displaced bytes need to run elsewhere (a PC-relative operand). Empty today; the port build refuses any.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fixups: Vec<Fixup>,
}

/// One fixup of a copied site (reserved).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Fixup {
    /// Byte offset in the displaced bytes.
    pub at: u32,
    /// The form to re-encode (for example `pcrel16_to_abs32`).
    pub form: String,
}

/// The anchors of a port text that holds no `[port]` table, such as one concern file (`dsp/stage`) or a whole port, in file order. Other tables are ignored.
pub fn anchors_of(text: &str) -> Result<Vec<Anchor>> {
    #[derive(Deserialize)]
    struct Only {
        #[serde(default)]
        anchor: Vec<Anchor>,
    }
    let anchors = toml::from_str::<Only>(text)?.anchor;
    if let Some(name) = duplicate_anchor(&anchors) {
        return Err(err!("anchor `{name}` is declared twice"));
    }
    Ok(anchors)
}

/// The name of an anchor declared twice, if any: the one rule of `Port::parse` and `anchors_of`.
fn duplicate_anchor(anchors: &[Anchor]) -> Option<&str> {
    let mut seen = std::collections::BTreeSet::new();
    anchors
        .iter()
        .find(|a| !seen.insert(a.name.as_str()))
        .map(|a| a.name.as_str())
}

impl Port {
    /// A whole port from its text: `port.toml` and the concern files of its folder joined (`ports/<device>-<version>/`, see `Port::from_dir`), or one document. The
    /// anchors and hooks are sorted by name, the order every file of a folder is written in as a whole.
    pub fn parse(text: &str) -> Result<Port> {
        let mut p: Port = toml::from_str(text)?;
        p.anchor.sort_by(|a, b| a.name.cmp(&b.name));
        p.hook.sort_by(|a, b| a.name.cmp(&b.name));
        // two entries of one name would make a lookup depend on the file order
        if let Some(name) = duplicate_anchor(&p.anchor) {
            return Err(err!(
                "port {}: anchor `{name}` is declared twice",
                p.port.version
            ));
        }
        if let Some(w) = p.hook.windows(2).find(|w| w[0].name == w[1].name) {
            return Err(err!(
                "port {}: hook `{}` is declared twice",
                p.port.version,
                w[0].name
            ));
        }
        // the peer image is a ColdFire program: a peer anchor of another cpu names bytes that cannot exist
        if let Some(a) = p
            .anchor
            .iter()
            .find(|a| a.space == Space::Peer && a.cpu != "cf")
        {
            return Err(err!(
                "port {}: anchor `{}` is in the peer space but its cpu is `{}`; only a `cf` anchor can be",
                p.port.version,
                a.name,
                a.cpu
            ));
        }
        if p.port.dsp_sha256.as_deref().is_some_and(|h| !h.is_empty()) {
            // the field defaults to 0, which would make every DSP image "too big": a port with a DSP has to say its limits
            let raw: toml::Value = toml::from_str(text)?;
            for field in ["dsp_stored_max", "dsp_depacked_max"] {
                if raw.get("limits").and_then(|l| l.get(field)).is_none() {
                    return Err(err!(
                        "port {}: [limits] {field} is missing, and the port has a DSP",
                        p.port.version
                    ));
                }
            }
        }
        if p.port.syx_sha256.len() != 64 {
            return Err(err!("port {}: syx_sha256 is not a sha256", p.port.version));
        }
        Ok(p)
    }

    pub fn id(&self) -> String {
        format!("{}-{}", self.port.device, self.port.version)
    }

    pub fn anchor(&self, name: &str) -> Option<&Anchor> {
        self.anchor.iter().find(|a| a.name == name)
    }

    pub fn hook(&self, name: &str) -> Option<&Hook> {
        self.hook.iter().find(|h| h.name == name)
    }

    pub fn region(&self, name: &str) -> Option<&Region> {
        self.region.iter().find(|r| r.name == name)
    }

    /// Free ranges of a region after its excludes, in address order.
    pub fn region_ranges(&self, name: &str) -> Vec<(u64, u64)> {
        let Some(r) = self.region(name) else {
            return vec![];
        };
        let mut ex = r.excludes.clone();
        ex.sort();
        let mut out = vec![];
        let mut at = r.start;
        for [s, e] in ex {
            if s > at {
                out.push((at, s.min(r.end)));
            }
            at = at.max(e);
        }
        if at < r.end {
            out.push((at, r.end));
        }
        out
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Port {
    /// The port of the folder `dir` (`ports/<device>-<version>/`).
    pub fn from_dir(dir: &std::path::Path) -> Result<Port> {
        Port::parse(&crate::files::port_text(dir)?)
    }
}

#[cfg(test)]
mod tests;
