use super::*;
use crate::fast::interp::InterpBackend;

fn engine() -> FastEngine {
    FastEngine::new(Box::new(InterpBackend), &[0x100, 0x200])
}

/// A refused root reports its reason, a root with counters reports the nonzero decline kinds and the exits in
/// (pc, kind) order, and an untouched root is untried.
#[test]
fn roots_report_state_declines_and_exits() {
    let mut f = engine();
    f.slots[0].refused = Some("no loop".into());
    f.slots[1].calls = 3;
    f.slots[1].insns = 90;
    f.slots[1].cov.declined = [0, 2, 0, 0, 1];
    f.slots[1].cov.decl_why.insert("req: R3".into(), 2);
    f.slots[1].cov.exits.insert((0x140, "stop"), [1, 10, 5]);
    f.slots[1].cov.exits.insert((0x120, "guard"), [2, 20, 8]);

    let r = f.tier_report();
    assert_eq!(r.roots.len(), 2);
    assert_eq!(r.roots[0].pc, 0x100);
    assert_eq!(r.roots[0].state, RootState::Refused("no loop".into()));
    let b = &r.roots[1];
    assert_eq!(b.state, RootState::Untried);
    assert_eq!((b.calls, b.insns), (3, 90));
    let kinds: Vec<_> = b.declined.iter().map(|d| (d.kind, d.count)).collect();
    assert_eq!(kinds, [("req", 2), ("exit0", 1)]);
    assert_eq!(b.decline_reasons, [("req: R3".to_string(), 2)]);
    let at: Vec<_> = b.exits.iter().map(|e| (e.pc, e.kind, e.count)).collect();
    assert_eq!(at, [(0x120, "guard", 2), (0x140, "stop", 1)]);
}

/// The switch turns the counters on and off at run time.
#[test]
fn cov_switch_is_an_api() {
    let mut f = engine();
    f.set_cov(true);
    assert!(f.cov);
    f.set_cov(false);
    assert!(!f.cov);
}
