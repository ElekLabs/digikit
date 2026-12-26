//! The sample client a module takes: one client slot of the sample pools of `services/samples`, which its packed file claims from the pool `samples.clients`
//! (docs/design/module-limits.md). The claim is what the module takes at run time, so it follows the backing the service has on the device:
//!
//! - a DSP section with a sample track table takes a slot when the module loads (`services/samples/src/dsp.rs`);
//! - `dk_sample_pool_open` takes a slot only where a sample store keeps the pools (`pool/backing.rs`). Elsewhere it finds the module's track table, or nothing.
//!
//! The service takes the store where the image offers one, which `core/peer-audio` builds from `[adapter.peer_audio]` of the device file: the same block is what the
//! packer reads here, and its `voice_types` is the pool's limit on such a device.

use crate::devdata::DeviceInfo;
use crate::dko::Dko;

const OPEN: &str = "dk_sample_pool_open";

/// Whether the ColdFire object of a module imports `dk_sample_pool_open`.
pub(crate) fn opens_a_pool(cf: &Dko) -> bool {
    cf.relocs.iter().any(|r| r.symbol == OPEN)
        && !cf
            .symbols
            .iter()
            .any(|s| s.name == OPEN && s.section.is_some())
}

/// The claim of a module's file for `device` (none: a file packed for no one device): 1 client of `samples.clients`, or none.
pub(crate) fn claim(
    device: Option<&DeviceInfo>,
    track_table: bool,
    opens_a_pool: bool,
) -> Option<dkheader::Claim> {
    let sample_store = device.is_some_and(|d| d.peer_pool_entries.is_some());
    (track_table || (opens_a_pool && sample_store)).then(|| dkheader::Claim {
        owner: dkheader::name_hash("samples"),
        resource: dkheader::name_hash("clients"),
        count: 1,
    })
}

#[cfg(test)]
mod tests;
