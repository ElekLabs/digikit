use super::*;
use crate::dsp_frame::{ACK_MAGIC, ACK_OFF, diag_off, put_word, word_at};
use crate::dspi::FRAME_BYTES;

const GEOMETRY: LinkGeometry = LinkGeometry {
    tail: Tail {
        off: 0xa80,
        words: 15,
    },
    area_bytes: 4096,
    window_rows: [2, 0],
    wire_extra: 0,
    pool_pages: 0,
};

/// A frame whose tail carries a chunk of `payload` words.
fn frame(idx: u32, xid: u32, last: bool, payload: &[u32]) -> Vec<u8> {
    let mut tx = vec![0; FRAME_BYTES];
    let at = GEOMETRY.tail.off;
    let w0 = 0xD15C | (idx << 16);
    let w1 = (16 + idx * 4) | ((payload.len() as u32) << 17) | ((last as u32) << 25) | (xid << 27);
    let mut words = vec![w0, w1];
    words.extend_from_slice(payload);
    let (mut s1, mut s2) = (0u32, 0u32);
    for w in &words {
        s1 = s1.wrapping_add(*w);
        s2 = s2.wrapping_add(s1);
    }
    words.push(s1 ^ s2);
    for (i, w) in words.iter().enumerate() {
        put_word(&mut tx, at + 4 * i, *w);
    }
    tx
}

/// (cum, status) of the acknowledgement slot, `None` when the DSP wrote none.
fn ack(rx: &[u8]) -> Option<(u32, u32)> {
    (word_at(rx, ACK_OFF) & 0xffff == ACK_MAGIC).then(|| {
        (
            word_at(rx, ACK_OFF) >> 16,
            word_at(rx, ACK_OFF + 4) >> 8 & 0xff,
        )
    })
}

fn idle() -> Vec<u8> {
    vec![0; FRAME_BYTES]
}

#[test]
fn a_restored_peer_continues_the_heartbeat_and_the_transfer() {
    let mut a = LinkPeer::new(GEOMETRY);
    a.exchange(&frame(0, 5, false, &[1, 2, 3, 4]));
    a.exchange(&idle());
    let mut b = LinkPeer::new(GEOMETRY);
    b.snap_restore(&a.snap_state().unwrap()).unwrap();
    // the chunk taken before the snapshot is acknowledged after it, and the transfer goes on with the next idx
    let mut next = frame(1, 5, true, &[5, 6, 7, 8]);
    for rx in [a.exchange(&next), b.exchange(&next)] {
        assert_eq!(word_at(&rx, diag_off(DIAG_HEARTBEAT)), 3);
    }
    next = idle();
    let seen = |p: &mut LinkPeer| {
        (0..2 * ACK_LAG)
            .map(|_| ack(&p.exchange(&next)))
            .collect::<Vec<_>>()
    };
    assert_eq!(seen(&mut a), seen(&mut b));
    assert_eq!(seen(&mut b).last(), Some(&Some((2, 1))));
}

#[test]
fn the_acknowledgement_follows_the_chunks_after_the_link_lag() {
    let mut p = LinkPeer::new(GEOMETRY);
    let mut seen = vec![
        ack(&p.exchange(&frame(0, 5, false, &[1, 2, 3, 4]))),
        ack(&p.exchange(&frame(1, 5, true, &[5, 6, 7, 8]))),
    ];
    seen.extend((0..2 * ACK_LAG).map(|_| ack(&p.exchange(&idle()))));
    // nothing before the lag has passed, then cum 1, cum 2 with status done, and it stays
    let first = seen.iter().position(Option::is_some).unwrap();
    assert_eq!(first, ACK_LAG);
    assert_eq!(
        &seen[first..first + 3],
        [Some((1, 0)), Some((2, 1)), Some((2, 1))]
    );
}

#[test]
fn end_stops_the_acknowledgements() {
    let mut p = LinkPeer::new(GEOMETRY);
    p.exchange(&frame(0, 5, true, &[1, 2, 3, 4]));
    let mut end = frame(1, 5, false, &[]);
    put_word(&mut end, GEOMETRY.tail.off + 4, (5 << 27) | (1 << 26));
    p.exchange(&end);
    let rx: Vec<_> = (0..2 * ACK_LAG)
        .map(|_| ack(&p.exchange(&idle())))
        .collect();
    assert!(rx.iter().any(Option::is_some));
    assert_eq!(*rx.last().unwrap(), None);
}

#[test]
#[should_panic(expected = "dsp link: a frame of")]
fn a_widened_wire_frame_is_refused_loudly() {
    let mut peer = LinkPeer::new(GEOMETRY);
    let mut tx = frame(0, 1, true, &[7]);
    tx.resize(FRAME_BYTES + 16, 0);
    peer.exchange(&tx);
}

const POOL: LinkGeometry = LinkGeometry {
    wire_extra: 16,
    pool_pages: 65_408,
    ..GEOMETRY
};

fn page_frame(tag: u32) -> Vec<u8> {
    let mut bytes = tag.to_le_bytes().to_vec();
    bytes.resize(4100, 0);
    bytes
}

#[test]
fn a_pool_image_gets_the_extension_with_the_pages_the_link_port_took() {
    let mut p = LinkPeer::new(POOL);
    let mut tx = idle();
    tx.resize(FRAME_BYTES + 16, 0);
    let rx = p.exchange(&tx);
    assert_eq!(rx.len(), FRAME_BYTES + 16);
    // armed and idle, nothing accepted: word 1 is the status, word 2 the count
    assert_eq!(word_at(&rx, FRAME_BYTES), 0x0002_5350);
    assert_eq!(word_at(&rx, FRAME_BYTES + 4), 1);
    p.link_bytes(&page_frame(0xd010_0005));
    let rx = p.exchange(&tx);
    assert_eq!(word_at(&rx, FRAME_BYTES + 8), 1);
    assert_eq!(word_at(&rx, FRAME_BYTES + 12), 0x0e03_0105);
}

#[test]
fn a_pool_receiver_survives_a_snapshot() {
    let mut a = LinkPeer::new(POOL);
    a.link_bytes(&page_frame(0xd010_0005));
    let mut b = LinkPeer::new(POOL);
    b.snap_restore(&a.snap_state().unwrap()).unwrap();
    let mut tx = idle();
    tx.resize(FRAME_BYTES + 16, 0);
    assert_eq!(a.exchange(&tx), b.exchange(&tx));
}
