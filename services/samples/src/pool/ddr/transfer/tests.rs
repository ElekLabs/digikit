use super::*;
use crate::pool::ddr::fakes::{file, sample, FakeDsp};
use std::boxed::Box;
use std::cell::Cell;
use std::vec::Vec;

struct Bytes {
    data: Vec<u8>,
    reads: u32,
    fail: Option<u32>,
}

impl Source for Bytes {
    fn read(&mut self, sector: u32, out: &mut [u8]) -> bool {
        self.reads += 1;
        for (i, to) in out.iter_mut().enumerate() {
            *to = self
                .data
                .get(sector as usize * 512 + i)
                .copied()
                .unwrap_or(0);
        }
        self.fail != Some(self.reads)
    }
}

fn source(frames: u32, channels: u32) -> Bytes {
    Bytes {
        data: file(1, frames, channels),
        reads: 0,
        fail: None,
    }
}

fn layout(frames: u32, channels: u32) -> Layout {
    Layout {
        first_page: 0,
        plane_pages: frames.div_ceil(PAGE_FRAMES),
        channels,
        frames,
    }
}

fn send(
    dsp: &mut FakeDsp,
    source: &mut Bytes,
    l: Layout,
    cancel: impl Fn() -> bool,
) -> Result<(), Failed> {
    let mut buffers = Box::new(Buffers::new());
    let mut overview = Box::new(Overview::new());
    send_sample(dsp, source, l, &mut buffers, &mut overview, cancel)
}

/// Frame `i` of plane `plane`, as the DSP's pages hold it.
fn held(dsp: &FakeDsp, l: Layout, plane: u32, i: u32) -> i16 {
    let r = dsp.receiver();
    let page = &r.pages[&(l.first_page + plane * l.plane_pages + i / PAGE_FRAMES)];
    let at = (i % PAGE_FRAMES) as usize * 2;
    i16::from_be_bytes([page[at], page[at + 1]])
}

/// The pages that went out, and the pages the receiver counted.
fn counts(dsp: &FakeDsp) -> (usize, u32) {
    let r = dsp.receiver();
    (r.tags.len(), r.count)
}

#[test]
fn each_plane_arrives_in_its_own_pages() {
    for (frames, channels) in [(3000, 2), (5000, 1), (4096, 2), (1, 1)] {
        let mut dsp = FakeDsp::armed();
        let l = layout(frames, channels);
        assert_eq!(
            send(&mut dsp, &mut source(frames, channels), l, || false),
            Ok(())
        );
        for c in 0..channels {
            for i in 0..frames {
                assert_eq!(
                    held(&dsp, l, c, i),
                    sample(1, i, c),
                    "{frames}/{channels} plane {c} frame {i}"
                );
            }
        }
        let r = dsp.receiver();
        assert_eq!(r.count, channels * l.plane_pages);
        assert_eq!(r.asks, 1, "one request, then every page keeps the reply up");
    }
}

#[test]
fn pages_go_left_then_right_chunk_by_chunk_with_rising_numbers() {
    let mut dsp = FakeDsp::armed();
    send(&mut dsp, &mut source(3000, 2), layout(3000, 2), || false).unwrap();
    assert_eq!(
        dsp.receiver().tags,
        [0xd010_0000, 0xd020_0002, 0xd030_0001, 0xd040_0003]
    );
}

#[test]
fn a_lost_page_and_a_late_acknowledgement_are_sent_again_and_counted_once() {
    let mut dsp = FakeDsp::armed();
    dsp.receiver().drop = 1;
    send(&mut dsp, &mut source(3000, 2), layout(3000, 2), || false).unwrap();
    assert_eq!(dsp.receiver().tags[..2], [0xd010_0000, 0xd010_0000]);
    assert_eq!(dsp.receiver().count, 4);

    let mut dsp = FakeDsp::armed();
    dsp.receiver().silent_from_page = Some((2, 80_000));
    send(&mut dsp, &mut source(3000, 2), layout(3000, 2), || false).unwrap();
    assert_eq!(counts(&dsp), (5, 4));
}

#[test]
fn faults_end_the_load() {
    let run = |fault: fn(&FakeDsp)| {
        let mut dsp = FakeDsp::armed();
        fault(&dsp);
        let result = send(&mut dsp, &mut source(3000, 2), layout(3000, 2), || false);
        let r = dsp.receiver();
        (result, r.tags.len())
    };
    assert_eq!(
        run(|d| d.receiver().reject = true),
        (Err(Failed::Rejected), 1)
    );
    assert_eq!(
        run(|d| d.receiver().drop = 100),
        (Err(Failed::Read), 4),
        "the page and three resends"
    );
    assert_eq!(
        run(|d| d.receiver().status = 0),
        (Err(Failed::Read), 0),
        "never armed"
    );
    assert_eq!(run(|d| d.receiver().garble = true), (Err(Failed::Read), 0));
    assert_eq!(run(|d| d.receiver().status = 3), (Err(Failed::Dead), 0));
}

#[test]
fn a_failed_card_read_ends_the_load_between_pages() {
    let mut dsp = FakeDsp::armed();
    // 15 mono chunks a read: the second read fails after 15 pages
    let mut s = Bytes {
        fail: Some(2),
        ..source(20 * PAGE_FRAMES, 1)
    };
    assert_eq!(
        send(&mut dsp, &mut s, layout(20 * PAGE_FRAMES, 1), || false),
        Err(Failed::Read)
    );
    assert_eq!(dsp.receiver().tags.len(), 15);
}

#[test]
fn a_cancel_settles_the_page_in_flight_and_sends_no_further_one() {
    let mut dsp = FakeDsp::armed();
    let watch = dsp.clone();
    let cancel = move || watch.receiver().tags.len() >= 2;
    assert_eq!(
        send(&mut dsp, &mut source(30_000, 2), layout(30_000, 2), cancel),
        Err(Failed::Cancelled)
    );
    assert_eq!(counts(&dsp), (2, 2));

    let asked = Cell::new(false);
    let mut dsp = FakeDsp::armed();
    let mut s = source(30_000, 2);
    assert_eq!(
        send(&mut dsp, &mut s, layout(30_000, 2), || asked.replace(true)),
        Err(Failed::Cancelled)
    );
    assert_eq!((dsp.receiver().tags.len(), s.reads), (0, 1));
}
