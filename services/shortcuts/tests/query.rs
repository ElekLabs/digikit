//! `Q_LIST` of the shortcuts service: every action with the keys it has, what is wrong with them, and the module that declares it.
mod support;

use dkrt_abi::binding::{layer, BindingRow, SourceKind};
use dkrt_abi::profiles::KEY_GROUP_BASE;
use dkrt_abi::provider::query_list::{
    ListItem, ListItems, ListRequest, ANY_KIND, CURSOR_END, Q_LIST,
};
use dkrt_abi::provider::{name_hash, Query, Status};
use dkrt_sdk::keys::{NO, TRK, YES};
use dkrt_sdk::logk;
use dkrt_sdk::shortcuts::{action_kind, ACTION_LABEL_BYTES};
use dkrt_svc_shortcuts::query::{
    ACTION_ID, ACTION_KIND, ACTION_LABEL, ACTION_SCOPE, FLAGS, FLAG_BOUND, FLAG_CLASHED,
    FLAG_INACTIVE, FLAG_NO_ROOM, FLAG_SHADOWS, HOLD, KEEPER_ACTION, KEEPER_OWNER, LIST_KIND_ACTION,
    PRESS_COUNT, PRESS_FIRST,
};
use dkrt_test_support::{start_boxed, FakeCore, OwnerBox, ServiceCall};
use support::{act, core_with_table, unbound, Act, Modules, Owner};

const PAGE: &str = "the-page";

/// The service started over a core that lists these modules, its table read.
fn started(modules: &[(u8, &[Act])]) -> (FakeCore, OwnerBox<Owner>, Modules) {
    let mut core = core_with_table();
    core.device = dkrt_abi::profiles::ALL[0].id;
    let mut s = start_boxed::<Owner>(&core).unwrap();
    let mut m = Modules::default();
    for (owner, acts) in modules {
        m.load(&core, *owner, acts);
    }
    s.refresh(&core);
    (core, s, m)
}

fn list(
    s: &Owner,
    core: &FakeCore,
    kind: u16,
    cursor: u16,
    room: usize,
) -> Result<Vec<u8>, Status> {
    let mut reply = vec![0u8; room];
    let req = ListRequest { kind, cursor }.to_bytes();
    let n = Query::query(s, core, Q_LIST, &req, &mut reply)?;
    reply.truncate(n);
    Ok(reply)
}

/// What the tests read of one item.
#[derive(Debug, PartialEq, Eq)]
struct Row {
    label: String,
    consumer: u8,
    key: u32,
    scope: u32,
    hold: u16,
    press: (u16, u8),
    flags: u8,
    keeper: (u8, u32),
}

fn row(i: ListItem<'_>) -> Row {
    let b = i.body;
    let word = |at: usize| u32::from_be_bytes(b[at..at + 4].try_into().unwrap());
    let half = |at: usize| u16::from_be_bytes(b[at..at + 2].try_into().unwrap());
    assert_eq!(i.kind, LIST_KIND_ACTION);
    let label = &b[ACTION_LABEL..ACTION_LABEL + ACTION_LABEL_BYTES];
    let end = label.iter().position(|&c| c == 0).unwrap();
    assert_eq!(b[ACTION_KIND], u8::try_from(action_kind::TRIGGER).unwrap());
    assert_eq!(
        word(ACTION_ID),
        name_hash(std::str::from_utf8(&label[..end]).unwrap())
    );
    Row {
        label: String::from_utf8(label[..end].to_vec()).unwrap(),
        consumer: i.consumer,
        key: i.key,
        scope: word(ACTION_SCOPE),
        hold: half(HOLD),
        press: (half(PRESS_FIRST), b[PRESS_COUNT]),
        flags: b[FLAGS],
        keeper: (b[KEEPER_OWNER], word(KEEPER_ACTION)),
    }
}

fn rows(s: &Owner, core: &FakeCore) -> Vec<Row> {
    let reply = list(s, core, ANY_KIND, 0, 1024).unwrap();
    let items = ListItems::parse(&reply).unwrap();
    assert_eq!(items.next_cursor(), CURSOR_END);
    items.map(row).collect()
}

#[test]
fn every_action_is_listed_with_its_module_scope_and_full_keys_the_unbound_ones_too() {
    let _g = dkrt_test_support::contract::locked();
    let (core, s, _m) = started(&[
        (
            3,
            &[
                act("single", TRK, YES).also(TRK, NO),
                act("pads", YES, KEY_GROUP_BASE + 1).on_page(PAGE),
            ],
        ),
        (5, &[unbound("loose")]),
    ]);
    let group = dkrt_abi::platform::DeviceProfile::by_id(core.device)
        .unwrap()
        .key_group(KEY_GROUP_BASE + 1)
        .unwrap();
    let got = rows(&s, &core);
    let keys = |a: u32, b: u32| a << 8 | b;
    assert_eq!(
        got,
        [
            Row {
                label: "single".into(),
                consumer: 3,
                key: keys(TRK, YES),
                scope: 0,
                hold: TRK as u16,
                press: (YES as u16, 1),
                flags: FLAG_BOUND,
                keeper: (0, 0)
            },
            Row {
                label: "pads".into(),
                consumer: 3,
                key: keys(YES, u32::from(group.first)),
                scope: name_hash(PAGE),
                hold: YES as u16,
                press: (u16::from(group.first), group.count),
                flags: FLAG_BOUND,
                keeper: (0, 0)
            },
            Row {
                label: "loose".into(),
                consumer: 5,
                key: 0,
                scope: 0,
                hold: 0,
                press: (0, 0),
                flags: 0,
                keeper: (0, 0)
            },
        ]
    );
}

#[test]
fn a_clash_names_the_binding_that_keeps_the_keys_and_is_not_inactive() {
    let _g = dkrt_test_support::contract::locked();
    let (core, mut s, mut m) = started(&[
        (3, &[act("first", TRK, YES)]),
        (5, &[act("second", TRK, YES)]),
    ]);
    let got = rows(&s, &core);
    assert_eq!(got[0].flags, FLAG_BOUND);
    assert_eq!(got[1].flags, FLAG_BOUND | FLAG_CLASHED);
    assert_eq!(got[1].keeper, (3, name_hash("first")));
    // the keeper leaves: the second action is live and names no keeper
    m.unload(&core, 3);
    s.refresh(&core);
    let after = rows(&s, &core);
    assert_eq!(after.len(), 1, "the module that unloaded left the list");
    assert_eq!((after[0].flags, after[0].keeper), (FLAG_BOUND, (0, 0)));
}

#[test]
fn a_key_the_device_lacks_is_inactive_and_not_clashed() {
    let _g = dkrt_test_support::contract::locked();
    let (core, s, _m) = started(&[(3, &[act("lacking", TRK, KEY_GROUP_BASE + 40)])]);
    let got = rows(&s, &core);
    assert_eq!(got[0].flags, FLAG_BOUND | FLAG_INACTIVE);
    assert_eq!(got[0].keeper, (0, 0));
}

#[test]
fn a_page_binding_that_takes_a_global_binding_s_keys_is_marked() {
    let _g = dkrt_test_support::contract::locked();
    let (core, s, _m) = started(&[
        (3, &[act("global", TRK, YES)]),
        (
            5,
            &[
                act("page", TRK, YES).on_page(PAGE),
                act("alone", TRK, NO).on_page(PAGE),
            ],
        ),
    ]);
    let flags: Vec<u8> = rows(&s, &core).iter().map(|r| r.flags).collect();
    assert_eq!(flags, [FLAG_BOUND, FLAG_BOUND | FLAG_SHADOWS, FLAG_BOUND]);
}

#[test]
fn a_kind_that_is_unknown_or_was_removed_is_refused_loudly_not_listed_empty() {
    let _g = dkrt_test_support::contract::locked();
    let (core, s, _m) = started(&[(3, &[unbound("a")])]);
    // the binding kind of runtime 0.20.1 is gone: its reader must hear that, not read an empty list
    assert_eq!(list(&s, &core, 1, 0, 512), Err(dkrt_sdk::E_CONTRACT));
    assert_eq!(
        list(&s, &core, LIST_KIND_ACTION + 1, 0, 512),
        Err(dkrt_sdk::E_CONTRACT)
    );
    assert!(list(&s, &core, ANY_KIND, 0, 512).is_ok());
    assert!(list(&s, &core, LIST_KIND_ACTION, 0, 512).is_ok());
}

#[test]
fn an_operation_of_another_number_is_refused() {
    let _g = dkrt_test_support::contract::locked();
    let (core, s, _m) = started(&[]);
    let mut reply = [0u8; 16];
    assert_eq!(
        Query::query(&*s, &core, 0x1ff, &[0; 4], &mut reply),
        Err(dkrt_sdk::E_NOT_FOUND)
    );
}

/// A module loaded after the user's bindings can declare more than the table has room for: the action past it keeps its keys and is flagged, never dropped from the list unsaid.
#[test]
fn an_action_whose_binding_is_past_the_table_is_flagged_with_its_keys() {
    let _g = dkrt_test_support::contract::locked();
    let mut full = act("many", TRK, 1);
    for press in 2..=dkrt_sdk::limits::SHORTCUT_BINDINGS as u32 {
        full = full.also(TRK, press);
    }
    let (core, s, _m) = started(&[(3, &[full]), (5, &[act("late", TRK, NO)])]);
    let late = rows(&s, &core).pop().unwrap();
    assert_eq!(late.flags, FLAG_BOUND | FLAG_NO_ROOM);
    assert_eq!((late.hold, late.press), (TRK as u16, (NO as u16, 1)));
}

/// The user's keys alone can be more than the table holds (the values of a module that comes back, or this project's beside every project's): the same mark and log as for a default.
#[test]
fn a_user_binding_past_the_table_is_flagged_and_logged_as_a_default_is() {
    let _g = dkrt_test_support::contract::locked();
    let (core, mut s, _m) = started(&[(3, &[unbound("many")]), (5, &[unbound("late")])]);
    let row = |owner, name, press: u32| {
        (
            SourceKind::KEY.0,
            BindingRow {
                source: [0, TRK as u8, 0, press as u8],
                target: support::target(owner, name),
                owner: support::owner(owner),
                layer: layer::ALL_PROJECTS,
            },
        )
    };
    let mut saved: Vec<_> = (1..=dkrt_sdk::limits::SHORTCUT_BINDINGS as u32)
        .map(|press| row(3, "many", press))
        .collect();
    saved.push(row(5, "late", NO));
    core.set_bindings(100, &saved, None);
    s.refresh(&core);
    let late = rows(&s, &core).pop().unwrap();
    assert_eq!(late.flags, FLAG_BOUND | FLAG_NO_ROOM);
    let logged = core.calls().iter().any(|c| {
        matches!(c, ServiceCall::Log { kind, args, .. } if *kind == logk::SHORTCUT_NO_ROOM && args[0] == 5)
    });
    assert!(logged);
}
