//! The ISA check record of ColdFire objects (`patchkit build` writes it, `patchkit pack` verifies it).

use patchkit::dkm;
use patchkit::error::{hex, unhex};
mod common;

/// A ColdFire object with its ISA check record, as `patchkit build` leaves it.
fn built_object() -> patchkit::dko::Dko {
    let m = common::library::module(
        "t/obj",
        "",
        "[[object]]\npath = \"x.json\"\nplace = \"cf.expansion\"\n",
        Some(common::library::packable_obj()),
    );
    let mut o = m.objects.into_iter().find(|o| o.arch == "cf").unwrap();
    o.stamp_isa();
    o
}

fn opts() -> dkm::Options {
    dkm::Options {
        name: "test/x".into(),
        version: 0x010203,
        trace: false,
        stereo: false,
        gate: false,
        service: None,
        payloads: vec![],
        identity: None,
        display_name: None,
        interrupt: None,
    }
}

/// A committed object packs; the same object with a byte of its code changed (no new record) is refused by `pack`.
#[test]
fn pack_refuses_a_tampered_object() {
    let o = &built_object();
    assert!(dkm::pack(o, &opts()).is_ok());
    let mut t = o.clone();
    let s = t.sections.iter_mut().find(|s| s.kind == "text").unwrap();
    let mut b = unhex(&s.hex).unwrap();
    b[1] ^= 0x10;
    s.hex = hex(&b);
    let e = dkm::pack(&t, &opts()).unwrap_err().0;
    assert!(e.contains("ISA check record does not match"), "{e}");
    // without a record at all
    let mut u = o.clone();
    u.toolchain.remove(patchkit::dko::ISA_CHECK_KEY);
    assert!(
        dkm::pack(&u, &opts())
            .unwrap_err()
            .0
            .contains("no ISA check record")
    );
}
