use super::ModuleMemory;
use core::ptr::NonNull;
use dkrt_abi::image::BaseRelocations;

#[test]
fn a_text_of_a_staged_image_ends_where_its_bss_begins_and_not_past_the_image() {
    let mut file = *b"ab\0cd";
    let image = NonNull::from(&mut file).cast();
    // 5 bytes held, then 3 of bss
    // SAFETY: the array outlives both views.
    let (staged, no_bss) = unsafe {
        (
            ModuleMemory::staged(image, 5, 8, BaseRelocations::NONE),
            ModuleMemory::of(image, 0x1000, 5),
        )
    };
    let at = |offset| super::STAGED_BASE + offset;
    assert_eq!(staged.text(at(3), 8), Some(&b"cd"[..]));
    assert_eq!(staged.text(at(3), 1), None);
    assert_eq!(staged.text(at(6), 8), Some(&b""[..]));
    assert_eq!(staged.text(at(8), 8), None);
    // with no bss the same text has no end
    assert_eq!(no_bss.text(0x1003, 8), None);
}
