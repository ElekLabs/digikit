use super::*;
use crate::effects::fixture::{effect, loaded, ROUTE_MASTER, ROUTE_SEND};

/// The describe words of an effect module: one word for each of its rows that has a page, in row order: the row (bits 0 to 7), then the route it runs on, the route the settings
/// give it, the routes it allows and its default, four bits each. A module with no such row gets no word.
#[test]
fn describe_gives_one_word_for_each_effect_row_of_the_consumer() {
    use dkrt_abi::provider::{ConsumerId, Describe, WordSink};
    use dkrt_test_support::FakeCore;
    let _g = crate::test_lock::hold();
    let core = FakeCore::new();
    let both = ROUTE_MASTER | ROUTE_SEND;
    let rows: std::vec::Vec<_> = [
        (0, 1usize, both, true),
        (2, 1, ROUTE_MASTER, false),
        (3, 2, both, false),
    ]
    .iter()
    .map(|&(k, rec, allow, send)| {
        let id = [b'm', b'0' + k as u8];
        (k, effect(rec, &id, allow, ROUTE_MASTER, send))
    })
    .collect();
    let effects = loaded(&rows);
    unsafe {
        // row 0 is saved as master while it runs on the send bus (a change waiting for its reload)
        core.settings
            .borrow_mut()
            .push((b"fx/route/m0".to_vec(), std::vec![0]));
        RouteView.publish(&core, &effects);
    }
    let words = |who: u8| {
        let mut buf = [0u32; 8];
        let mut sink = WordSink::new(&mut buf);
        <crate::fx::Fx as Describe<FakeCore>>::describe(&core, ConsumerId::new(who), &mut sink);
        sink.words().to_vec()
    };
    let word = |row: u32, running: u8, saved: u8, allowed: u8, dflt: u8| {
        row | (running as u32) << 8
            | (saved as u32) << 12
            | (allowed as u32) << 16
            | (dflt as u32) << 20
    };
    assert_eq!(
        words(2),
        std::vec![
            word(0, ROUTE_SEND, ROUTE_MASTER, both, ROUTE_MASTER),
            word(2, ROUTE_MASTER, ROUTE_MASTER, ROUTE_MASTER, ROUTE_MASTER),
        ]
    );
    assert_eq!(
        words(3),
        std::vec![word(3, ROUTE_MASTER, ROUTE_MASTER, both, ROUTE_MASTER)]
    );
    assert_eq!(
        words(9),
        std::vec::Vec::<u32>::new(),
        "no row of that consumer: no section"
    );
    assert_eq!(
        words(0),
        std::vec::Vec::<u32>::new(),
        "a free row has owner 0, which is no consumer"
    );
    RouteView.reset();
}

/// `describe` runs on the MODULES command handler's task and can be preempted by the task that removes or re-routes an effect. At each point where a task switch can fall in (each
/// time the interrupt mask is given back), the words are those of the state before or after the change, never the owner of one with the route or the limits of the other.
#[test]
fn describe_is_one_state_when_the_effect_changes_between_its_reads() {
    use dkrt_abi::provider::{ConsumerId, Describe, WordSink};
    use dkrt_test_support::FakeCore;
    let _g = crate::test_lock::hold();
    let both = ROUTE_MASTER | ROUTE_SEND;
    let words = |core: &FakeCore| {
        let mut buf = [0u32; 8];
        let mut sink = WordSink::new(&mut buf);
        <crate::fx::Fx as Describe<FakeCore>>::describe(core, ConsumerId::new(2), &mut sink);
        sink.words().to_vec()
    };
    let word = |running: u8, allowed: u8| {
        (running as u32) << 8
            | (ROUTE_MASTER as u32) << 12
            | (allowed as u32) << 16
            | (ROUTE_MASTER as u32) << 20
    };
    // before: effect row 0 of record 1 runs on the send bus and allows both; after: another module (record 2) holds the row, on the master, allowing the master only
    fn state(rec: usize, send: bool, allow: u8) -> crate::effects::Effects {
        loaded(&[(0, effect(rec, b"m0", allow, ROUTE_MASTER, send))])
    }
    for at in 1..=6 {
        let core = FakeCore::new();
        unsafe { RouteView.publish(&core, &state(1, true, both)) };
        assert_eq!(words(&core), std::vec![word(ROUTE_SEND, both)]);
        core.host.interrupt_at_restore(at, || {
            let core = FakeCore::new();
            unsafe { RouteView.publish(&core, &state(2, false, ROUTE_MASTER)) };
        });
        let got = words(&core);
        assert!(
            got == std::vec![word(ROUTE_SEND, both)] || got.is_empty(),
            "restore {at}: {got:x?} is a mix of the two states"
        );
        RouteView.reset();
    }
}

/// `RouteView::reset` is the host tests' return to the start: the table published before it is gone too, so a later `describe` does not answer with the effects of the run before.
#[test]
fn reset_forgets_the_published_effect_words() {
    use dkrt_abi::provider::{ConsumerId, Describe, WordSink};
    use dkrt_test_support::FakeCore;
    let _g = crate::test_lock::hold();
    let core = FakeCore::new();
    unsafe {
        RouteView.publish(
            &core,
            &loaded(&[(0, effect(1, b"", ROUTE_MASTER, ROUTE_MASTER, false))]),
        );
    }
    let words = |core: &FakeCore| {
        let mut buf = [0u32; 8];
        let mut sink = WordSink::new(&mut buf);
        <crate::fx::Fx as Describe<FakeCore>>::describe(core, ConsumerId::new(2), &mut sink);
        sink.words().len()
    };
    assert_eq!(words(&core), 1, "published");
    RouteView.reset();
    assert_eq!(words(&core), 0, "reset forgot the published table");
}
