//! The names of the knob of a mapping: as the firmware writes them for a stock knob, and the module's name and the knob's label for a module's.
use super::{Host, Midi};
use crate::mappings::{Mapping, MODULE, STOCK};
use crate::panel::LABEL_BYTES;
use crate::stock_knob::{self, NAME_WORD, OWNER_NAME_WORD, SHORT_NAME_WORD};
use dkrt_abi::binding::TargetId;
use dkrt_abi::core_api::{CoreApi, MODULE_TITLE_BYTES};
use dkrt_abi::mem::cstr_len;
use dkrt_abi::provider::Status;
use dkrt_abi::PROVIDER_BASE;
use dkrt_sdk::{E_CONTRACT, E_NOT_FOUND, E_UNMAPPABLE};

/// The bytes of a short name.
pub const SHORT_BYTES: usize = 16;

/// The names of one knob (`dk_midi_names`), each ended by NUL when shorter than its field.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(C)]
pub struct Names {
    /// The knob's long name.
    pub name: [u8; LABEL_BYTES],
    /// Whose knob it is: the firmware's name for it, or the module's name.
    pub owner: [u8; LABEL_BYTES],
    /// The firmware's short name; empty for a module's knob.
    pub short_name: [u8; SHORT_BYTES],
}

impl Names {
    pub const EMPTY: Names = Names {
        name: [0; LABEL_BYTES],
        owner: [0; LABEL_BYTES],
        short_name: [0; SHORT_BYTES],
    };
}

/// The text at `at` in the firmware's memory, cut to `to`; `to` is NUL-padded already.
fn text<C: CoreApi>(core: &C, at: u32, to: &mut [u8]) {
    for (i, byte) in to.iter_mut().enumerate() {
        // SAFETY: a text of a parameter row, ended by NUL
        *byte = if at == 0 {
            0
        } else {
            unsafe { core.rd8(at + i as u32) as u8 }
        };
        if *byte == 0 {
            break;
        }
    }
}

impl<H: Host> Midi<H> {
    /// Fill `out` with the names of the knob of `m`. `E_NOT_FOUND`: the module of the knob is not loaded. `E_UNMAPPABLE`: no such stock knob. `E_CONTRACT`: the
    /// kind of the target is wrong.
    pub fn names<C: CoreApi>(&self, core: &C, m: &Mapping, out: &mut Names) -> Result<(), Status> {
        *out = Names::EMPTY;
        match m.target_kind() {
            STOCK => {
                let row = self.host.stock_row(core, u32::from(m.code));
                let row = row
                    .filter(|&row| stock_knob::is_knob(row))
                    .ok_or(E_UNMAPPABLE)?;
                if m.param != TargetId::new(0, 0)
                    && m.param != TargetId::new(stock_knob::check(row), 0)
                {
                    return Err(E_UNMAPPABLE);
                }
                text(core, row[NAME_WORD], &mut out.name);
                text(core, row[OWNER_NAME_WORD], &mut out.owner);
                text(core, row[SHORT_NAME_WORD], &mut out.short_name);
                Ok(())
            }
            MODULE => {
                self.host.parameter_label(m.param, &mut out.name)?;
                module_name(core, m.param.module.0, &mut out.owner).ok_or(E_NOT_FOUND)
            }
            _ => Err(E_CONTRACT),
        }
    }
}

/// The name of the loaded module whose id has the number `id`: its title, else its id.
fn module_name<C: CoreApi>(core: &C, id: u32, out: &mut [u8; LABEL_BYTES]) -> Option<()> {
    for owner in 1..=PROVIDER_BASE as u8 {
        // SAFETY: a record's name is a NUL-ended field, empty for no module
        let name = unsafe {
            let name = core.module_name(owner);
            core::slice::from_raw_parts(name, cstr_len(name, LABEL_BYTES))
        };
        if name.is_empty() || dkheader::name_hash_bytes(name) != id {
            continue;
        }
        let mut title = [0; MODULE_TITLE_BYTES];
        let name = if core.module_title(owner, &mut title) {
            &title[..]
        } else {
            name
        };
        for (to, from) in out.iter_mut().zip(name) {
            *to = *from;
        }
        return Some(());
    }
    None
}

#[cfg(test)]
mod tests;
