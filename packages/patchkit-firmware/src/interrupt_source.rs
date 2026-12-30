//! `[[interrupt]]` of `ports/fw/interrupt.toml`: the interrupt sources that card code may take, and who may take each. Embedded, so every
//! packer (the CLI, the desktop app, the browser) holds the same list whatever tree it runs on.

use crate::error::*;
use serde::Deserialize;
use std::sync::LazyLock;

/// The text of `ports/fw/interrupt.toml` (see `build.rs`).
const FILE: &str = include!(concat!(env!("OUT_DIR"), "/interrupt_file.rs"));

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InterruptSource {
    pub name: String,
    /// The vector number: the vector word is at the vector table plus `4 vector`.
    pub vector: u32,
    /// The base of the interrupt controller: its mask and level registers.
    pub controller: u32,
    /// The source number in that controller.
    pub source: u32,
    /// The level a handler of this source runs at. Never 7, which no interrupt mask holds off.
    pub level: u32,
    /// The anchor whose address is the stock value of the vector word: the firmware's default handler.
    pub stock: String,
    /// The devices that have the source; never empty.
    pub devices: Vec<String>,
    /// The module ids that may take the source.
    pub users: Vec<String>,
    pub mark: String,
    pub doc: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    interrupt: Vec<InterruptSource>,
}

/// The three interrupt controllers of the MCF5441x: controller `k` has the vectors from `64 + 64 k`.
const CONTROLLERS: [u32; 3] = [0xfc04_8000, 0xfc04_c000, 0xfc05_0000];

/// The sources of a file's text: each agrees with itself, and no vector is declared twice.
pub fn parse(text: &str) -> Result<Vec<InterruptSource>> {
    let file: File = toml::from_str(text).map_err(|e| err!("ports/fw/interrupt.toml: {e}"))?;
    for (i, s) in file.interrupt.iter().enumerate() {
        let name = &s.name;
        let k = CONTROLLERS.iter().position(|&c| c == s.controller);
        if name.split('.').nth(2) != Some("interrupt") {
            return Err(err!("{name}: expected <cpu>.<subsystem>.interrupt.<name>"));
        }
        if !(1..64).contains(&s.source)
            || k.is_none_or(|k| s.vector != 64 + 64 * k as u32 + s.source)
        {
            return Err(err!(
                "{name}: vector {} is not source {} of a controller at {:#010x}",
                s.vector,
                s.source,
                s.controller
            ));
        }
        if !(1..=6).contains(&s.level) {
            return Err(err!("{name}: level {} is not 1 to 6", s.level));
        }
        if s.devices.is_empty() {
            return Err(err!("{name}: no devices"));
        }
        if file.interrupt[..i].iter().any(|o| o.vector == s.vector) {
            return Err(err!("{name}: vector {} is declared twice", s.vector));
        }
    }
    Ok(file.interrupt)
}

/// The declared sources. A committed file that does not parse is a defect of the build, told by the test beside this module.
pub fn all() -> &'static [InterruptSource] {
    static ALL: LazyLock<Vec<InterruptSource>> = LazyLock::new(|| parse(FILE).unwrap_or_default());
    &ALL
}

#[cfg(test)]
mod tests;
