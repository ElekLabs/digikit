//! The table the service derives from the core's lists (`Shortcuts::refresh`): what it holds after modules come and go, what it logs, what does not fit, and what a rebuild does to a
//! press or a capture that is under way. The core is a `FakeCore` that lists the modules of `support::Modules`.
use dkrt_abi::binding::{BindingRow, SourceKind};
use dkrt_abi::platform::DeviceProfile;
use dkrt_abi::profiles::{ALL, KEY_GROUP_BASE};
use dkrt_abi::provider::query_list::{ListItems, ListRequest, ANY_KIND, CURSOR_END, Q_LIST};
use dkrt_abi::provider::shortcuts_wire::{full, ListedAction, MAX_ACTIONS, REVISION_REPLY_BYTES};
use dkrt_abi::provider::{Command, Query};
use dkrt_sdk::keys::{NO, PAGE, TRK, YES};
use dkrt_sdk::module_owner::ModuleOwner;
use dkrt_sdk::{logk, E_CONTEXT};
use dkrt_svc_shortcuts::bindings::MAX_BINDINGS;
use dkrt_svc_shortcuts::chords::KeyFlags;
use dkrt_svc_shortcuts::command::C_CAPTURE_NEXT;
use dkrt_svc_shortcuts::page::TopPage;
use dkrt_svc_shortcuts::query::{CaptureReply, FLAG_BOUND, FLAG_UNFITTED, Q_CAPTURE, Q_REVISION};
use dkrt_svc_shortcuts::shortcuts::Verdict;
use dkrt_test_support::{FakeCore, ServiceCall};

mod support;
use support::session::{core, key, tick};
use support::Owner as Shortcuts;
use support::{act, target, unbound, Act, FakeRoutine, Modules};

/// The group of the keys that select a track (`DK_KEYGROUP_TRACK`).
const TRACK: u32 = KEY_GROUP_BASE + 1;

/// Every device profile that has the hold key, the page key and the track group.
fn profiles() -> impl Iterator<Item = DeviceProfile> {
    ALL.iter()
        .copied()
        .filter(|p| p.key_code(TRK) != 0 && p.key_code(PAGE) != 0 && p.key_group(TRACK).is_some())
}

fn start() -> (DeviceProfile, FakeCore, Shortcuts, Modules) {
    let p = profiles().next().unwrap();
    let core = core(&p);
    (p, core, Shortcuts::new(), Modules::default())
}

fn logs(core: &FakeCore) -> Vec<(u16, [u32; 5])> {
    core.calls()
        .into_iter()
        .filter_map(|c| match c {
            ServiceCall::Log { kind, args, .. } => Some((kind, args)),
            _ => None,
        })
        .collect()
}

fn revision(s: &Shortcuts, core: &FakeCore) -> u32 {
    let mut reply = [0u8; REVISION_REPLY_BYTES];
    let n = Query::query(s, core, Q_REVISION, &[], &mut reply).unwrap();
    assert_eq!(n, REVISION_REPLY_BYTES);
    u32::from_be_bytes(reply)
}

/// The flags, item key and consumer of every listed action, over all pages of `Q_LIST`.
fn listed(s: &Shortcuts, core: &FakeCore) -> Vec<(u8, u32, u8)> {
    let (mut got, mut cursor) = (vec![], 0);
    loop {
        let mut reply = [0u8; 512];
        let req = ListRequest {
            kind: ANY_KIND,
            cursor,
        }
        .to_bytes();
        let n = Query::query(s, core, Q_LIST, &req, &mut reply).unwrap();
        let items = ListItems::parse(&reply[..n]).unwrap();
        cursor = items.next_cursor();
        got.extend(items.map(|i| (ListedAction::read(&i).unwrap().flags, i.key, i.consumer)));
        if cursor == CURSOR_END {
            return got;
        }
    }
}

#[test]
fn the_table_holds_the_bindings_of_the_loaded_modules_and_an_unloaded_modules_key_stops() {
    for p in profiles() {
        let core = core(&p);
        let (mut s, mut m) = (Shortcuts::new(), Modules::default());
        m.load(&core, 1, &[act("mantra", TRK, PAGE), unbound("density")]);
        s.refresh(&core);
        assert_eq!(s.bindings().count(), 1, "{}", p.name);
        let b = s.bindings().get(0).unwrap();
        assert_eq!((b.owner, b.clashed, b.inactive), (1, false, false));
        assert_eq!(
            (b.keys.hold(), b.keys.press().first()),
            (TRK as u8, PAGE as u8)
        );
        assert_eq!(b.target, target(1, "mantra"));
        key(&mut s, &p, &core, TRK, 0);
        assert_eq!(key(&mut s, &p, &core, PAGE, 0), Verdict::Swallow);
        key(&mut s, &p, &core, PAGE, KeyFlags::RELEASE);
        assert_eq!(
            core.fired(),
            [(b_target(), 0, true), (b_target(), 0, false)]
        );
        m.unload(&core, 1);
        assert_eq!(key(&mut s, &p, &core, PAGE, 0), Verdict::Pass);
        assert_eq!(s.bindings().count(), 0);
        assert_eq!(core.fired().len(), 2, "nothing more was fired");
    }
}

fn b_target() -> dkrt_abi::binding::TargetId {
    target(1, "mantra")
}

#[test]
fn a_change_reaches_the_table_at_the_next_key_and_the_revision_answered_is_the_tables() {
    let (p, core, mut s, mut m) = start();
    let first = revision(&s, &core);
    m.load(&core, 1, &[act("old", TRK, PAGE)]);
    assert_eq!(revision(&s, &core), first, "the table is not rebuilt yet");
    tick(&mut s, &core);
    let loaded = revision(&s, &core);
    assert_ne!(loaded, first);
    tick(&mut s, &core);
    assert_eq!(revision(&s, &core), loaded);
    // the module is loaded anew with another action: the next key is matched against the new table
    m.load(&core, 1, &[act("new", TRK, PAGE)]);
    key(&mut s, &p, &core, TRK, 0);
    key(&mut s, &p, &core, PAGE, 0);
    assert_eq!(core.fired(), [(target(1, "new"), 0, true)]);
    assert_eq!(s.bindings().count(), 1);
    assert_ne!(revision(&s, &core), loaded);
}

#[test]
fn a_press_in_a_group_fires_with_the_index_of_the_key() {
    for p in profiles() {
        let core = core(&p);
        let (mut s, mut m) = (Shortcuts::new(), Modules::default());
        m.load(&core, 1, &[act("solo", TRK, TRACK)]);
        let first = u32::from(p.key_group(TRACK).unwrap().first);
        assert_eq!(key(&mut s, &p, &core, TRK, 0), Verdict::Pass);
        assert_eq!(key(&mut s, &p, &core, first + 2, 0), Verdict::Swallow);
        key(&mut s, &p, &core, first + 2, KeyFlags::RELEASE);
        let solo = target(1, "solo");
        assert_eq!(
            core.fired(),
            [(solo, 2, true), (solo, 2, false)],
            "{}",
            p.name
        );
    }
}

#[test]
fn a_clash_goes_to_the_first_module_in_load_order_and_is_logged_once() {
    let (p, core, mut s, mut m) = start();
    // the later record loads first and keeps the keys
    m.load(&core, 2, &[act("first", TRK, PAGE)]);
    m.load(&core, 1, &[act("second", TRK, PAGE)]);
    s.refresh(&core);
    assert!(!s.bindings().get(0).unwrap().clashed);
    assert!(s.bindings().get(1).unwrap().clashed);
    let clash = (logk::SHORTCUT_CLASH, [1, 2, TRK, PAGE, 0]);
    assert_eq!(logs(&core), [clash]);
    key(&mut s, &p, &core, TRK, 0);
    key(&mut s, &p, &core, PAGE, 0);
    assert_eq!(core.fired(), [(target(2, "first"), 0, true)]);
    // another module comes: the clash is not new, so not logged again
    m.load(&core, 3, &[unbound("other")]);
    s.refresh(&core);
    assert_eq!(logs(&core), [clash]);
    // once the first module is gone the second one's binding works
    m.unload(&core, 2);
    s.refresh(&core);
    assert!(!s.bindings().get(0).unwrap().clashed);
}

#[test]
fn a_module_loaded_into_a_freed_record_does_not_take_the_keys_of_a_working_one() {
    let (p, core, mut s, mut m) = start();
    m.load(&core, 1, &[act("a", TRK, PAGE)]);
    m.load(&core, 2, &[act("b", TRK, PAGE)]);
    s.refresh(&core);
    m.unload(&core, 1);
    s.refresh(&core);
    m.load(&core, 1, &[act("c", TRK, PAGE)]);
    key(&mut s, &p, &core, TRK, 0);
    key(&mut s, &p, &core, PAGE, 0);
    assert_eq!(core.fired(), [(target(2, "b"), 0, true)]);
    assert_eq!(
        logs(&core).last(),
        Some(&(logk::SHORTCUT_CLASH, [1, 2, TRK, PAGE, 0]))
    );
}

#[test]
fn a_binding_with_no_hold_key_or_a_group_the_device_lacks_is_inactive_and_logged() {
    let (_, core, mut s, mut m) = start();
    m.load(
        &core,
        1,
        &[act("odd", TRK, KEY_GROUP_BASE + 40), act("single", 0, PAGE)],
    );
    s.refresh(&core);
    for i in 0..2 {
        let b = s.bindings().get(i).unwrap();
        assert!(!b.clashed && b.inactive);
    }
    assert_eq!(logs(&core).len(), 2);
    assert!(logs(&core).iter().all(|l| l.0 == logk::SHORTCUT_INACTIVE));
}

#[test]
fn a_binding_whose_action_is_not_listed_is_no_binding() {
    let (_, core, mut s, mut m) = start();
    m.load(&core, 1, &[act("density", TRK, PAGE)]);
    let (h, p) = ((TRK as u16).to_be_bytes(), (YES as u16).to_be_bytes());
    let ghost = BindingRow {
        source: [h[0], h[1], p[0], p[1]],
        target: target(1, "ghost"),
        owner: ModuleOwner::from_id(1).unwrap(),
        layer: 0,
    };
    core.set_bindings(9, &[(SourceKind::KEY.0, ghost)], None);
    s.refresh(&core);
    assert_eq!(s.bindings().count(), 0);
}

#[test]
fn a_list_the_core_refuses_leaves_the_table_and_is_read_again() {
    let (_, core, mut s, mut m) = start();
    m.load(&core, 1, &[act("a", TRK, PAGE)]);
    s.refresh(&core);
    let held = revision(&s, &core);
    core.set_bindings(held + 5, &[], Some(E_CONTEXT));
    s.refresh(&core);
    assert_eq!((s.bindings().count(), revision(&s, &core)), (1, held));
    core.set_bindings(held + 5, &[], None);
    s.refresh(&core);
    assert_eq!((s.bindings().count(), revision(&s, &core)), (0, held + 5));
}

/// `n` actions of one module, each with its own binding.
fn bound(n: usize, hold: u32) -> Vec<Act> {
    (0..n)
        .map(|i| act(&format!("a{i}"), hold, 20 + i as u32))
        .collect()
}

#[test]
fn a_binding_that_does_not_fit_the_table_is_logged_and_its_action_is_marked() {
    let (_, core, mut s, mut m) = start();
    m.load(&core, 1, &bound(MAX_BINDINGS, TRK));
    s.refresh(&core);
    assert!(!logs(&core).iter().any(|l| l.0 == logk::SHORTCUT_FULL));
    assert!(listed(&s, &core).iter().all(|a| a.0 & FLAG_UNFITTED == 0));
    m.load(
        &core,
        2,
        &[act("late", YES, NO), act("later", NO, YES), unbound("free")],
    );
    s.refresh(&core);
    assert_eq!(s.bindings().count(), MAX_BINDINGS);
    let full: Vec<_> = logs(&core)
        .into_iter()
        .filter(|l| l.0 == logk::SHORTCUT_FULL)
        .collect();
    assert_eq!(full, [(logk::SHORTCUT_FULL, [2, full::BINDINGS, 2, 0, 0])]);
    let got = listed(&s, &core);
    assert_eq!(got[0].0, FLAG_BOUND);
    assert_eq!(
        got[MAX_BINDINGS..],
        [(FLAG_UNFITTED, 0, 2), (FLAG_UNFITTED, 0, 2), (0, 0, 2)]
    );
}

#[test]
fn the_list_holds_max_actions_and_logs_the_rest() {
    let (_, core, mut s, mut m) = start();
    let acts: Vec<Act> = (0..16).map(|i| unbound(&format!("a{i}"))).collect();
    for owner in 1..=2 {
        m.load(&core, owner, &acts);
    }
    s.refresh(&core);
    assert_eq!(listed(&s, &core).len(), MAX_ACTIONS);
    assert!(logs(&core).is_empty());
    m.load(&core, 3, &[unbound("over")]);
    s.refresh(&core);
    assert_eq!(listed(&s, &core).len(), MAX_ACTIONS);
    assert_eq!(
        logs(&core),
        [(logk::SHORTCUT_FULL, [3, full::ACTIONS, 1, 0, 0])]
    );
}

#[test]
fn an_active_press_survives_a_rebuild_and_ends_without_off_when_its_module_was_loaded_anew() {
    let (p, core, mut s, mut m) = start();
    m.load(&core, 1, &[act("other", TRK, YES)]);
    m.load(&core, 2, &[act("held", TRK, PAGE)]);
    key(&mut s, &p, &core, TRK, 0);
    key(&mut s, &p, &core, PAGE, 0);
    // an older module goes: the binding moves in the table and stays active
    m.unload(&core, 1);
    s.refresh(&core);
    assert_eq!(s.active().map(|b| b.owner), Some(2));
    // the module is loaded anew with the same action: the old press is not the new file's
    m.load(&core, 2, &[act("held", TRK, PAGE)]);
    s.refresh(&core);
    assert!(s.active().is_none());
    key(&mut s, &p, &core, PAGE, KeyFlags::RELEASE);
    assert_eq!(core.fired(), [(target(2, "held"), 0, true)]);
}

#[test]
fn a_capture_ends_when_its_module_goes_or_is_loaded_anew_and_stays_when_another_does() {
    let (_, core, mut s, mut m) = start();
    m.load(&core, 2, &[unbound("wanted")]);
    s.refresh(&core);
    FakeRoutine::answer(Some(TopPage::new(
        ModuleOwner::from_id(2).unwrap(),
        7,
        0,
        0,
        false,
    )));
    let mut req = [0u8; 8];
    req[0] = 2;
    req[4..].copy_from_slice(&target(2, "wanted").item.0.to_be_bytes());
    let phase = |s: &Shortcuts| {
        let mut reply = [0u8; 32];
        let n = s.query(&core, Q_CAPTURE, &[], &mut reply).unwrap();
        CaptureReply::parse(&reply[..n]).unwrap().phase
    };
    s.command(&core, C_CAPTURE_NEXT, &req, &mut []).unwrap();
    m.load(&core, 1, &[unbound("other")]);
    s.refresh(&core);
    assert_eq!(phase(&s), 1);
    m.load(&core, 2, &[unbound("wanted")]);
    s.refresh(&core);
    assert_eq!(phase(&s), 0, "loaded anew");
    s.command(&core, C_CAPTURE_NEXT, &req, &mut []).unwrap();
    m.unload(&core, 2);
    s.refresh(&core);
    assert_eq!(phase(&s), 0, "gone");
}
