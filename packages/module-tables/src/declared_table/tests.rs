use crate::{DeclaredModule, Table, TableFault, TableKind};
use core::ptr::NonNull;
use dkheader::name_hash;
use dkrt_sdk::declaration::EFFECT_DEF_BYTES;

const BASE: u32 = 0x1000;

/// An effect table of one entry at offset 0 and its count behind it.
fn image(size: u32) -> [u8; EFFECT_DEF_BYTES as usize + 4] {
    let mut out = [0; EFFECT_DEF_BYTES as usize + 4];
    out[..4].copy_from_slice(&size.to_be_bytes());
    out[EFFECT_DEF_BYTES as usize + 3] = 1;
    out
}

fn items(names: &[(&str, u32)]) -> Vec<u8> {
    names
        .iter()
        .flat_map(|(name, at)| [name_hash(name).to_be_bytes(), at.to_be_bytes()].concat())
        .collect()
}

fn read(image: &mut [u8], exports: &[u8]) -> Result<Table, TableFault<()>> {
    let len = image.len() as u32;
    // SAFETY: the array outlives the view.
    let module = unsafe { DeclaredModule::placed(NonNull::from(image).cast(), BASE, len, exports) };
    module.declared_table(TableKind::Effects)
}

#[test]
fn a_table_is_found_by_its_two_exports() {
    let both = items(&[
        ("dk_module_effects", 0),
        ("dk_module_effects_count", EFFECT_DEF_BYTES),
    ]);
    assert_eq!(
        read(&mut image(EFFECT_DEF_BYTES), &both).unwrap().count(),
        1
    );
    assert_eq!(read(&mut image(EFFECT_DEF_BYTES), &[]), Ok(Table::NONE));
}

#[test]
fn a_table_without_its_count_and_a_short_entry_do_not_read() {
    let no_count = items(&[("dk_module_effects", 0)]);
    assert_eq!(
        read(&mut image(EFFECT_DEF_BYTES), &no_count),
        Err(TableFault::NotWhole)
    );
    let both = items(&[
        ("dk_module_effects", 0),
        ("dk_module_effects_count", EFFECT_DEF_BYTES),
    ]);
    assert_eq!(
        read(&mut image(EFFECT_DEF_BYTES - 4), &both),
        Err(TableFault::Refused(()))
    );
}
