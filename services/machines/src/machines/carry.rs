//! `State` of the owner: the sticky map and the MISSING machine rows over a reload of the service (layout and checks in `crate::type_numbers::carry`). Absent or refused bytes leave the copy
//! as a first start makes it.
use super::Machines;
use crate::module_records::parking::reads_missing;
use crate::module_records::unload;
use crate::registry::{mach_owner, MAX_MACH};
use crate::type_numbers::assign;
use crate::type_numbers::carry::{Carry, BYTES, VERSION};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::mem::iw;
use dkrt_abi::provider::{State, Status};
use dkrt_svc_rows::rows_info::w;

impl<C: CoreApi> State<C> for Machines {
    const VERSION: u16 = VERSION;
    const ACCEPTS_FROM: u16 = VERSION;

    fn export_max(&self, _: &C) -> usize {
        BYTES
    }

    fn export(&mut self, core: &C, out: &mut [u8]) -> usize {
        let mut held = 0u32;
        // SAFETY: the registry words come from the image through the core
        unsafe {
            let inf = dkrt_svc_rows::rows_info(core);
            if !inf.is_null() {
                let mut k = 0;
                while k < MAX_MACH {
                    if reads_missing(core, &self.reg, inf, iw(inf, w::M_DYN0) + k as u32) {
                        held |= 1 << k;
                    }
                    k += 1;
                }
            }
        }
        Carry::encode(&assign::map_words(), held, out)
    }

    /// The map waits for the plan of numbers that follows the start; the rows that read MISSING are held again now, before any module is installed, so no load can take their
    /// number. Bytes that do not parse change nothing.
    fn import(&mut self, core: &C, from: Option<&[u8]>) -> Result<(), Status> {
        let Some((map, held)) = from.and_then(Carry::decode) else {
            return Ok(());
        };
        self.carry.keep(map);
        // SAFETY: the registry words come from the image through the core
        unsafe {
            let inf = dkrt_svc_rows::rows_info(core);
            if inf.is_null() {
                return Ok(());
            }
            let mut k = 0;
            while k < MAX_MACH {
                if held & (1 << k) != 0 && mach_owner(core, &self.reg.types, k) == 0 {
                    unload::reset_machine_row(core, &mut self.reg, inf, k, true);
                }
                k += 1;
            }
        }
        Ok(())
    }
}
