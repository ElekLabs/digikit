//! `dk_shortcuts_check`: what it says about keys, that it says it as a capture does, and what each refusal is.
mod support;

use dkrt_abi::binding::TargetId;
use dkrt_abi::profiles::KEY_GROUP_BASE;
use dkrt_abi::provider::name_hash;
use dkrt_sdk::keys::{NO, TRIG1, TRK, YES};
use dkrt_sdk::{E_CONTEXT, E_CONTRACT, E_NOT_FOUND, E_RANGE};
use dkrt_svc_shortcuts::chords::KeyFlags;
use dkrt_svc_shortcuts::module_calls::{
    CheckResult, CAPTURE_CLASH, CAPTURE_INACTIVE, CAPTURE_STOCK, CHECK_SAME_KEY,
};
use dkrt_svc_shortcuts::page::TopPage;
use dkrt_test_support::{start_boxed, FakeCore, OwnerBox, ServiceCall};
use support::{
    act, capture, core_with_table, owner, session, taken, target, unbound, FakeRoutine, Modules,
    Owner,
};

/// Module 3 has `kept` on TRK+YES; module 5 has `mine`, with no keys, and `bank`, on TRK and the trig keys.
fn started() -> (FakeCore, OwnerBox<Owner>) {
    let mut core = core_with_table();
    core.device = dkrt_abi::profiles::ALL[0].id;
    let mut s = start_boxed::<Owner>(&core).unwrap();
    let mut m = Modules::default();
    m.load(&core, 3, &[act("kept", TRK, YES)]);
    m.load(
        &core,
        5,
        &[unbound("mine"), act("bank", TRK, KEY_GROUP_BASE + 2)],
    );
    s.refresh(&core);
    FakeRoutine::answer(None);
    (core, s)
}

fn blank() -> CheckResult {
    CheckResult {
        size: core::mem::size_of::<CheckResult>() as u32,
        flags: 0xff,
        press_count: 0,
        press: 0,
        clash_module: 7,
        clash_action: 7,
        source: [0; 4],
        stock_name: [0xff; 16],
    }
}

fn check(
    s: &Owner,
    core: &FakeCore,
    target: TargetId,
    hold: u32,
    press: u32,
) -> Result<CheckResult, i32> {
    let mut out = blank();
    unsafe { s.check_into(core, target, hold, press, &mut out) }.map(|()| out)
}

#[test]
fn keys_that_another_action_has_name_it_and_its_own_keys_do_not() {
    let _g = dkrt_test_support::contract::locked();
    let (core, s) = started();
    let got = check(&s, &core, target(5, "mine"), TRK, YES).unwrap();
    assert_eq!(
        got.flags & (CAPTURE_CLASH | CAPTURE_INACTIVE),
        CAPTURE_CLASH
    );
    assert_eq!((got.clash_module, got.clash_action), (3, name_hash("kept")));
    assert_eq!((u32::from(got.press), got.press_count), (YES, 1));
    assert_eq!(got.source, [0, TRK as u8, 0, YES as u8]);
    let own = check(&s, &core, target(3, "kept"), TRK, YES).unwrap();
    assert_eq!(own.flags & CAPTURE_CLASH, 0);
    assert_eq!((own.clash_module, own.clash_action), (0, 0));
    // no action: the keys alone, against every binding
    let alone = check(&s, &core, TargetId::new(0, 0), TRK, YES).unwrap();
    assert_eq!(alone.clash_action, name_hash("kept"));
}

#[test]
fn it_says_of_keys_what_a_capture_of_them_says() {
    let _g = dkrt_test_support::contract::locked();
    let (core, mut s) = started();
    let p = &dkrt_abi::profiles::ALL[0];
    FakeRoutine::answer(Some(TopPage::new(owner(5), name_hash("page"), 0, 0, false)));
    for (hold, press) in [(TRK, YES), (dkrt_sdk::keys::FUNC, dkrt_sdk::keys::PLAY)] {
        capture(&mut s, &core, 5, "mine").unwrap();
        session::key(&mut s, p, &core, hold, 0);
        session::key(&mut s, p, &core, press, 0);
        let recorded = taken(&s, &core);
        let asked = check(&s, &core, target(5, "mine"), hold, press).unwrap();
        assert_eq!(asked.source, recorded.source);
        assert_eq!(asked.flags & CAPTURE_CLASH != 0, recorded.clash);
        assert_eq!(asked.flags & CAPTURE_INACTIVE != 0, recorded.inactive);
        s.cancel_by_module(&core);
        session::key(&mut s, p, &core, press, KeyFlags::RELEASE);
        session::key(&mut s, p, &core, hold, KeyFlags::RELEASE);
    }
}

#[test]
fn a_stock_combination_is_named_and_a_group_gives_its_keys_or_is_inactive() {
    let _g = dkrt_test_support::contract::locked();
    let (core, s) = started();
    let stock = check(
        &s,
        &core,
        target(5, "mine"),
        dkrt_sdk::keys::FUNC,
        dkrt_sdk::keys::PLAY,
    )
    .unwrap();
    assert_eq!(stock.flags & CAPTURE_STOCK, CAPTURE_STOCK);
    assert!(stock.stock_name[0] != 0 && stock.stock_name[15] == 0);
    let group = check(&s, &core, target(5, "bank"), TRK, KEY_GROUP_BASE + 2).unwrap();
    assert_eq!((u32::from(group.press), group.press_count), (TRIG1, 16));
    assert_eq!(
        group.source,
        [0, TRK as u8, 1, 1],
        "the first group with these keys"
    );
    let lacking = check(&s, &core, target(5, "bank"), TRK, KEY_GROUP_BASE + 6).unwrap();
    assert_eq!(lacking.flags & CAPTURE_INACTIVE, CAPTURE_INACTIVE);
}

#[test]
fn a_check_records_nothing_and_changes_nothing() {
    let _g = dkrt_test_support::contract::locked();
    let (core, mut s) = started();
    FakeRoutine::answer(Some(TopPage::new(owner(5), name_hash("page"), 0, 0, false)));
    capture(&mut s, &core, 5, "mine").unwrap();
    let (before, revision, calls) = (taken(&s, &core), s.revision(), core.calls().len());
    check(&s, &core, target(5, "mine"), TRK, NO).unwrap();
    assert_eq!(taken(&s, &core), before);
    assert_eq!(s.revision(), revision);
    assert!(core.calls()[calls..]
        .iter()
        .all(|c| matches!(c, ServiceCall::Log { .. })));
}

#[test]
fn what_it_cannot_answer_is_refused_and_leaves_the_struct() {
    let _g = dkrt_test_support::contract::locked();
    let (core, s) = started();
    let mine = target(5, "mine");
    assert_eq!(
        unsafe { s.check_into(&core, mine, TRK, YES, core::ptr::null_mut()) },
        Err(E_RANGE)
    );
    let mut small = blank();
    small.size = 32;
    assert_eq!(
        unsafe { s.check_into(&core, mine, TRK, YES, &mut small) },
        Err(E_CONTRACT)
    );
    assert_eq!(small.flags, 0xff);
    assert_eq!(
        check(&s, &core, target(5, "gone"), TRK, YES),
        Err(E_NOT_FOUND)
    );
    // no hold, no key, a number past 16 bits
    for (hold, press) in [(0, YES), (TRK, 0), (TRK, 0x1_000a)] {
        assert_eq!(
            check(&s, &core, mine, hold, press),
            Err(E_CONTRACT),
            "{hold} {press}"
        );
    }
    core.other_task.set(true);
    assert_eq!(check(&s, &core, mine, TRK, YES), Err(E_CONTEXT));
}

#[test]
fn an_action_takes_a_key_group_or_one_key_as_its_own_keys_are() {
    let _g = dkrt_test_support::contract::locked();
    let (core, mut s) = started();
    let group = KEY_GROUP_BASE + 2;
    assert_eq!(
        check(&s, &core, target(5, "mine"), TRK, group),
        Err(E_CONTRACT)
    );
    assert_eq!(
        check(&s, &core, target(5, "bank"), TRK, YES),
        Err(E_CONTRACT)
    );
    // a capture follows the same rule: one key for `mine`, the group for `bank`
    let p = &dkrt_abi::profiles::ALL[0];
    FakeRoutine::answer(Some(TopPage::new(owner(5), name_hash("page"), 0, 0, false)));
    for (action, count) in [("mine", 1), ("bank", 16)] {
        capture(&mut s, &core, 5, action).unwrap();
        session::key(&mut s, p, &core, TRK, 0);
        session::key(&mut s, p, &core, TRIG1, 0);
        assert_eq!(taken(&s, &core).press_count, count, "{action}");
        s.cancel_by_module(&core);
        session::key(&mut s, p, &core, TRIG1, KeyFlags::RELEASE);
        session::key(&mut s, p, &core, TRK, KeyFlags::RELEASE);
    }
}

#[test]
fn a_hold_key_that_is_a_press_key_is_said_not_refused() {
    let _g = dkrt_test_support::contract::locked();
    let (core, s) = started();
    let one = check(&s, &core, target(5, "mine"), TRK, TRK).unwrap();
    assert_eq!(one.flags & CHECK_SAME_KEY, CHECK_SAME_KEY);
    let within = check(&s, &core, target(5, "bank"), TRIG1, KEY_GROUP_BASE + 2).unwrap();
    assert_eq!(within.flags & CHECK_SAME_KEY, CHECK_SAME_KEY);
    let apart = check(&s, &core, target(5, "mine"), TRK, YES).unwrap();
    assert_eq!(apart.flags & CHECK_SAME_KEY, 0);
}
