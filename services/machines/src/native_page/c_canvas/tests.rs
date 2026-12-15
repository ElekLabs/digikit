//! The tag of a `CCanvas`: a call on a copy of the header refuses.
use super::*;
use crate::native_page::canvas::MASK_WORDS;
use crate::native_page::fake_firmware::Clip;

#[test]
fn a_call_on_an_untagged_canvas_draws_nothing() {
    let mut clip = Clip::default();
    let mut mask = [0u32; MASK_WORDS];
    let mut c = Canvas::new(&mut clip, 99, false, &mut mask);
    let mut root = CCanvas::new(&mut c);
    let ok = unsafe { canvas_of(&root as *const CCanvas<Clip>) }.is_some();
    root.magic = 0;
    let copy = unsafe { canvas_of(&root as *const CCanvas<Clip>) }.is_some();
    assert!(ok && !copy);
}
