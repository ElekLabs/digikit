//! `DspPart::admit`: a real load always wins a voice row.
use super::*;
use crate::type_numbers::TypeNumbers;
use crate::voices::Voices;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::*;
use dkrt_abi::mem::{iw, rd32};
use dkrt_sdk::*;

impl Voices {
    /// `DspPart::admit`: a real load always wins a voice row. When fewer free rows exist than voices that have no placeholder or own row of their type, the placeholders of
    /// other numbers are freed (the type word first, then the disabled word) until the rows are there, and `gave` is told each type: the caller turns its machine row into a gap
    /// row and logs it. `E_BUSY` when the DSP did not take a write (nothing is reserved yet; the load is tried again).
    pub(crate) unsafe fn make_room<C: CoreApi>(
        &mut self,
        core: &C,
        numbers: &TypeNumbers,
        job: &Job,
        gave: &mut dyn FnMut(u32),
    ) -> i32 {
        if dyndsp(core).is_null() {
            return OK;
        }
        let types_of_job = |t: u32| {
            let mut i = 0;
            while i < job.nvoice as usize {
                let e = job.voices.add(job.vstride as usize * i);
                if numbers.resolve(core, rd32(e.add(VOICE_TYPE as usize))) == t {
                    return true;
                }
                i += 1;
            }
            false
        };
        let mut need = 0;
        let mut i = 0;
        while i < job.nvoice as usize {
            let e = job.voices.add(job.vstride as usize * i);
            let t = numbers.resolve(core, rd32(e.add(VOICE_TYPE as usize)));
            let mut have = false;
            let mut k = 0;
            while k < MAX_ROWS {
                if (self.rows.is_placeholder(k)
                    || (self.rows.owner(k) as u32 == core.live_op() && self.rows.owner(k) != 0))
                    && self.rows.type_of(k) == t
                {
                    have = true;
                }
                k += 1;
            }
            if !have {
                need += 1;
            }
            i += 1;
        }
        let mut free = capacity::free_rows(self.rows.owners(), iw(dyndsp(core), I_VFREE));
        while free < need {
            let mut pick = MAX_ROWS;
            let mut k = 0;
            while k < MAX_ROWS {
                if self.rows.is_placeholder(k) && !types_of_job(self.rows.type_of(k)) {
                    pick = k;
                }
                k += 1;
            }
            if pick == MAX_ROWS {
                break; // `check_rows` counted exactly these rows: nothing more to give
            }
            let t = self.rows.type_of(pick);
            if !self.free_placeholder(core, pick) {
                return E_BUSY;
            }
            gave(t);
            free += 1;
        }
        OK
    }
}
