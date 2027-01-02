use super::*;
use crate::dsp_frame::{ACK_MAGIC, DIAG_MAGIC, put_word};
use crate::dspi::FRAME_BYTES;
use dkrt_sdk::reply;

const GEOMETRY: LinkGeometry = LinkGeometry {
    tail: Tail {
        off: 0xa80,
        words: 15,
    },
    area_bytes: 4096,
    window_rows: [2, 2],
    pool_pages: 0,
    bases: WindowBases {
        slots: 0x1000,
        area: 0x2000,
        rows: [0x3000, 0x4000],
    },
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

/// (cum, status) of the acknowledgement in the rows, `None` when the DSP wrote none.
fn ack(rx: &[u8]) -> Option<(u32, u32)> {
    let a0 = reply::get(rx, reply::ACK);
    (a0 & 0xffff == ACK_MAGIC).then(|| (a0 >> 16, reply::get(rx, reply::ACK + 1) >> 8 & 0xff))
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
        assert_eq!(rx[reply::BEAT_BYTE], 3);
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

const POOL: LinkGeometry = LinkGeometry {
    pool_pages: 65_408,
    ..GEOMETRY
};

fn page_frame(tag: u32) -> Vec<u8> {
    let mut bytes = tag.to_le_bytes().to_vec();
    bytes.resize(4100, 0);
    bytes
}

/// The acknowledgement words of a reply, as the ColdFire reads them.
fn pool_words(rx: &[u8]) -> [u32; 4] {
    std::array::from_fn(|j| reply::get(rx, reply::MEMORY_ACK + j))
}

#[test]
fn a_pool_device_writes_its_acknowledgement_only_while_the_sender_asks() {
    let mut p = LinkPeer::new(POOL);
    let rx = p.exchange(&idle());
    assert_eq!(rx.len(), FRAME_BYTES);
    assert_eq!(pool_words(&rx), [0; 4], "no request");
    p.link_bytes(&page_frame(0xc000_0000));
    // armed and idle, nothing accepted: word 1 is the status, word 2 the count
    assert_eq!(pool_words(&p.exchange(&idle()))[..3], [0x0003_5350, 1, 0]);
    p.link_bytes(&page_frame(0xd010_0005));
    assert_eq!(pool_words(&p.exchange(&idle()))[2..], [1, 0x0e00_0105]);
}

#[test]
fn a_pool_receiver_survives_a_snapshot() {
    let mut a = LinkPeer::new(POOL);
    a.link_bytes(&page_frame(0xd010_0005));
    let mut b = LinkPeer::new(POOL);
    b.snap_restore(&a.snap_state().unwrap()).unwrap();
    assert_eq!(a.exchange(&idle()), b.exchange(&idle()));
}

/// A frame whose tail carries the chunk `c` with `payload`; `bad_check` flips the check word.
fn chunk_frame(c: Chunk, payload: &[u32], bad_check: bool) -> Vec<u8> {
    let mut tx = vec![0; FRAME_BYTES];
    for (i, w) in c.encode(payload, bad_check).iter().enumerate() {
        put_word(&mut tx, GEOMETRY.tail.off + 4 * i, *w);
    }
    tx
}

fn write(window: u32, off: u32, idx: u32, payload: &[u32]) -> Chunk {
    Chunk {
        idx,
        window,
        off,
        n: payload.len() as u32,
        last: false,
        end: false,
        xid: 7,
        check_ok: true,
    }
}

fn peek(p: &LinkPeer, addr: u32, words: usize) -> Vec<Option<u32>> {
    (0..words as u32)
        .map(|i| {
            let bytes = p.peek_dsp(addr + 4 * i, 4).unwrap();
            bytes
                .into_iter()
                .collect::<Option<Vec<u8>>>()
                .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        })
        .collect()
}

#[test]
fn an_accepted_chunk_is_in_the_dsp_memory_at_its_window() {
    let mut p = LinkPeer::new(GEOMETRY);
    p.exchange(&chunk_frame(
        write(0, 16, 0, &[0xa0, 0xa1]),
        &[0xa0, 0xa1],
        false,
    ));
    p.exchange(&chunk_frame(
        write(2, 24, 1, &[0xf0, 0xf1]),
        &[0xf0, 0xf1],
        false,
    ));
    p.exchange(&chunk_frame(write(0, 3, 2, &[0x51]), &[0x51], false));
    // window 0 from word 16 starts 16 words before `area`, as the DSP's hook computes it
    assert_eq!(peek(&p, 0x2000, 3), [Some(0xa0), Some(0xa1), None]);
    assert_eq!(peek(&p, 0x1000 + 12, 2), [Some(0x51), None]);
    // window 2, second row, first words
    assert_eq!(peek(&p, 0x4000 + 4 * 24, 3), [Some(0xf0), Some(0xf1), None]);
}

#[test]
fn a_refused_bad_check_or_empty_chunk_leaves_the_memory_unwritten() {
    let mut p = LinkPeer::new(GEOMETRY);
    // past the rows of window 1 (2 rows of 24 words): the DSP refuses it with status 3
    p.exchange(&chunk_frame(write(1, 47, 0, &[1, 2]), &[1, 2], false));
    // the transfer is stopped, so a valid chunk after it is not stored either
    p.exchange(&chunk_frame(write(1, 0, 0, &[9]), &[9], false));
    assert_eq!(peek(&p, 0x3000, 1), [None]);
    assert_eq!(peek(&p, 0x3000 + 4 * 47, 2), [None, None]);

    let mut q = LinkPeer::new(GEOMETRY);
    q.exchange(&chunk_frame(write(0, 16, 0, &[5]), &[5], true));
    q.exchange(&chunk_frame(write(0, 20, 0, &[]), &[], false));
    assert_eq!(peek(&q, 0x2000, 1), [None]);
    assert_eq!(peek(&q, 0x2000 + 16, 1), [None]);
}

#[test]
fn a_resent_or_late_chunk_changes_nothing() {
    let mut p = LinkPeer::new(GEOMETRY);
    let first = chunk_frame(write(0, 16, 0, &[1]), &[1], false);
    p.exchange(&first);
    p.exchange(&chunk_frame(write(0, 17, 1, &[2]), &[2], false));
    // the link repeats chunk 0 with other words (the ColdFire's resend of a lagging acknowledgement): not stored again
    p.exchange(&chunk_frame(write(0, 16, 0, &[99]), &[99], false));
    // chunk 5 skips ahead: ignored
    p.exchange(&chunk_frame(write(0, 18, 5, &[3]), &[3], false));
    assert_eq!(peek(&p, 0x2000, 3), [Some(1), Some(2), None]);
    // idle frames in between are no writes
    p.exchange(&idle());
    assert_eq!(peek(&p, 0x2000, 3), [Some(1), Some(2), None]);
}

#[test]
fn the_words_the_dsp_writes_are_not_claimed() {
    let mut p = LinkPeer::new(GEOMETRY);
    let mut row = [0u32; 24];
    row[0] = 0x1234; // pc
    row[2] = 0x2400; // the state: its first word is the call counter the DSP counts
    row[12] = 5;
    row[14] = 6;
    row[17] = 7;
    row[18] = 1;
    let mut c = write(2, 0, 0, &[]);
    c.n = 12;
    p.exchange(&chunk_frame(Chunk { n: 12, ..c }, &row[..12], false));
    p.exchange(&chunk_frame(
        Chunk {
            n: 12,
            off: 12,
            idx: 1,
            ..c
        },
        &row[12..],
        false,
    ));
    // the counter may be written later by the image's initial state: still not the shadow's
    p.exchange(&chunk_frame(write(0, 16 + 0x400 / 4, 2, &[0]), &[0], false));
    let got = peek(&p, 0x4000, 24);
    assert_eq!(got[0], Some(0x1234));
    assert_eq!(got[2], Some(0x2400));
    assert_eq!(got[18], Some(1));
    for dsp in [12, 14, 17] {
        assert_eq!(got[dsp], None, "word {dsp}");
    }
    assert_eq!(peek(&p, 0x2400, 1), [None]);
}

#[test]
fn a_restored_peer_holds_the_same_memory() {
    let mut a = LinkPeer::new(GEOMETRY);
    a.exchange(&chunk_frame(
        write(0, 16, 0, &[0xa0, 0xa1]),
        &[0xa0, 0xa1],
        false,
    ));
    a.exchange(&chunk_frame(write(1, 0, 1, &[0xb0]), &[0xb0], false));
    let mut b = LinkPeer::new(GEOMETRY);
    b.snap_restore(&a.snap_state().unwrap()).unwrap();
    assert_eq!(peek(&b, 0x2000, 2), [Some(0xa0), Some(0xa1)]);
    assert_eq!(peek(&b, 0x3000, 2), [Some(0xb0), None]);
    assert_eq!(b.snap_state(), a.snap_state());
}

#[test]
fn the_fault_table_is_in_the_rows_only_of_a_reply_that_asks_for_it() {
    let mut p = LinkPeer::new(GEOMETRY);
    let idle_reply = p.exchange(&idle());
    assert_eq!(reply::get(&idle_reply, reply::DIAG), 0);
    let mut ask = idle();
    put_word(&mut ask, GEOMETRY.tail.off, reply::ASK);
    let asked = p.exchange(&ask);
    assert_eq!(reply::get(&asked, reply::DIAG) & 0xffff, DIAG_MAGIC);
    assert_eq!(reply::get(&p.exchange(&idle()), reply::DIAG), 0);
}
