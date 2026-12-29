//! The pack to scan seam: a packed module's `IDENTITY` entry and version reach the listing the runtime's module scan builds (`dkheader::listing_of`, the reader `dkrt_scan`
//! calls over the card's sectors), so does its `NAME` entry, and a file packed without the entry still lists with the identity its claims suggest. No firmware, no card.

use dkheader::{DisplayName, Identity, category, listing_of, module_type, write_keys};
use patchkit::dkm::{Options, pack_keys};

fn options(identity: Option<Identity>) -> Options {
    Options {
        payloads: vec![],
        identity,
        display_name: identity.and(DisplayName::new("Frequency shifter")),
        interrupt: None,
        name: "test/identity".into(),
        version: 0x0001_0203,
        trace: false,
        stereo: false,
        gate: false,
        service: None,
    }
}

/// A module with one machine row (the keys table of a machine module).
fn pack(identity: Option<Identity>) -> Vec<u8> {
    let mut keys = vec![0u8; 256];
    let n = write_keys((1, 2, 1), 0, &[0x11], &[], &mut keys).unwrap();
    pack_keys(None, &keys[..n], &[], &options(identity)).unwrap()
}

#[test]
fn a_scan_lists_the_identity_and_version_the_packer_wrote() {
    let id = Identity::new(module_type::MACHINE, category::MACHINES, "fadedlimes").unwrap();
    let listing = listing_of(&mut &pack(Some(id))[..]).unwrap();
    assert_eq!(listing.identity, id);
    assert_eq!(listing.version, 0x0001_0203);
    assert_eq!(listing.name.text(), "Frequency shifter");
}

#[test]
fn a_file_packed_without_the_entry_lists_with_the_identity_its_claims_suggest() {
    let listing = listing_of(&mut &pack(None)[..]).unwrap();
    assert_eq!(
        (
            listing.identity.kind(),
            listing.identity.category(),
            listing.identity.author()
        ),
        (module_type::MACHINE, category::MACHINES, "")
    );
    assert_eq!(listing.name.text(), "");
    assert_eq!(listing.version, 0x0001_0203);
}
