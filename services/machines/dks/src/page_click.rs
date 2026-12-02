//! The page click hooks as assembler (`hooks-click.s`): the machine page's key and turn entries. They are the hooks of every service file of the machines service, the
//! peer-audio file included (it takes no other page hook), so they sit apart from `hooks.rs`. A host build has an empty function for each entry, so that the entry addresses exist.
#[cfg(target_arch = "m68k")]
use core::arch::global_asm;

#[cfg(target_arch = "m68k")]
global_asm!(include_str!("hooks-click.s"));

#[cfg(target_arch = "m68k")]
extern "C" {
    pub fn mf_key_hook();
    pub fn mf_turn_hook();
}
#[cfg(not(target_arch = "m68k"))]
pub extern "C" fn mf_key_hook() {}
#[cfg(not(target_arch = "m68k"))]
pub extern "C" fn mf_turn_hook() {}
