//! `Q_LIST` of the shortcuts service: every action with the keys it has, what is wrong with them, and the module that declares it.
mod support;

use dkrt_abi::provider::query_list::{
    ListItem, ListItems, ListRequest, ANY_KIND, CURSOR_END, Q_LIST,
};
use dkrt_abi::provider::{name_hash, Query, Status};
use dkrt_sdk::keys::{NO, TRK, YES};
use dkrt_sdk::shortcuts::action_kind;
use dkrt_svc_shortcuts::actions::Action;
use dkrt_svc_shortcuts::bindings::{Binding, LABEL_BYTES};
use dkrt_svc_shortcuts::key_pair::KeyPair;
use dkrt_svc_shortcuts::key_range::KeyRange;
use dkrt_svc_shortcuts::query::{
    ACTION_ID, ACTION_KIND, ACTION_LABEL, ACTION_SCOPE, FLAGS, FLAG_BOUND, FLAG_CLASHED,
    FLAG_INACTIVE, FLAG_SHADOWS, HOLD, KEEPER_ACTION, KEEPER_OWNER, LIST_KIND_ACTION, PRESS_COUNT,
    PRESS_FIRST,
};
use dkrt_test_support::start_boxed;
use support::{core_with_table, Owner};

const PAGE: u32 = 0x77;

/// The action `name` of module `owner` for the page `scope` (0: global).
fn declare(s: &mut Owner, owner: u8, name: &str, scope: u32) {
    s.actions_mut()
        .register(
            Action::of(
                owner,
                name_hash(name),
                name.as_bytes(),
                u32::from(action_kind::TRIGGER),
                (0, 0),
                None,
                None,
            )
            .scoped(scope),
        )
        .unwrap();
}

/// Bind the action `name` of `owner` (declared with `scope`) to hold `keys[0]` and press `keys[1]` and the next `count - 1` keys; `inactive` for a key the device lacks.
fn bind(s: &mut Owner, owner: u8, name: &str, scope: u32, keys: [u32; 2], count: u8) -> Binding {
    let mut b = Binding::free();
    b.owner = owner;
    b.keys = KeyPair::new(keys[0] as u8, KeyRange::new(keys[1] as u8, count));
    b.action = name_hash(name);
    b.scope = scope;
    b.label[..name.len()].copy_from_slice(name.as_bytes());
    s.bindings_mut().bind(b);
    b
}

fn list(s: &Owner, kind: u16, cursor: u16, room: usize) -> Result<Vec<u8>, Status> {
    let core = core_with_table();
    let mut reply = vec![0u8; room];
    let req = ListRequest { kind, cursor }.to_bytes();
    let n = Query::query(s, &core, Q_LIST, &req, &mut reply)?;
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
    let label = &b[ACTION_LABEL..ACTION_LABEL + LABEL_BYTES];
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

fn rows(s: &Owner) -> Vec<Row> {
    let reply = list(s, ANY_KIND, 0, 1024).unwrap();
    let items = ListItems::parse(&reply).unwrap();
    assert_eq!(items.next_cursor(), CURSOR_END);
    items.map(row).collect()
}

#[test]
fn every_action_is_listed_with_its_module_scope_and_full_keys_the_unbound_ones_too() {
    let _g = dkrt_test_support::contract::locked();
    let core = core_with_table();
    let mut s = start_boxed::<Owner>(&core).unwrap();
    declare(&mut s, 3, "single", 0);
    bind(&mut s, 3, "single", 0, [TRK, YES], 1);
    declare(&mut s, 3, "pads", PAGE);
    bind(&mut s, 3, "pads", PAGE, [YES, 20], 16);
    declare(&mut s, 5, "loose", 0);
    let got = rows(&s);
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
                key: keys(YES, 20),
                scope: PAGE,
                hold: YES as u16,
                press: (20, 16),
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
    let core = core_with_table();
    let mut s = start_boxed::<Owner>(&core).unwrap();
    declare(&mut s, 3, "first", 0);
    bind(&mut s, 3, "first", 0, [TRK, YES], 1);
    declare(&mut s, 5, "second", 0);
    bind(&mut s, 5, "second", 0, [TRK, YES], 1);
    let got = rows(&s);
    assert_eq!(got[0].flags, FLAG_BOUND);
    assert_eq!(got[1].flags, FLAG_BOUND | FLAG_CLASHED);
    assert_eq!(got[1].keeper, (3, name_hash("first")));
    // the keeper leaves: the second action is live and names no keeper
    s.bindings_mut().unbind(3);
    s.actions_mut().remove(3);
    let after = rows(&s);
    assert_eq!((after[0].flags, after[0].keeper), (FLAG_BOUND, (0, 0)));
}

#[test]
fn a_key_the_device_lacks_is_inactive_and_not_clashed() {
    let _g = dkrt_test_support::contract::locked();
    let core = core_with_table();
    let mut s = start_boxed::<Owner>(&core).unwrap();
    declare(&mut s, 3, "first", 0);
    let mut b = bind(&mut s, 3, "first", 0, [TRK, YES], 1);
    s.bindings_mut().unbind(3);
    declare(&mut s, 3, "again", 0);
    b.action = name_hash("again");
    b.inactive = true;
    s.bindings_mut().bind(b);
    let got = rows(&s);
    let again = got.iter().find(|r| r.label == "again").unwrap();
    assert_eq!(again.flags, FLAG_BOUND | FLAG_INACTIVE);
    assert_eq!(again.keeper, (0, 0));
}

#[test]
fn a_page_binding_that_takes_a_global_binding_s_keys_is_marked() {
    let _g = dkrt_test_support::contract::locked();
    let core = core_with_table();
    let mut s = start_boxed::<Owner>(&core).unwrap();
    declare(&mut s, 3, "global", 0);
    bind(&mut s, 3, "global", 0, [TRK, YES], 1);
    declare(&mut s, 5, "page", PAGE);
    bind(&mut s, 5, "page", PAGE, [TRK, YES], 1);
    declare(&mut s, 5, "alone", PAGE);
    bind(&mut s, 5, "alone", PAGE, [TRK, NO], 1);
    let flags: Vec<u8> = rows(&s).iter().map(|r| r.flags).collect();
    assert_eq!(flags, [FLAG_BOUND, FLAG_BOUND | FLAG_SHADOWS, FLAG_BOUND]);
}

#[test]
fn a_module_that_unloads_leaves_the_list() {
    let _g = dkrt_test_support::contract::locked();
    let core = core_with_table();
    let mut s = start_boxed::<Owner>(&core).unwrap();
    declare(&mut s, 3, "a", 0);
    declare(&mut s, 5, "b", 0);
    s.actions_mut().remove(3);
    let consumers: Vec<u8> = rows(&s).iter().map(|r| r.consumer).collect();
    assert_eq!(consumers, [5]);
}

#[test]
fn a_kind_that_is_unknown_or_was_removed_is_refused_loudly_not_listed_empty() {
    let _g = dkrt_test_support::contract::locked();
    let core = core_with_table();
    let mut s = start_boxed::<Owner>(&core).unwrap();
    declare(&mut s, 3, "a", 0);
    // the binding kind of runtime 0.20.1 is gone: its reader must hear that, not read an empty list
    assert_eq!(list(&s, 1, 0, 512), Err(dkrt_sdk::E_CONTRACT));
    assert_eq!(
        list(&s, LIST_KIND_ACTION + 1, 0, 512),
        Err(dkrt_sdk::E_CONTRACT)
    );
    assert!(list(&s, ANY_KIND, 0, 512).is_ok());
    assert!(list(&s, LIST_KIND_ACTION, 0, 512).is_ok());
}

#[test]
fn an_operation_of_another_number_is_refused() {
    let _g = dkrt_test_support::contract::locked();
    let core = core_with_table();
    let s = start_boxed::<Owner>(&core).unwrap();
    let mut reply = [0u8; 16];
    assert_eq!(
        Query::query(&*s, &core, 0x1ff, &[0; 4], &mut reply),
        Err(dkrt_sdk::E_NOT_FOUND)
    );
}
