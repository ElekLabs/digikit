use super::{LoadedModule, STAGED_BASE};
use crate::{Fault, Memory, Relocations};
use core::ptr::NonNull;

/// The image offsets of the words that are pointers.
#[derive(Clone, Copy)]
struct Pointers(&'static [u32]);

impl Relocations for Pointers {
    const NONE: Pointers = Pointers(&[]);

    fn bases_at(&self, offset: u32) -> u32 {
        self.0.iter().filter(|&&at| at == offset).count() as u32
    }
}

const BASE: u32 = 0x1000;

fn placed(image: &mut [u8]) -> LoadedModule<Pointers> {
    let len = image.len() as u32;
    // SAFETY: each test keeps its array for as long as the view.
    unsafe { LoadedModule::placed(NonNull::from(image).cast(), BASE, len) }
}

#[test]
fn a_read_outside_the_image_or_at_an_odd_address_is_a_fault() {
    let mut image = [0, 0, 0, 7, 0, 0];
    let m = placed(&mut image);
    assert_eq!(m.word(BASE), Ok(7));
    assert_eq!(m.word(BASE + 2), Ok(0x0007_0000));
    for at in [BASE - 2, BASE + 4, BASE + 1, u32::MAX - 1] {
        assert_eq!(m.word(at), Err(Fault::Outside));
    }
    assert!(m.contains(BASE, 6));
    assert!(!m.contains(BASE, 7));
    assert!(!m.contains(BASE, 0));
    assert!(!m.contains(BASE, u32::MAX));
}

#[test]
fn a_pointer_has_the_base_added_where_a_staged_image_is_still_unrelocated() {
    let mut image = [0; 8];
    // SAFETY: the array outlives the view.
    let staged: LoadedModule<Pointers> =
        unsafe { LoadedModule::staged(NonNull::from(&mut image).cast(), 8, 8, Pointers(&[0])) };
    // offset 0 with a relocation is a pointer to the start; without one it is null
    assert_eq!(staged.pointer(STAGED_BASE), Ok(Some(STAGED_BASE)));
    assert_eq!(staged.pointer(STAGED_BASE + 4), Ok(None));
    // a plain read sees the stored word
    assert_eq!(staged.plain(STAGED_BASE), Ok(0));
}

#[test]
fn a_function_is_an_even_address_inside_the_image() {
    let mut image = [0; 8];
    let m = placed(&mut image);
    assert!(m.is_code(BASE + 6));
    assert!(!m.is_code(BASE + 8));
    // known: the packed image takes an odd function address, so such a module packs and is refused at load
    assert!(!m.is_code(BASE + 3));
}

#[test]
fn a_text_of_a_staged_image_ends_where_its_bss_begins_and_not_past_the_image() {
    let mut file = *b"ab\0cd";
    let image: NonNull<u8> = NonNull::from(&mut file).cast();
    // 5 bytes held, then 3 of bss
    // SAFETY: the array outlives both views.
    let (staged, no_bss) = unsafe {
        (
            LoadedModule::staged(image, 5, 8, Pointers::NONE),
            LoadedModule::<Pointers>::placed(image, BASE, 5),
        )
    };
    let at = |offset| STAGED_BASE + offset;
    assert_eq!(staged.text(at(3), 8), Ok(&b"cd"[..]));
    assert_eq!(staged.text(at(3), 1), Err(Fault::NoEnd));
    assert_eq!(staged.text(at(6), 8), Ok(&b""[..]));
    assert_eq!(staged.text(at(8), 8), Err(Fault::Outside));
    // with no bss the same text has no end
    assert_eq!(no_bss.text(BASE + 3, 8), Err(Fault::NoEnd));
}

#[test]
fn an_export_is_found_by_its_name_hash() {
    let mut image = [0; 4];
    let m = placed(&mut image);
    let exports = [0, 0, 0, 9, 0, 0, 0, 2];
    assert_eq!(m.export(&exports, 9), Some(BASE + 2));
    assert_eq!(m.export(&exports, 8), None);
}
