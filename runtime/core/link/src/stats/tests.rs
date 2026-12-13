use super::*;

/// Page `p` of generation `g` with data derived from `v` so a sweep of one `v` is recognisable.
fn page(m: &mut Mirror, g: u8, p: u8, v: u32) -> bool {
    m.feed(
        tag(g, p),
        v * 1000 + p as u32 * 2,
        v * 1000 + p as u32 * 2 + 1,
    )
}

fn sweep(m: &mut Mirror, g: u8, v: u32) {
    for p in 0..PAGES as u8 {
        page(m, g, p, v);
    }
}

fn snap(m: &Mirror) -> Option<(u32, [u32; WINDOW_WORDS])> {
    let mut o = [0; WINDOW_WORDS];
    m.read(&mut o).map(|s| (s, o))
}

#[test]
fn nothing_is_published_before_a_sweep_is_complete() {
    let mut m = Mirror::new();
    for p in 0..PAGES as u8 - 1 {
        page(&mut m, 1, p, 1);
    }
    assert!(snap(&m).is_none());
    page(&mut m, 1, PAGES as u8 - 1, 1);
    let (_, w) = snap(&m).unwrap();
    assert_eq!((w[0], w[1], w[99]), (1000, 1001, 1099));
    assert_eq!(
        m.counts,
        Counts {
            sweeps: 1,
            gaps: 0,
            ignored: 0
        }
    );
}

#[test]
fn a_skipped_page_delays_the_sweep_by_a_cycle_and_the_newer_copies_win() {
    let mut m = Mirror::new();
    sweep(&mut m, 1, 1);
    for p in (0..PAGES as u8).filter(|p| *p != 20) {
        page(&mut m, 1, p, 2);
    }
    let (s, w) = snap(&m).unwrap();
    assert_eq!(
        (s, w[0]),
        (1, 1000),
        "the incomplete sweep is not published"
    );
    assert_eq!(m.counts.gaps, 1);
    // the next cycle brings page 20 (and the pages before it again): the sweep is complete with the newest copy of each
    for p in 0..=20u8 {
        page(&mut m, 1, p, 3);
    }
    let (s, w) = snap(&m).unwrap();
    assert_eq!(s, 2);
    assert_eq!(
        (w[0], w[40], w[41], w[2 * 21]),
        (3000, 3040, 3041, 2042),
        "page 20 is new, the later pages are from the cycle before"
    );
    assert_eq!(m.counts.sweeps, 2);
}

#[test]
fn a_transfer_ack_between_pages_is_not_a_page_and_only_delays_the_sweep() {
    let mut m = Mirror::new();
    for p in 0..10 {
        page(&mut m, 1, p, 1);
    }
    // an acknowledgement (DL_ACK_MAGIC in the low half) holds the slot for two blocks: pages 10 and 11 are not sent
    assert!(!m.feed(0x0001_A5D1, 0x0100, 0));
    assert!(!m.feed(0x0002_A5D1, 0x0100, 0));
    for p in 12..PAGES as u8 {
        page(&mut m, 1, p, 1);
    }
    assert!(snap(&m).is_none());
    assert_eq!((m.counts.ignored, m.counts.gaps), (2, 1));
    page(&mut m, 1, 0, 1);
    page(&mut m, 1, 1, 1);
    page(&mut m, 1, 2, 1);
    for p in 10..12 {
        page(&mut m, 1, p, 1);
    }
    assert_eq!(
        m.counts.sweeps, 1,
        "the missing pages came with the next cycle"
    );
}

#[test]
fn the_same_page_read_twice_is_ignored() {
    let mut m = Mirror::new();
    for p in 0..PAGES as u8 {
        page(&mut m, 1, p, 1);
        if p == 7 {
            assert!(page(&mut m, 1, 7, 9), "a repeat is still a stats record");
        }
    }
    assert_eq!(
        snap(&m).unwrap().1[14],
        1014,
        "the first copy of page 7 stays"
    );
    assert_eq!(
        m.counts,
        Counts {
            sweeps: 1,
            gaps: 0,
            ignored: 1
        }
    );
}

#[test]
fn a_reader_keeps_the_old_sweep_while_a_new_one_is_assembled() {
    let mut m = Mirror::new();
    sweep(&mut m, 1, 1);
    for p in 0..PAGES as u8 - 1 {
        page(&mut m, 1, p, 2);
    }
    assert_eq!(snap(&m).unwrap().1[0], 1000);
    page(&mut m, 1, PAGES as u8 - 1, 2);
    let (s, w) = snap(&m).unwrap();
    assert_eq!((s, w[0], w[99]), (2, 2000, 2099));
    sweep(&mut m, 1, 3);
    assert_eq!(snap(&m).unwrap().1[0], 3000, "the two buffers swap again");
}

#[test]
fn a_new_generation_clears_the_published_sweep() {
    let mut m = Mirror::new();
    sweep(&mut m, 1, 1);
    for p in 0..5 {
        page(&mut m, 1, p, 2);
    }
    page(&mut m, 2, 5, 3);
    assert!(snap(&m).is_none(), "stale counters are not shown");
    sweep(&mut m, 2, 4);
    assert_eq!(snap(&m).unwrap().1[0], 4000);
}

#[test]
fn a_sweep_can_start_at_any_page() {
    let mut m = Mirror::new();
    for p in 30..PAGES as u8 {
        page(&mut m, 1, p, 1);
    }
    assert!(snap(&m).is_none());
    for p in 0..30 {
        page(&mut m, 1, p, 1);
    }
    assert_eq!(snap(&m).unwrap().1[2 * 30], 1060);
    assert_eq!(m.counts.gaps, 0, "the cycle wraps from page 49 to 0");
}

#[test]
fn a_page_out_of_range_or_of_another_generation_than_expected_is_ignored() {
    let mut m = Mirror::new();
    assert!(!m.feed(tag(1, PAGES as u8), 1, 2));
    m.reset_for(7);
    assert!(
        !page(&mut m, 8, 3, 1),
        "stock data in the slot that happens to carry the magic"
    );
    assert_eq!(m.counts.ignored, 1);
    sweep(&mut m, 7, 1);
    assert_eq!(m.counts.sweeps, 1);
}
