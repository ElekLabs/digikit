//! The relay recipe of the sequencer's call site on the real DT2 1.17 image (skipped when the image is absent): the ISR's call of the trig builder.

use dkheader::TailStep;
use patchkit::apply::resolve_hook_site;
use patchkit::port::Registry;
use patchkit::relocator::Relocator;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn the_call_site_in_the_vector_121_handler_is_a_call_and_a_jump_and_copies_no_firmware_bytes() {
    let Some(fw) = patchkit::test_input::stock_image(&root(), "Digitakt_II_OS1.17.syx") else {
        return;
    };
    let reg = Registry::from_dir(&root().join("ports")).unwrap();
    let site = resolve_hook_site(&fw, &reg, "cf.sequencer.hook.isr_build_trig_call").unwrap();
    // 400d8200: jsr (d16,pc) FUN_400d6982 ; 400d8204: bra.b 0x400d821e
    assert_eq!((site.site, site.site_len), (0x400d_8200, 6));
    let r = Relocator::new(&site.cf).recipe(true).unwrap();
    assert_eq!(
        r.steps(),
        [TailStep::JsrAbs(0x400d_6982), TailStep::JmpAbs(0x400d_821e)]
    );
    assert_eq!(
        (r.resume(), r.built_len(), r.falls_through()),
        (6, 12, false)
    );
}
