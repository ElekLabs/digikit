use super::*;
type Jobs = Broker<3, [u8; 4], [u8; 8]>;
fn work(jobs: &mut Jobs) -> WorkLease<[u8; 4]> {
    jobs.take_work().unwrap().unwrap()
}

#[test]
fn supersede_and_cancel_during_work_drop_late_results_without_touching_new_request() {
    let mut b = Jobs::new();
    let h = b.attach(0).unwrap();
    assert_eq!(b.attach(0), Ok(h));
    let first = b.begin(h, [1; 4]).unwrap();
    let old = work(&mut b);
    let second = b.begin(h, [2; 4]).unwrap();
    assert_ne!(first, second);
    assert!(b.take_work().unwrap().is_none());
    assert_eq!(b.poll(h, first), Err(E_NOT_FOUND));
    assert!(!b.finish_work(old, Outcome::Row([1; 8])).unwrap());
    assert_eq!(b.poll(h, second), Ok(Poll::Pending));
    assert!(b.take_event().unwrap().is_none());
    let current = work(&mut b);
    assert_eq!(current.request, [2; 4]);
    b.cancel(h, second).unwrap();
    assert_eq!(b.poll(h, second), Err(E_NOT_FOUND));
    assert!(!b.finish_work(current, Outcome::Done).unwrap());
    assert!(b.take_work().unwrap().is_none());
    assert!(b.take_event().unwrap().is_none());
    assert_eq!(b.attach(0), Ok(h)); // cancel does not free the client
    assert!(b.begin(h, [3; 4]).unwrap().id() > second.id());
}

#[test]
fn polled_rows_are_owned_and_poll_before_dispatch_suppresses_obsolete_hints() {
    let mut b = Jobs::new();
    let h = b.attach(0).unwrap();
    let t = b.begin(h, [9; 4]).unwrap();
    let lease = work(&mut b);
    b.finish_work(lease, Outcome::Row([5; 8])).unwrap();
    let copied = match b.poll(h, t).unwrap() {
        Poll::Row(row) => row,
        _ => panic!(),
    };
    assert_eq!(b.poll(h, t), Ok(Poll::Pending));
    assert!(b.take_event().unwrap().is_none());
    let next = b.begin(h, [2; 4]).unwrap();
    let lease = work(&mut b);
    b.finish_work(lease, Outcome::Row([6; 8])).unwrap();
    assert_eq!(copied, [5; 8]);
    assert_eq!(b.poll(h, next), Ok(Poll::Row([6; 8])));
}

#[test]
fn canceled_and_superseded_queued_events_never_dispatch() {
    let mut b = Jobs::new();
    let h = b.attach(0).unwrap();
    let t = b.begin(h, [1; 4]).unwrap();
    let lease = work(&mut b);
    b.finish_work(lease, Outcome::Row([1; 8])).unwrap();
    b.cancel(h, t).unwrap();
    assert!(b.take_event().unwrap().is_none());
    let t = b.begin(h, [2; 4]).unwrap();
    let lease = work(&mut b);
    b.finish_work(lease, Outcome::Done).unwrap();
    let next = b.begin(h, [3; 4]).unwrap();
    assert!(b.take_event().unwrap().is_none());
    assert_eq!(b.poll(h, t), Err(E_NOT_FOUND));
    assert_eq!(b.poll(h, next), Ok(Poll::Pending));
}

#[test]
fn reentrant_begin_cancel_and_active_event_return_preserve_new_edges() {
    let mut b = Jobs::new();
    let h = b.attach(0).unwrap();
    let t = b.begin(h, [1; 4]).unwrap();
    let lease = work(&mut b);
    b.finish_work(lease, Outcome::Row([1; 8])).unwrap();
    let event = b.take_event().unwrap().unwrap();
    assert_eq!(event.state, EventState::Row);
    assert_eq!(b.poll(h, t), Ok(Poll::Row([1; 8])));
    b.cancel(h, t).unwrap();
    let next = b.begin(h, [2; 4]).unwrap();
    assert_eq!(b.poll(event.handle, event.ticket), Err(E_NOT_FOUND));
    let lease = work(&mut b);
    b.finish_work(lease, Outcome::Row([2; 8])).unwrap();
    assert!(b.take_event().unwrap().is_none()); // one active callback per client
    b.finish_event(event).unwrap();
    let new_event = b.take_event().unwrap().unwrap();
    assert_eq!(new_event.ticket, next);
    assert_eq!(b.poll(h, next), Ok(Poll::Row([2; 8])));
    b.finish_event(new_event).unwrap();
    assert!(b.take_event().unwrap().is_none());
}

#[test]
fn polling_during_active_callback_can_advance_same_ticket_and_queue_new_hint() {
    let mut b = Jobs::new();
    let h = b.attach(0).unwrap();
    let t = b.begin(h, [1; 4]).unwrap();
    let lease = work(&mut b);
    b.finish_work(lease, Outcome::Row([1; 8])).unwrap();
    let old = b.take_event().unwrap().unwrap();
    assert_eq!(b.poll(h, t), Ok(Poll::Row([1; 8])));
    let lease = work(&mut b);
    b.finish_work(lease, Outcome::Done).unwrap();
    b.finish_event(old).unwrap();
    let done = b.take_event().unwrap().unwrap();
    assert_eq!(done.state, EventState::Done);
    assert_eq!(b.poll(h, t), Ok(Poll::Done));
    b.finish_event(done).unwrap();
    assert!(b.take_work().unwrap().is_none());
}

#[test]
fn retire_waits_for_both_pins_before_record_reuse_and_invalidates_identity_now() {
    let mut b = Jobs::new();
    let h = b.attach(1).unwrap();
    let t = b.begin(h, [1; 4]).unwrap();
    let lease = work(&mut b);
    b.finish_work(lease, Outcome::Row([1; 8])).unwrap();
    let event = b.take_event().unwrap().unwrap();
    b.poll(h, t).unwrap();
    let lease = work(&mut b);
    assert!(!b.retire(1).unwrap());
    assert!(!b.quiescent(1).unwrap());
    assert_eq!(b.attach(1), Err(E_BUSY));
    assert_eq!(b.begin(h, [2; 4]), Err(E_NOT_FOUND));
    assert_eq!(b.poll(h, t), Err(E_NOT_FOUND));
    assert_eq!(b.cancel(h, t), Err(E_NOT_FOUND));
    assert!(b.take_event().unwrap().is_none());
    assert!(!b.finish_work(lease, Outcome::Row([9; 8])).unwrap());
    assert!(!b.quiescent(1).unwrap());
    assert_eq!(b.attach(1), Err(E_BUSY));
    b.finish_event(event).unwrap();
    assert!(b.quiescent(1).unwrap());
    let fresh = b.attach(1).unwrap();
    assert_ne!(h, fresh);
    assert!(!b.quiescent(1).unwrap());
    assert_eq!(b.poll(h, t), Err(E_NOT_FOUND));
}

#[test]
fn failed_init_retirement_needs_no_fini_and_suppresses_queued_results() {
    let mut b = Jobs::new();
    let h = b.attach(0).unwrap();
    assert!(b.retire(0).unwrap());
    assert!(b.quiescent(0).unwrap());
    let fresh = b.attach(0).unwrap();
    assert_ne!(h, fresh);
    b.begin(fresh, [1; 4]).unwrap();
    let lease = work(&mut b);
    b.finish_work(lease, Outcome::Done).unwrap();
    assert!(b.retire(0).unwrap());
    assert!(b.take_event().unwrap().is_none());
    assert!(b.take_work().unwrap().is_none());
    assert!(b.quiescent(0).unwrap());
}

#[test]
fn round_robin_work_and_events_respect_row_backpressure_without_blocking_others() {
    let mut b = Jobs::new();
    let handles = [
        b.attach(0).unwrap(),
        b.attach(1).unwrap(),
        b.attach(2).unwrap(),
    ];
    let tickets = [
        b.begin(handles[0], [0; 4]).unwrap(),
        b.begin(handles[1], [1; 4]).unwrap(),
        b.begin(handles[2], [2; 4]).unwrap(),
    ];
    for owner in 0..3 {
        let lease = work(&mut b);
        assert_eq!(lease.owner, owner);
        b.finish_work(lease, Outcome::Row([owner as u8; 8]))
            .unwrap();
    }
    assert!(b.take_work().unwrap().is_none());
    for owner in 0..3 {
        let event = b.take_event().unwrap().unwrap();
        assert_eq!(event.owner, owner);
        b.finish_event(event).unwrap();
    }
    assert_eq!(b.poll(handles[1], tickets[1]), Ok(Poll::Row([1; 8])));
    let lease = work(&mut b);
    assert_eq!(lease.owner, 1);
    b.finish_work(lease, Outcome::Pending).unwrap();
    b.poll(handles[0], tickets[0]).unwrap();
    let lease = work(&mut b);
    assert_eq!(lease.owner, 0);
    b.finish_work(lease, Outcome::Pending).unwrap();
    let lease = work(&mut b);
    assert_eq!(lease.owner, 1);
}

#[test]
fn terminal_results_are_sticky_and_poll_clears_terminal_hints() {
    for outcome in [Outcome::Done, Outcome::Error(-3)] {
        let mut b = Jobs::new();
        let h = b.attach(0).unwrap();
        let t = b.begin(h, [1; 4]).unwrap();
        let lease = work(&mut b);
        b.finish_work(lease, outcome).unwrap();
        let expected = if matches!(outcome, Outcome::Done) {
            Poll::Done
        } else {
            Poll::Error(-3)
        };
        assert_eq!(b.poll(h, t), Ok(expected));
        assert_eq!(b.poll(h, t), Ok(expected));
        assert!(b.take_event().unwrap().is_none());
        assert!(b.take_work().unwrap().is_none());
    }
}

#[test]
fn invalid_and_duplicate_leases_cannot_unpin_or_publish() {
    let mut b = Jobs::new();
    let h = b.attach(0).unwrap();
    let t = b.begin(h, [1; 4]).unwrap();
    let lease = work(&mut b);
    let mut forged = lease;
    forged.nonce += 1;
    assert_eq!(b.finish_work(forged, Outcome::Done), Err(E_NOT_FOUND));
    assert!(b.take_work().unwrap().is_none());
    assert_eq!(b.finish_work(lease, Outcome::Error(0)), Err(E_FORMAT));
    assert_eq!(b.finish_work(lease, Outcome::Error(2)), Err(E_FORMAT));
    assert!(b.take_work().unwrap().is_none());
    assert_eq!(b.poll(h, t), Ok(Poll::Pending));
    b.finish_work(lease, Outcome::Pending).unwrap();
    let current = work(&mut b);
    assert_eq!(b.finish_work(lease, Outcome::Done), Err(E_NOT_FOUND));
    b.finish_work(current, Outcome::Row([1; 8])).unwrap();
    let event = b.take_event().unwrap().unwrap();
    let mut forged = event;
    forged.state = EventState::Done;
    assert_eq!(b.finish_event(forged), Err(E_NOT_FOUND));
    assert!(!b.retire(0).unwrap());
    assert_eq!(b.attach(0), Err(E_BUSY));
    b.finish_event(event).unwrap();
    assert_eq!(b.finish_event(event), Err(E_NOT_FOUND));
    assert!(b.quiescent(0).unwrap());
}

#[test]
fn invalid_owners_handles_tickets_and_zero_capacity_fail_cleanly() {
    let mut empty = Broker::<0, u32, u32>::new();
    assert_eq!(empty.attach(0), Err(E_NOT_FOUND));
    assert!(empty.take_work().unwrap().is_none());
    assert!(empty.take_event().unwrap().is_none());
    assert_eq!(empty.retire(0), Err(E_NOT_FOUND));
    let mut b = Jobs::new();
    let h = b.attach(0).unwrap();
    let t = b.begin(h, [1; 4]).unwrap();
    assert_eq!(b.attach(3), Err(E_NOT_FOUND));
    assert_eq!(b.quiescent(3), Err(E_NOT_FOUND));
    assert_eq!(b.begin(Handle::from_id(0), [1; 4]), Err(E_NOT_FOUND));
    assert_eq!(b.poll(h, Ticket::from_id(0)), Err(E_NOT_FOUND));
    assert_eq!(b.cancel(h, Ticket::from_id(0)), Err(E_NOT_FOUND));
    assert_eq!(b.poll(Handle::from_id(h.id() + 100), t), Err(E_NOT_FOUND));
    assert_eq!(
        b.poll(Handle::from_id(u32::MAX), Ticket::from_id(t.id())),
        Err(E_NOT_FOUND)
    );
    assert_eq!(
        b.poll(Handle::from_id(h.id()), Ticket::from_id(u32::MAX)),
        Err(E_NOT_FOUND)
    );
    assert_eq!(
        b.poll(Handle::from_id(h.id()), Ticket::from_id(t.id())),
        Ok(Poll::Pending)
    );
}

#[test]
fn session_ids_and_lease_nonces_exhaust_without_wrapping_or_destroying_existing_state() {
    let mut b = Jobs::new();
    let h = b.attach(0).unwrap();
    let t = b.begin(h, [1; 4]).unwrap();
    b.next_id = i32::MAX as u32 - 1;
    let lease = work(&mut b);
    b.finish_work(lease, Outcome::Row([1; 8])).unwrap();
    let event = b.take_event().unwrap().unwrap();
    assert_eq!(event.nonce, i32::MAX as u32);
    assert_eq!(b.begin(h, [2; 4]), Err(E_TOO_BIG));
    assert_eq!(b.attach(1), Err(E_TOO_BIG));
    assert_eq!(b.attach(0), Ok(h));
    assert_eq!(b.poll(h, t), Ok(Poll::Row([1; 8])));
    assert_eq!(b.take_work().err(), Some(E_TOO_BIG));
    b.finish_event(event).unwrap();
    assert!(b.retire(0).unwrap());
    assert_eq!(b.attach(0), Err(E_TOO_BIG));
    assert_eq!(b.next_id, 0);
    let mut b = Jobs::new();
    b.next_id = i32::MAX as u32;
    let last = b.attach(0).unwrap();
    assert_eq!(last.id(), i32::MAX as u32);
    assert_eq!(b.begin(last, [1; 4]), Err(E_TOO_BIG));
}
#[test]
fn exhaustion_keeps_queued_events_and_last_ticket_identity_intact() {
    let mut b = Jobs::new();
    let h = b.attach(0).unwrap();
    let t = b.begin(h, [1; 4]).unwrap();
    let lease = work(&mut b);
    b.finish_work(lease, Outcome::Done).unwrap();
    b.next_id = 0;
    assert_eq!(b.take_event().err(), Some(E_TOO_BIG));
    assert_eq!(b.clients[0].event, Some((t, EventState::Done)));
    assert_eq!(b.poll(h, t), Ok(Poll::Done));
    assert!(b.retire(0).unwrap());
    let mut b = Jobs::new();
    let h = b.attach(0).unwrap();
    b.next_id = i32::MAX as u32;
    let last = b.begin(h, [2; 4]).unwrap();
    assert_eq!(last.id(), i32::MAX as u32);
    assert_eq!(b.begin(h, [3; 4]), Err(E_TOO_BIG));
    assert_eq!(b.poll(h, last), Ok(Poll::Pending));
    assert_eq!(b.take_work().err(), Some(E_TOO_BIG));
}
