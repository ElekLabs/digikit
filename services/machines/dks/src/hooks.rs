//! Every hook of the machines service as assembler (ColdFire, GNU syntax): `hooks-common.s` (the page entries, one routine for both devices), `hooks-dt2.s`, `hooks-dn2.s` and `hooks-click.s` (the page key and turn entries), `hooks-draw.s` (the page draw entry) and `hooks-choices.s` (the end of the frame builder's smoother), the last three also in the peer-audio file, and `hooks-pages.s` (the peer-audio file's own code entries), in one
//! object (a hook is declared for its device only, `module.toml` `devices` and the `service!` call). The files are plain `.s`, included here only, so that the host tests of core/rows
//! assemble them as they are (`tests/test_pk_machines_fw.py`). They read the table `DKRT_MF_TAB` (`lib.rs`) and call `dks_page_key` and `dks_page_turn` (`fw.rs`).
#[cfg(target_arch = "m68k")]
use core::arch::global_asm;

// The assembler is ColdFire code. The peer-audio file takes only the click entries (`hooks-click.s`), so the stock hooks are not assembled into it. A host build (the assembly test of the runtime runs the declarations of `service!`) has an empty function for each entry, so that the entry
// addresses exist.
#[cfg(all(target_arch = "m68k", not(feature = "peer-audio")))]
global_asm!(include_str!("hooks-common.s"));
#[cfg(all(target_arch = "m68k", not(feature = "peer-audio")))]
global_asm!(include_str!("hooks-dt2.s"));
#[cfg(all(target_arch = "m68k", not(feature = "peer-audio")))]
global_asm!(include_str!("hooks-dn2.s"));
#[cfg(all(target_arch = "m68k", feature = "peer-audio"))]
global_asm!(include_str!("hooks-pages.s"));
#[cfg(target_arch = "m68k")]
global_asm!(include_str!("hooks-choices.s"));
#[cfg(target_arch = "m68k")]
global_asm!(include_str!("hooks-click.s"));
#[cfg(target_arch = "m68k")]
global_asm!(include_str!("hooks-draw.s"));
