//! Every hook of the machines service as assembler (ColdFire, GNU syntax): `hooks-common.s` (the page entries, one routine for both devices), `hooks-dt2.s`, `hooks-dn2.s` and `hooks-click.s` (the page key and turn entries, also the hooks of the peer-audio file), in one
//! object (a hook is declared for its device only, `module.toml` `devices` and the `service!` call). The files are plain `.s`, included here only, so that the host tests of core/rows
//! assemble them as they are (`tests/test_pk_machines_fw.py`). They read the table `DKRT_MF_TAB` (`lib.rs`) and call `dks_page_key` and `dks_page_turn` (`fw.rs`).
#[cfg(target_arch = "m68k")]
use core::arch::global_asm;

// The assembler is ColdFire code. The peer-audio file takes only the click entries (`hooks-click.s`) and the knob call (`hooks-glyph.s`), so the stock hooks are not assembled into it. A host build (the assembly test of the runtime runs the declarations of `service!`) has an empty function for each entry, so that the entry
// addresses exist.
#[cfg(all(target_arch = "m68k", not(feature = "peer-audio")))]
global_asm!(include_str!("hooks-common.s"));
#[cfg(all(target_arch = "m68k", not(feature = "peer-audio")))]
global_asm!(include_str!("hooks-dt2.s"));
#[cfg(all(target_arch = "m68k", not(feature = "peer-audio")))]
global_asm!(include_str!("hooks-dn2.s"));
#[cfg(target_arch = "m68k")]
global_asm!(include_str!("hooks-glyph.s"));
#[cfg(all(target_arch = "m68k", not(feature = "peer-audio")))]
global_asm!(include_str!("hooks-glyph-multi.s"));
#[cfg(target_arch = "m68k")]
global_asm!(include_str!("hooks-click.s"));

macro_rules! entries {
    ($($(#[$m:meta])* $name:ident,)*) => {
        $(
            #[cfg(target_arch = "m68k")]
            extern "C" {
                $(#[$m])*
                pub fn $name();
            }
            #[cfg(not(target_arch = "m68k"))]
            $(#[$m])*
            pub extern "C" fn $name() {}
        )*
    };
}

entries! {
    // both devices: the machine page's draw and code (the stock tail is bound per firmware); the key and turn are the click entries (`hooks-click.s`)
    mf_draw_hook,
    mf_code_hook,
    mf_key_hook,
    mf_turn_hook,
    // both devices: the machine list getter
    mf_list_getter,
    // the knob call of the cell paint: the stock paint (all devices, `mf_glyph_a4`) and the Digitone II's own paint of its multi-source page (`mf_glyph_a5`)
    mf_glyph_a4,
    mf_glyph_a5,
    // Digitakt II
    mf_clone5,
    mf_typearg,
    mf_srcpage,
    // Digitone II
    mf_group,
    mf_typemap0,
    mf_typemap1,
    mf_typemap2,
    mf_frametype,
    mf_reader,
    mf_owner,
}
