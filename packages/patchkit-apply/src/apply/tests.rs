use super::*;

fn write(cpu: &str, what: &str) -> PlanWrite {
    PlanWrite {
        cpu: cpu.into(),
        addr: 0x4000_0000,
        len: 6,
        kind: "patch".into(),
        owner: "core/sample-pool@0.1.0".into(),
        what: what.into(),
        old_sha256: None,
        new_sha256: String::new(),
        new_hex: None,
        code: vec![],
    }
}

fn with_hex(mut w: PlanWrite, hex: &str) -> PlanWrite {
    w.new_hex = Some(hex.into());
    w
}

#[test]
fn a_retargeted_boot_wire_size_widens_the_wire_to_the_dsp_literal() {
    let writes = [
        write(CF, "retarget cf.link.site.reply_copy+0"),
        write(CF, "retarget cf.link.site.boot_wire_size+0"),
        with_hex(
            write(SHARC, "write dsp.link.site.boot_wire_size+0"),
            "840fcc0a",
        ),
    ];
    assert_eq!(
        wire_extensions(&writes),
        [WireExtension {
            site: "cf.link.site.boot_wire_size".into(),
            wire_bytes: Some(0xacc),
        }]
    );
}

#[test]
fn a_widening_without_a_readable_dsp_literal_has_no_size() {
    let writes = [write(CF, "retarget cf.link.site.boot_wire_size+0")];
    assert_eq!(wire_extensions(&writes)[0].wire_bytes, None);
    let short = [
        write(CF, "retarget cf.link.site.boot_wire_size+0"),
        with_hex(write(SHARC, "write dsp.link.site.boot_wire_size+0"), "0fcc"),
    ];
    assert_eq!(wire_extensions(&short)[0].wire_bytes, None);
}

#[test]
fn each_widening_takes_the_size_of_its_own_dsp_site() {
    let writes = [
        write(CF, "retarget cf.link.site.boot_wire_size+0"),
        write(CF, "retarget cf.x.site.boot_wire_size+0"),
        with_hex(
            write(SHARC, "write dsp.x.site.boot_wire_size+0"),
            "840fd00a",
        ),
        with_hex(
            write(SHARC, "write dsp.link.site.boot_wire_size+0"),
            "840fcc0a",
        ),
    ];
    let sizes: Vec<_> = wire_extensions(&writes)
        .into_iter()
        .map(|e| (e.site, e.wire_bytes))
        .collect();
    assert_eq!(
        sizes,
        [
            ("cf.link.site.boot_wire_size".to_string(), Some(0xacc)),
            ("cf.x.site.boot_wire_size".to_string(), Some(0xad0)),
        ]
    );
}

#[test]
fn a_malformed_size_retarget_is_a_widening_of_unknown_size() {
    let writes = [
        write(CF, "retarget cf.link.site.boot_wire_size"),
        with_hex(
            write(SHARC, "write dsp.link.site.boot_wire_size+0"),
            "840fcc0a",
        ),
    ];
    assert_eq!(
        wire_extensions(&writes),
        [WireExtension {
            site: "cf.link.site.boot_wire_size".to_string(),
            wire_bytes: None,
        }]
    );
}

#[test]
fn other_link_writes_and_the_sharc_side_do_not_widen() {
    let writes = [
        write(CF, "retarget cf.link.site.reply_copy+0"),
        write(CF, "hook cf.link.fn.block_isr+0"),
        write(SHARC, "write dsp.link.site.boot_wire_size+0"),
    ];
    assert!(wire_extensions(&writes).is_empty());
}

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
