//! All ports of a build.

use crate::error::*;
use crate::port::Port;

/// All ports known to a build, keyed by stock `.syx` sha256.
#[derive(Clone, Debug, Default)]
pub struct Registry {
    pub ports: Vec<Port>,
}

impl Registry {
    pub fn from_texts<'a>(texts: impl IntoIterator<Item = &'a str>) -> Result<Registry> {
        let mut ports = vec![];
        for t in texts {
            ports.push(Port::parse(t)?);
        }
        Ok(Registry { ports })
    }

    pub fn find(&self, syx_sha256: &str) -> Option<&Port> {
        self.ports.iter().find(|p| p.port.syx_sha256 == syx_sha256)
    }

    pub fn by_id(&self, id: &str) -> Option<&Port> {
        self.ports.iter().find(|p| p.id() == id)
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Registry {
    /// Every port of `ports/`: its folders that hold a `port.toml`, in name order.
    pub fn from_dir(dir: &std::path::Path) -> Result<Registry> {
        let mut texts = vec![];
        for p in crate::files::port_dirs(dir)? {
            texts.push(crate::files::port_text(&p)?);
        }
        Registry::from_texts(texts.iter().map(|s| s.as_str()))
    }
}
