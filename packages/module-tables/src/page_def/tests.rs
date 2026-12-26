use crate::{DeclaredModule, TableKind};
use core::ptr::NonNull;
use dkheader::name_hash;
use dkrt_sdk::declaration as layout;

const BASE: u32 = 0x1000;
const BYTES: usize = layout::PAGE_DEF_BYTES as usize;

#[test]
fn a_page_keeps_the_argument_of_its_callbacks() {
    // one page of nothing but its size and its argument, and the count behind it
    let mut image = [0u8; BYTES + 4];
    image[..4].copy_from_slice(&layout::PAGE_DEF_BYTES.to_be_bytes());
    let at = layout::PAGE_DEF_ARG as usize;
    image[at..at + 4].copy_from_slice(&0x1234_5678u32.to_be_bytes());
    image[BYTES + 3] = 1;
    let exports: Vec<u8> = [
        ("dk_module_pages", 0),
        ("dk_module_pages_count", layout::PAGE_DEF_BYTES),
    ]
    .iter()
    .flat_map(|(name, at)| [name_hash(name).to_be_bytes(), at.to_be_bytes()].concat())
    .collect();
    let len = image.len() as u32;
    // SAFETY: the array outlives the view.
    let module =
        unsafe { DeclaredModule::placed(NonNull::from(&mut image).cast(), BASE, len, &exports) };
    let declaration = module.declaration().expect("the tables are whole");
    assert_eq!(declaration.count(TableKind::Pages), 1);
    assert_eq!(declaration.page(0).expect("reads").arg(), Some(0x1234_5678));
}
