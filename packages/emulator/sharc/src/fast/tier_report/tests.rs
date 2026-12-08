use super::*;
use crate::fast::interp::InterpBackend;
use crate::fast::{FastTier, glue};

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

/// Each engine's switch governs its own calls: a second engine built or switched off between two calls of the
/// first does not turn the first one's coverage notes (decline reasons, guard sites) off.
#[test]
fn cov_switch_is_per_engine() {
    use crate::{mem::Mem, rt::St};
    let mut s = St::new(Mem::new());
    s.core = crate::default_core();
    let mut a = engine();
    a.set_cov(true);
    let mut b = engine();
    b.set_cov(false);
    a.run(&mut s, 0x100);
    assert!(glue::cov_on(), "engine A keeps its coverage notes");
    b.run(&mut s, 0x100);
    assert!(!glue::cov_on(), "engine B has none");
    a.run(&mut s, 0x100);
    assert!(glue::cov_on());
    assert!(a.cov && !b.cov);
}

/// The `cov run` line is built from the report alone and carries the slot's own counters unchanged (the form the
/// engine printed before the report existed): one source, nothing counted twice.
#[test]
fn cov_run_line_matches_the_slot_counters() {
    let mut f = engine();
    f.slots[1].calls = 3;
    f.slots[1].insns = 90;
    f.slots[1].cov.declined = [0, 2, 0, 0, 1];
    f.slots[1].cov.decl_why.insert("req: R3".into(), 2);
    f.slots[1].cov.exits.insert((0x120, "guard"), [2, 20, 8]);
    let r = f.tier_report();
    let s = &f.slots[1];
    let old_exits: Vec<String> = s
        .cov
        .exits
        .iter()
        .map(|((at, k), e)| format!("{at:#x}:{k}:{}:{}:{}", e[0], e[1], e[2]))
        .collect();
    let line = cov_run_line(&r.roots[1]);
    assert!(line.contains(&format!("declined={:?}", s.cov.declined)));
    assert!(line.contains(&format!("exits={}", old_exits.join(";"))));
    assert!(line.contains("declwhy=2x req: R3"));
    assert!(line.contains("calls=3 insns=90"));
}

/// A reset clears what a window counted (declines, reasons, exits) and keeps what the tier decides on (`calls`, `insns`, the
/// state); the report says whether the counters are being kept.
#[test]
fn reset_clears_the_window_not_the_decision_inputs() {
    let mut f = engine();
    f.slots[0].refused = Some("no loop".into());
    f.slots[1].calls = 3;
    f.slots[1].insns = 90;
    f.slots[1].cov.declined = [0, 2, 0, 0, 1];
    f.slots[1].cov.decl_why.insert("req: R3".into(), 2);
    f.slots[1].cov.exits.insert((0x120, "guard"), [2, 20, 8]);
    assert!(!f.tier_report().cov);
    f.set_cov(true);
    assert!(f.tier_report().cov);

    f.reset_cov();
    let r = f.tier_report();
    assert_eq!(r.roots[0].state, RootState::Refused("no loop".into()));
    let b = &r.roots[1];
    assert_eq!((b.calls, b.insns), (3, 90));
    assert!(b.declined.is_empty() && b.decline_reasons.is_empty() && b.exits.is_empty());
}
