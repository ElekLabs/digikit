use super::*;
use sharc_peer::{RootReport, TierDecline, TierExit};

fn root(pc: u32, state: RootState) -> RootReport {
    RootReport {
        pc,
        state,
        calls: 0,
        insns: 0,
        declined: vec![],
        decline_reasons: vec![],
        exits: vec![],
    }
}

/// A DSP without a fast tier says so, with no roots: a consumer tells it from a tier that built nothing.
#[test]
fn no_fast_tier_is_stated() {
    let v = tier_report_json(None);
    assert_eq!(v, json!({"fast": false, "cov": false, "roots": []}));
}

/// Each root carries its state and, only when refused, the reason; declines and exits keep their kinds and sites.
#[test]
fn roots_carry_state_reason_declines_and_exits() {
    let mut built = root(0x200, RootState::Built);
    built.calls = 4;
    built.insns = 120;
    built.declined = vec![TierDecline {
        kind: "req",
        count: 2,
    }];
    built.decline_reasons = vec![("req: R3".into(), 2)];
    built.exits = vec![TierExit {
        pc: 0x220,
        kind: "guard",
        count: 3,
        insns: 30,
        gap_insns: 9,
    }];
    let report = TierReport {
        cov: true,
        roots: vec![root(0x100, RootState::Refused("no loop".into())), built],
    };
    let v = tier_report_json(Some(&report));
    assert_eq!(v["fast"], true);
    assert_eq!(v["cov"], true);
    let r = &v["roots"];
    assert_eq!(
        (r[0]["state"].as_str(), r[0]["reason"].as_str()),
        (Some("refused"), Some("no loop"))
    );
    assert!(r[1]["reason"].is_null());
    assert_eq!(r[1]["declined"], json!({"req": 2}));
    assert_eq!(r[1]["decline_reasons"], json!([["req: R3", 2]]));
    assert_eq!(
        r[1]["exits"],
        json!([{"pc": 0x220, "kind": "guard", "count": 3, "insns": 30, "gap_insns": 9}])
    );
}
