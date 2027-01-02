use super::*;

fn armed(count: u32, last: u32) -> Ack {
    Ack {
        status: STATUS_ARMED,
        count,
        last,
        ..Ack::default()
    }
}

/// A link whose receiver answered at block 101 with 10 pages and sequence number 4, with page 6 in flight.
fn in_flight() -> (PageLink, u32) {
    let mut link = PageLink::new(100);
    assert_eq!(link.poll(101, Some(armed(10, 0x0463))), Ok(Next::Ready));
    let tag = link.next_tag(6);
    assert_eq!(tag, 0xd050_0006);
    link.sent(tag, 101);
    (link, tag)
}

#[test]
fn the_request_goes_at_once_and_every_75_blocks_until_200_ms() {
    let mut link = PageLink::new(100);
    let seen: [_; 4] = [100, 174, 175, 399].map(|now| link.poll(now, None));
    assert_eq!(
        seen,
        [Ok(Next::Ask), Ok(Next::Wait), Ok(Next::Ask), Ok(Next::Ask)]
    );
    assert_eq!(link.poll(400, None), Err(Broken::Timeout));
}

#[test]
fn a_page_is_acknowledged_by_one_more_page_with_its_name() {
    let (mut link, tag) = in_flight();
    for other in [armed(10, 0x0506), armed(11, 0x0507), armed(12, 0x0506)] {
        assert_eq!(link.poll(102, Some(other)), Ok(Next::Wait));
    }
    assert_eq!(
        link.poll(102, Some(armed(11, tag_last(tag)))),
        Ok(Next::Acked)
    );
    assert_eq!(link.next_tag(7), 0xd060_0007);
}

#[test]
fn a_late_page_is_sent_three_more_times_then_the_load_ends() {
    let (mut link, _) = in_flight();
    assert_eq!(link.poll(175, None), Ok(Next::Wait));
    for n in 1..=3 {
        assert_eq!(link.poll(101 + 75 * n, None), Ok(Next::Resend));
        link.resent(101 + 75 * n);
    }
    assert_eq!(link.poll(101 + 75 * 4, None), Err(Broken::Timeout));
}

#[test]
fn only_a_new_error_ends_the_load_and_a_dead_receiver_always_does() {
    let (mut link, _) = in_flight();
    let error = |errcount, error| Ack {
        status: STATUS_ERROR,
        errcount,
        error,
        ..Ack::default()
    };
    assert_eq!(link.poll(102, Some(error(0, ERR_SEQ))), Ok(Next::Wait));
    assert_eq!(link.poll(102, Some(error(1, ERR_SEQ))), Err(Broken::Tag));
    assert_eq!(link.poll(102, Some(error(1, ERR_TAG))), Err(Broken::Tag));
    assert_eq!(link.poll(102, Some(error(1, 9))), Err(Broken::Receiver));
    let dead = Ack {
        status: STATUS_DEAD,
        ..Ack::default()
    };
    assert_eq!(link.poll(102, Some(dead)), Err(Broken::Dead));
}

#[test]
fn the_block_clock_may_wrap() {
    let mut link = PageLink::new(u32::MAX - 15);
    assert_eq!(link.poll(283, None), Ok(Next::Ask));
    assert_eq!(link.poll(284, None), Err(Broken::Timeout));
}
