//! The `DspPart` of the owner `Machines` (an `impl` block of the owner, in its folder: the loader's steps themselves are `crate::voices::dsp`): the steps of the DSP loader that name the voice rows (`dsp/*`), the voice type's attribution and the machine guard's diagnostics.
use super::{status, Machines};
use crate::voices::dsp;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::{DspSec, Job};
use dkrt_abi::provider::{DspPart, Status};
use dkrt_abi::service::{Claim, RowWrite};
use dkrt_sdk::fault::{DIAG_WORDS, SITE_VOICE, SITE_VOICE_ROW};

impl<C: CoreApi> DspPart<C> for Machines {
    fn check_sections(&mut self, core: &C, sec: &DspSec, job: &mut Job) -> Result<(), Status> {
        // SAFETY: `sec` was validated by the loader (the header and the section bounds); the entries are read inside it
        status(unsafe { dsp::check_sections(core, sec, job) })
    }

    fn check_rows(&mut self, core: &C, sec: &DspSec) -> Result<(), Status> {
        // SAFETY: as above
        status(unsafe { self.voices.check_rows(core, &self.numbers, sec) })
    }

    fn check_types(&mut self, core: &C, sec: &DspSec) -> Result<(), Status> {
        // SAFETY: as above
        status(unsafe { self.voices.check_types(core, &self.numbers, sec) })
    }

    /// A real load always wins a voice row: the placeholders of other numbers are freed, and the parking state is told which machine rows fell back to a gap row.
    fn admit(&mut self, core: &C, job: &Job) -> Result<(), Status> {
        // SAFETY: `job` is the loader's job: its voice entries lie in the section checked before
        status(unsafe {
            // the machine rows the parking state is told about are this crate's registry
            {
                let (parking, reg, numbers) = (&mut self.parking, &mut self.reg, &self.numbers);
                self.voices.make_room(core, numbers, job, &mut |t| {
                    parking.give_way(core, reg, numbers, t)
                })
            }
        })
    }

    fn claim(&mut self, core: &C, c: &mut Claim) {
        // SAFETY: `c` is the loader's claim of one module: its job entries lie in the section checked before
        unsafe { self.voices.claim(core, &self.reg.types, &self.numbers, c) }
    }

    fn release(&mut self, core: &C, module: usize) {
        // SAFETY: the rows are the service's own
        unsafe { self.voices.release(core, &self.reg.types, module) }
    }

    fn clear(&mut self, core: &C, module: usize) -> bool {
        // SAFETY: as above
        unsafe {
            self.voices
                .clear(core, &self.reg.types, &self.numbers, module)
        }
    }

    fn row_step(
        &mut self,
        core: &C,
        module: usize,
        want: &mut u32,
        write: bool,
    ) -> Option<RowWrite> {
        // SAFETY: as above
        unsafe { self.voices.next_word(core, module, want, write) }
    }

    // a voice site names a machine type, which a voice row of a module holds; every other site is not this service's
    fn attribute(&mut self, _: &C, site: u32, id: u32) -> Option<usize> {
        if site == SITE_VOICE {
            self.voices.module_of_type(id)
        } else if site == SITE_VOICE_ROW {
            self.voices.module_of_row((id >> 16) as usize)
        } else {
            None
        }
    }

    fn diag(&mut self, core: &C, words: &[u32; DIAG_WORDS]) {
        // SAFETY: the guard's memory is this crate's table
        unsafe { crate::voices::voice_faults::diag(core, words) }
    }
}
