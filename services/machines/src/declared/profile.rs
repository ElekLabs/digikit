//! The device facts of the lowering (`Profile`).
use crate::device::service_device::ServiceDevice;
use dkrt_abi::mem::iw;
use dkrt_sdk::rows::ROW_SLOT;
use dkrt_svc_rows::rows_info::w;

/// The row templates below the sample slot role.
const TPLS: usize = ROW_SLOT as usize;

/// The device facts of the lowering (a copy of the words of `rows_info` from 65; see core/rows).
#[derive(Clone, Copy)]
pub struct Profile {
    pub device: u32,
    /// The device keeps a machine's knobs in page rows (Digitone II).
    pub pages: bool,
    pub slot_base: u32,
    pub clone_of: u32,
    pub level: u32,
    pub own_dsp: bool,
    pub tune_code: u32,
    pub tune_slot: u32,
    pub level_code: u32,
    pub level_knob: u32,
    pub nslots: u32,
    pub slots: [u32; 8],
    /// The words with no knob position that the device offers a machine (finding 253), 0 past the last.
    pub words: &'static [u8],
    /// The parameter table index of knob position 0, and the gap of `gap` indexes after every `group` knobs (0: none). The DSP's frame holds a track's knob halfwords
    /// the same way, so a word of the sound has its halfword among them.
    pub mirror: (u32, u32, u32),
    /// Stock rows by row template: encoder, fader, pan, onoff, tune, play (the roles below `ROW_SLOT`).
    pub tpl: [u32; TPLS],
}

impl Profile {
    /// The facts of `rows_info` version 3 (`inf`).
    pub unsafe fn read(inf: *const u32) -> Profile {
        let mut p = Profile {
            device: iw(inf, w::DEVICE),
            pages: iw(inf, w::PG_ROWS) != 0,
            slot_base: iw(inf, w::SLOT_BASE),
            clone_of: iw(inf, w::P_CLONE),
            level: iw(inf, w::P_LEVEL),
            own_dsp: iw(inf, w::P_OWN) != 0,
            tune_code: iw(inf, w::P_TUNE),
            tune_slot: iw(inf, w::P_TUNE_SLOT),
            level_code: iw(inf, w::P_LEVEL_CODE),
            level_knob: iw(inf, w::P_LEVEL_KNOB),
            nslots: iw(inf, w::P_NSLOTS).min(8),
            slots: [0; 8],
            words: ServiceDevice::native_words(iw(inf, w::DEVICE)),
            mirror: (
                iw(inf, w::MIRROR_BASE),
                iw(inf, w::MIRROR_GROUP),
                iw(inf, w::MIRROR_GAP),
            ),
            tpl: [0; TPLS],
        };
        let mut i = 0;
        while i < 8 {
            p.slots[i] = iw(inf, w::P_SLOTS + i);
            i += 1;
        }
        i = 0;
        while i < TPLS {
            p.tpl[i] = iw(inf, w::P_TPL + i);
            i += 1;
        }
        p
    }
}
