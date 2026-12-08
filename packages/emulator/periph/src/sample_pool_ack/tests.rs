use super::*;

const PAGES: u32 = 65_408;
const SITE_NAME: &str = "cf.link.site.boot_wire_size";
const WIRE: Option<u32> = Some(0xacc);

/// What the ColdFire's page sender puts on link port 0: the tag word, least significant byte first, then 1,024 payload words.
fn page(tag: u32) -> Vec<u8> {
    let mut frame = tag.to_le_bytes().to_vec();
    frame.resize(FRAME, 0xa5);
    frame
}

/// The four words of the extension after the frames, worked out by hand from `sample-pool.s` (`_sp_reply`): word 0 is magic and
/// version, word 1 the status with h3 above it, word 2 the page count, word 3 h6 with the checksum h7 above it.
fn after(frames: &[u32]) -> [u32; 4] {
    let mut ack = PoolAck::new(PAGES);
    for &tag in frames {
        ack.take(&page(tag));
    }
    ack.extension()
}

#[test]
fn a_booted_receiver_is_armed_and_idle() {
    // h3 0, h6 0; h7 = (0x5350 + 2 + 1) ^ 0x5a5a = 0x0909
    assert_eq!(after(&[]), [0x0002_5350, 0x0000_0001, 0, 0x0909_0000]);
}

#[test]
fn accepted_pages_count_and_name_the_last_tag() {
    // tag seq 1 page 5: h6 0x0105, h7 (0x5352 + 1 + 1 + 0x0105) ^ 0x5a5a = 0x0e03
    assert_eq!(after(&[0xd010_0005]), [0x0002_5350, 1, 1, 0x0e03_0105]);
    // a repeat of the last tag copies again and counts nothing
    assert_eq!(
        after(&[0xd010_0005, 0xd010_0005]),
        [0x0002_5350, 1, 1, 0x0e03_0105]
    );
    // seq 2 page 0xf002: h6 0x0202 (page & 0xff), h7 (0x5352 + 1 + 2 + 0x0202) ^ 0x5a5a = 0x0f0d
    assert_eq!(
        after(&[0xd010_0005, 0xd020_f002]),
        [0x0002_5350, 1, 2, 0x0f0d_0202]
    );
}

#[test]
fn a_rejected_page_sets_the_error_and_the_next_good_page_clears_it() {
    let two = [0xd010_0005, 0xd020_f002];
    let with = |bad: &[u32]| after(&[&two[..], bad].concat());
    // seq 5 after seq 2 is error 5: status 2, h3 = 1 << 8 | 5, count and last kept;
    // h7 = (0x5352 + 2 + 0x0105 + 2 + 0x0202) ^ 0x5a5a = 0x0c07
    assert_eq!(
        with(&[0xd050_0007]),
        [0x0002_5350, 0x0105_0002, 2, 0x0c07_0202]
    );
    // a bad prefix is error 4, the second error: h3 = 2 << 8 | 4; h7 = 0x575c ^ 0x5a5a = 0x0d06
    assert_eq!(
        with(&[0xd050_0007, 0xc000_0000]),
        [0x0002_5350, 0x0204_0002, 2, 0x0d06_0202]
    );
    // a page index at the end of the range is error 4 too: h3 = 3 << 8 | 4; h7 = 0x585c ^ 0x5a5a = 0x0206
    assert_eq!(
        with(&[0xd050_0007, 0xc000_0000, 0xd030_0000 | PAGES]),
        [0x0002_5350, 0x0304_0002, 2, 0x0206_0202]
    );
    // the next sequence number is accepted: status 1, error 0 with the error count kept at 3 (h3 0x0300), count 3, h6 0x0309;
    // h7 = (0x5350 + 2 + 1 + 0x0300 + 3 + 0x0309) ^ 0x5a5a = 0x0305
    assert_eq!(
        with(&[0xd050_0007, 0xc000_0000, 0xd030_0000 | PAGES, 0xd030_0009]),
        [0x0002_5350, 0x0300_0001, 3, 0x0305_0309]
    );
}

#[test]
fn a_frame_may_arrive_in_pieces_and_counts_when_it_is_whole() {
    let mut ack = PoolAck::new(PAGES);
    let frame = page(0xd010_0005);
    for piece in frame.chunks(1000) {
        assert_eq!(ack.extension()[2], 0);
        ack.take(piece);
    }
    assert_eq!(ack.extension()[2], 1);
    // two frames in one delivery
    ack.take(&[page(0xd020_f002), page(0xd030_0003)].concat());
    assert_eq!(ack.extension()[2], 3);
}

#[test]
fn the_extension_sits_after_the_stock_record_in_wire_order() {
    let mut reply = vec![0; FRAME_BYTES];
    PoolAck::new(PAGES).append_to(&mut reply);
    assert_eq!(reply.len(), FRAME_BYTES + 16);
    // each word: its low half, then its high half, both big endian (0x00025350 is 53 50 00 02)
    assert_eq!(
        reply[FRAME_BYTES..],
        [
            0x53, 0x50, 0x00, 0x02, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x09, 0x09
        ]
    );
}

#[test]
fn the_state_survives_a_snapshot_with_a_frame_in_progress() {
    let mut a = PoolAck::new(PAGES);
    a.take(&page(0xd010_0005));
    a.take(&page(0xd020_f002)[..300]);
    let mut w = Writer::new();
    a.save(&mut w);
    let mut b = PoolAck::new(PAGES);
    b.restore(&mut Reader::new(&w.buf)).unwrap();
    let rest = &page(0xd020_f002)[300..];
    a.take(rest);
    b.take(rest);
    assert_eq!(b.extension(), a.extension());
    assert_eq!(b.extension()[2], 2);
}

#[test]
fn only_the_sample_pool_wire_is_answered() {
    assert_eq!(answered_extra(SITE_NAME, WIRE), Some(16));
    // a size that is not the extension's, an unknown size, another site
    assert_eq!(answered_extra(SITE_NAME, Some(0xad0)), None);
    assert_eq!(answered_extra(SITE_NAME, None), None);
    assert_eq!(answered_extra("cf.link.site.reply_copy", WIRE), None);
}

#[test]
fn a_plan_is_answered_when_every_widening_is() {
    assert_eq!(plan_extra([]), Ok(0));
    assert_eq!(plan_extra([(SITE_NAME, WIRE)]), Ok(16));
    assert_eq!(
        plan_extra([(SITE_NAME, WIRE), ("cf.link.site.other_wire_size", WIRE)]),
        Err("cf.link.site.other_wire_size")
    );
    assert_eq!(plan_extra([(SITE_NAME, None)]), Err(SITE_NAME));
}
