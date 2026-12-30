use super::backend::Backend;
use dkrt_abi::link::Sequence;
use dkrt_abi::package_platform::PackagePlatform;
use dkrt_sdk::*;

/// The words of core/dsp-link's slot block (window 0 words 0 to 15; `[dsp.slots]` of sdk/sdk.toml): a hook stub of the image reads one, zero takes the stock path.
pub const DSP_SLOT_WORDS: u32 = dkheader::DSP_SLOT_WORDS;
/// Bytes of the slot block: it lies directly below the area in the byte addresses of window 0 (`dl_send` takes them).
const DSP_SLOT_BYTES: u32 = 4 * DSP_SLOT_WORDS;

/// The slots one record claimed: (slot index, value) and whether a write of them was sent (so that teardown must clear them).
#[derive(Clone, Copy)]
struct DspClaim {
    rec: u8,
    used: bool,
    n: usize,
    slots: [(u32, u32); dkheader::SLOTS_MAX as usize],
    sent: bool,
}

const NO_CLAIM: DspClaim = DspClaim {
    rec: 0,
    used: false,
    n: 0,
    slots: [(0, 0); dkheader::SLOTS_MAX as usize],
    sent: false,
};

/// The DSP items of one record: the slots it fills, (index in the slot block, the pc of its dispatch code).
pub struct DspItems<'a> {
    pub slots: &'a [(u32, u32)],
}

/// The DSP backend: the slot writes of a service file whose DSP code is in the area. `install` claims the slots (a slot has one owner); the write itself is one
/// `Sequence` through window 0 that the DSP loader sends after the code is acknowledged (`sequence`), and the clear is the same sequence of zeros (`clear_sequence`).
/// `restore` drops the claim. The slot words are DSP memory: the stub reads them once per call, so a slot is zero before the code behind it is freed.
pub struct DspInstaller {
    claims: [DspClaim; dkrt_sdk::PROVIDER_MAX],
}

impl DspInstaller {
    pub const fn new() -> DspInstaller {
        DspInstaller {
            claims: [NO_CLAIM; dkrt_sdk::PROVIDER_MAX],
        }
    }

    fn of(&self, rec: u8) -> Option<&DspClaim> {
        self.claims.iter().find(|c| c.used && c.rec == rec)
    }

    /// Whether `rec` holds a claim.
    pub fn claimed(&self, rec: u8) -> bool {
        self.of(rec).is_some()
    }

    /// The write of the slots of `rec`: one sequence of window 0 steps (the byte address of each slot word in the area's addressing: the block lies below
    /// `area_base`), or `None` when `rec` claims no slot. Marks the claim as sent: the slots may be live from here on.
    pub fn sequence(&mut self, rec: u8, area_base: u32) -> Option<Sequence> {
        let c = self.claims.iter_mut().find(|c| c.used && c.rec == rec)?;
        let mut s = Sequence::new();
        let mut i = 0;
        while i < c.n {
            s.push(
                0,
                area_base - DSP_SLOT_BYTES + 4 * c.slots[i].0,
                c.slots[i].1,
            );
            i += 1;
        }
        c.sent = true;
        (s.n != 0).then_some(s)
    }

    /// The sequence of zeros that clears the slots of `rec`, or `None` when no write of them was ever sent.
    pub fn clear_sequence(&self, rec: u8, area_base: u32) -> Option<Sequence> {
        let c = self.of(rec)?;
        if !c.sent {
            return None;
        }
        let mut s = Sequence::new();
        let mut i = 0;
        while i < c.n {
            s.push(0, area_base - DSP_SLOT_BYTES + 4 * c.slots[i].0, 0);
            i += 1;
        }
        (s.n != 0).then_some(s)
    }
}

impl Backend for DspInstaller {
    type Items<'a> = DspItems<'a>;
    unsafe fn install<P: PackagePlatform>(
        &mut self,
        _p: &P,
        rec: u8,
        items: &DspItems<'_>,
    ) -> Result<(), i32> {
        if items.slots.is_empty() {
            return Ok(());
        }
        if items.slots.len() > dkheader::SLOTS_MAX as usize {
            return Err(E_FORMAT);
        }
        let mut i = 0;
        while i < items.slots.len() {
            let (idx, _) = items.slots[i];
            if idx >= DSP_SLOT_WORDS {
                return Err(E_RANGE);
            }
            // a slot has one owner, also within one item list
            if self
                .claims
                .iter()
                .any(|c| c.used && c.slots[..c.n].iter().any(|s| s.0 == idx))
                || items.slots[..i].iter().any(|s| s.0 == idx)
            {
                return Err(E_PLAN_OWNER);
            }
            i += 1;
        }
        let at = match self.claims.iter().position(|c| !c.used) {
            Some(a) => a,
            None => return Err(E_PLAN_FIT),
        };
        let mut c = NO_CLAIM;
        c.rec = rec;
        c.used = true;
        c.n = items.slots.len();
        c.slots[..c.n].copy_from_slice(items.slots);
        self.claims[at] = c;
        Ok(())
    }
    unsafe fn restore<P: PackagePlatform>(&mut self, _p: &P, rec: u8) {
        if let Some(c) = self.claims.iter_mut().find(|c| c.used && c.rec == rec) {
            *c = NO_CLAIM;
        }
    }
    fn count(&self) -> usize {
        self.claims.iter().filter(|c| c.used).map(|c| c.n).sum()
    }
}

#[cfg(test)]
mod tests;
