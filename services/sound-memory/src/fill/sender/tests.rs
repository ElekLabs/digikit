use super::*;
use crate::link::FakeLink;
use crate::sound_memory::test_source::Bytes;
use std::boxed::Box;
use std::cell::Cell;

fn send(link: &mut FakeLink, source: &mut Bytes, cancel: impl Fn() -> bool) -> Result<(), Failed> {
    let mut buffers = Box::new(Buffers::new());
    let run = Extent {
        start: 0,
        count: 64,
    };
    send_pages(link, source, run, &mut buffers, cancel)
}

/// The pages that went out, and the pages the receiver counted.
fn counts(link: &FakeLink) -> (usize, u32) {
    let r = link.receiver();
    (r.tags.len(), r.count)
}

#[test]
fn the_acknowledgement_is_asked_once_and_every_page_keeps_it_up() {
    let mut link = FakeLink::armed();
    assert_eq!(send(&mut link, &mut Bytes::pages(40), || false), Ok(()));
    let r = link.receiver();
    assert_eq!((r.count, r.asks), (40, 1));
}

#[test]
fn a_lost_page_and_a_late_acknowledgement_are_sent_again_and_counted_once() {
    let mut link = FakeLink::armed();
    link.receiver().drop = 1;
    send(&mut link, &mut Bytes::pages(4), || false).unwrap();
    assert_eq!(link.receiver().tags[..2], [0xd010_0000, 0xd010_0000]);
    assert_eq!(link.receiver().count, 4);

    let mut link = FakeLink::armed();
    link.receiver().silent_from_page = Some((2, 80_000));
    send(&mut link, &mut Bytes::pages(4), || false).unwrap();
    assert_eq!(counts(&link), (5, 4));
}

#[test]
fn a_lost_request_is_asked_again_and_the_fill_goes_on_or_ends_in_time() {
    // the DSP drops a frame that arrives while it has no receiver: the request is asked again every 50 ms
    let mut link = FakeLink::armed();
    link.receiver().lost_asks = 2;
    assert_eq!(send(&mut link, &mut Bytes::pages(4), || false), Ok(()));
    let r = link.receiver();
    assert_eq!((r.asks, r.count), (1, 4));
    drop(r);

    // 200 ms without an answer ends the fill with its reason
    let mut link = FakeLink::armed();
    link.receiver().lost_asks = 100;
    assert_eq!(
        send(&mut link, &mut Bytes::pages(4), || false),
        Err(Failed::NoAnswer)
    );
    assert_eq!(link.receiver().tags.len(), 0);
}

#[test]
fn faults_end_the_fill() {
    let run = |fault: fn(&FakeLink)| {
        let mut link = FakeLink::armed();
        fault(&link);
        let result = send(&mut link, &mut Bytes::pages(4), || false);
        let sent = link.receiver().tags.len();
        (result, sent)
    };
    assert_eq!(
        run(|d| d.receiver().reject = true),
        (Err(Failed::Rejected), 1)
    );
    assert_eq!(
        run(|d| d.receiver().drop = 100),
        (Err(Failed::NoAnswer), 4),
        "the page and three resends"
    );
    assert_eq!(
        run(|d| d.receiver().status = 0),
        (Err(Failed::NoAnswer), 0),
        "never armed"
    );
    assert_eq!(
        run(|d| d.receiver().garble = true),
        (Err(Failed::NoAnswer), 0)
    );
    assert_eq!(run(|d| d.receiver().status = 3), (Err(Failed::Dead), 0));
}

#[test]
fn a_failed_read_ends_the_fill_between_pages() {
    let mut link = FakeLink::armed();
    assert_eq!(
        send(&mut link, &mut Bytes::failing(20, 15), || false),
        Err(Failed::Read)
    );
    assert_eq!(link.receiver().tags.len(), 15);
}

#[test]
fn a_cancel_settles_the_page_in_flight_and_sends_no_further_one() {
    let mut link = FakeLink::armed();
    let watch = link.clone();
    let cancel = move || watch.receiver().tags.len() >= 2;
    assert_eq!(
        send(&mut link, &mut Bytes::pages(30), cancel),
        Err(Failed::Cancelled)
    );
    assert_eq!(counts(&link), (2, 2));

    let asked = Cell::new(false);
    let mut link = FakeLink::armed();
    assert_eq!(
        send(&mut link, &mut Bytes::pages(30), || asked.replace(true)),
        Err(Failed::Cancelled)
    );
    assert_eq!(link.receiver().tags.len(), 0);
}

#[test]
fn a_page_outside_the_region_is_not_sent() {
    let mut link = FakeLink::armed();
    let mut buffers = Box::new(Buffers::new());
    let run = Extent { start: 8, count: 2 };
    let result = send_pages(&mut link, &mut Bytes::pages(3), run, &mut buffers, || false);
    assert_eq!(result, Err(Failed::Read));
    let pages: std::vec::Vec<u32> = link.receiver().pages.keys().copied().collect();
    assert_eq!(pages, [8, 9], "the page after the region is another one's");
}
