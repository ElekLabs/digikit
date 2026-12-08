use super::*;

const TAIL: Tail = Tail { off: 0, words: 15 };
const WINDOWS: Windows = Windows {
    area_words: 1024,
    rows: [2, 0],
};

fn chunk(idx: u32, xid: u32) -> Chunk {
    Chunk {
        idx,
        window: 0,
        off: 16 + idx * 4,
        n: 4,
        last: false,
        end: false,
        xid,
        check_ok: true,
    }
}

fn take(r: &mut Receiver, c: Chunk) {
    r.take(Some(c), TAIL, WINDOWS);
}

#[test]
fn chunks_are_taken_in_order_and_acknowledged() {
    let mut r = Receiver::default();
    assert_eq!(r.ack(), None);
    take(&mut r, chunk(0, 3));
    take(&mut r, chunk(1, 3));
    assert_eq!(r.ack().map(|a| (a.xid, a.cum, a.status)), Some((3, 2, 0)));
    // a resent chunk and a later one (one was lost) change nothing
    take(&mut r, chunk(1, 3));
    take(&mut r, chunk(5, 3));
    assert_eq!(r.ack().unwrap().cum, 2);
}

#[test]
fn the_last_chunk_finishes_and_end_stops_the_acknowledgements() {
    let mut r = Receiver::default();
    take(&mut r, chunk(0, 1));
    take(
        &mut r,
        Chunk {
            last: true,
            ..chunk(1, 1)
        },
    );
    assert_eq!(r.ack().unwrap().status, STATUS_DONE);
    take(
        &mut r,
        Chunk {
            end: true,
            ..chunk(2, 1)
        },
    );
    assert_eq!(r.ack(), None);
}

#[test]
fn a_new_transfer_starts_only_with_idx_zero() {
    let mut r = Receiver::default();
    take(&mut r, chunk(1, 2));
    assert_eq!(r.ack(), None);
    take(&mut r, chunk(0, 2));
    take(&mut r, chunk(1, 2));
    take(&mut r, chunk(0, 7));
    assert_eq!(r.ack().map(|a| (a.xid, a.cum)), Some((7, 1)));
}

#[test]
fn a_bad_check_is_counted_and_the_chunk_dropped() {
    let mut r = Receiver::default();
    take(&mut r, chunk(0, 1));
    take(
        &mut r,
        Chunk {
            check_ok: false,
            ..chunk(1, 1)
        },
    );
    let a = r.ack().unwrap();
    assert_eq!((a.cum, a.nerr), (1, 1));
    take(&mut r, chunk(1, 1));
    assert_eq!(r.ack().unwrap().cum, 2);
}

#[test]
fn a_destination_outside_the_window_stops_the_transfer() {
    let mut r = Receiver::default();
    take(&mut r, chunk(0, 1));
    take(
        &mut r,
        Chunk {
            off: 1023,
            ..chunk(1, 1)
        },
    );
    assert_eq!(r.ack().unwrap().status, STATUS_RANGE);
    // for good: until a new xid starts
    take(&mut r, chunk(1, 1));
    assert_eq!(r.ack().unwrap().cum, 1);
    take(&mut r, chunk(0, 2));
    assert_eq!(
        r.ack().map(|a| (a.xid, a.status)),
        Some((2, STATUS_RUNNING))
    );
}

#[test]
fn a_chunk_that_starts_in_the_slots_must_end_there() {
    let mut r = Receiver::default();
    take(
        &mut r,
        Chunk {
            off: 14,
            n: 4,
            ..chunk(0, 1)
        },
    );
    assert_eq!(r.ack().unwrap().status, STATUS_RANGE);
}

#[test]
fn an_empty_chunk_counts_as_a_bad_check_like_the_dsp_s() {
    let mut r = Receiver::default();
    take(&mut r, chunk(0, 1));
    take(
        &mut r,
        Chunk {
            n: 0,
            ..chunk(1, 1)
        },
    );
    let a = r.ack().unwrap();
    assert_eq!((a.cum, a.nerr, a.status), (1, 1, STATUS_RUNNING));
}

fn row_chunk(window: u32, off: u32, n: u32) -> Chunk {
    Chunk {
        window,
        off,
        n,
        ..chunk(1, 1)
    }
}

#[test]
fn windows_1_and_2_are_bounded_by_the_image_s_rows() {
    let mut r = Receiver::default();
    take(&mut r, chunk(0, 1));
    // window 1 has 2 rows = 48 words: a write to its end is taken, one word past it is refused
    take(&mut r, row_chunk(1, 44, 4));
    assert_eq!(r.ack().map(|a| (a.cum, a.status)), Some((2, 0)));
    let mut r = Receiver::default();
    take(&mut r, chunk(0, 1));
    take(&mut r, row_chunk(1, 45, 4));
    assert_eq!(r.ack().unwrap().status, STATUS_RANGE);
}

#[test]
fn an_image_without_a_registry_refuses_every_write_to_its_window() {
    // window 2 has no rows
    let mut r = Receiver::default();
    take(&mut r, chunk(0, 1));
    take(&mut r, row_chunk(2, 0, 1));
    assert_eq!(r.ack().unwrap().status, STATUS_RANGE);
}
