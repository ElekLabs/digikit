use super::*;

/// MAIN's image and the peer program share the addresses 0x1000..0x1010 with different bytes.
fn two_spaces(peer: bool) -> Mem {
    Mem {
        stream: None,
        main: vec![0xaa; 16],
        main_base: 0x1000,
        peer: peer.then(|| peer_image::PeerImage::new(vec![0xbb; 16], 0x1000)),
        stream_dirty: false,
        main_dirty: false,
    }
}

fn anchor_at(space: Space, byte: u8) -> Anchor {
    Anchor {
        name: "cf.t.site.x".into(),
        cpu: CF.into(),
        space,
        kind: "code".into(),
        addr: 0x1004,
        pm: None,
        len: 4,
        sha256: sha256_hex(&[byte; 4]),
        src: None,
        mark: "D".into(),
        rule: "test".into(),
    }
}

#[test]
fn an_anchor_is_verified_against_the_image_of_its_space() {
    let mem = two_spaces(true);
    verify_anchor(&mem, &anchor_at(Space::Main, 0xaa)).unwrap();
    verify_anchor(&mem, &anchor_at(Space::Peer, 0xbb)).unwrap();
    // the same address with the other space's hash is a mismatch, not a silent read of the wrong image
    assert!(verify_anchor(&mem, &anchor_at(Space::Main, 0xbb)).is_err());
    assert!(verify_anchor(&mem, &anchor_at(Space::Peer, 0xaa)).is_err());
}

#[test]
fn a_peer_anchor_outside_the_peer_program_or_without_one_is_an_error() {
    let mut a = anchor_at(Space::Peer, 0xbb);
    a.addr = 0x100e;
    let e = verify_anchor(&two_spaces(true), &a)
        .unwrap_err()
        .to_string();
    assert!(e.contains("outside the peer program"), "{e}");
    let e = verify_anchor(&two_spaces(false), &anchor_at(Space::Peer, 0xbb))
        .unwrap_err()
        .to_string();
    assert!(e.contains("no peer program"), "{e}");
}

#[test]
fn a_patch_never_names_the_peer_space() {
    assert!(main_space(&anchor_at(Space::Main, 0xaa), "m").is_ok());
    let e = main_space(&anchor_at(Space::Peer, 0xbb), "m: write")
        .unwrap_err()
        .to_string();
    assert!(e.contains("peer space"), "{e}");
}

/// A data entry's words are what a reader of the image can reach: a list that goes by its own count (`platform_set`, the DSP imports) is longer than any fixed cap.
#[test]
fn the_words_of_a_data_entry_run_to_the_end_of_its_object() {
    let image = (1..=40u32).flat_map(u32::to_be_bytes).collect();
    let chunks = [Chunk {
        owner: String::new(),
        cpu: CF,
        region: String::new(),
        addr: 0x1000,
        image,
        code: vec![],
        bss: 0,
        what: String::new(),
    }];
    assert_eq!(placed_words(&chunks, 0x1004), (2..=40).collect::<Vec<_>>());
}
