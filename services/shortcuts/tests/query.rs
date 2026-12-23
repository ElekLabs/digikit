//! `Q_LIST` of the shortcuts service: every binding with the module that registered it.
mod support;

use dkrt_abi::provider::query_list::{ListItems, ListRequest, ANY_KIND, CURSOR_END, Q_LIST};
use dkrt_abi::provider::{Query, Status};
use dkrt_sdk::keys::{NO, TRK, YES};
use dkrt_svc_shortcuts::bindings::{Binding, LABEL_BYTES};
use dkrt_svc_shortcuts::key_pair::KeyPair;
use dkrt_svc_shortcuts::key_range::KeyRange;
use dkrt_svc_shortcuts::query::{FLAG_PAGE, FLAG_SHADOWS, LIST_KIND_BINDING};
use dkrt_test_support::start_boxed;
use support::{core_with_table, Owner};

fn binding(owner: u8, keys: [u32; 2], action: u32, label: &[u8]) -> Binding {
    let mut b = Binding::free();
    b.owner = owner;
    b.keys = KeyPair::new(keys[0] as u8, KeyRange::single(keys[1] as u8));
    b.action = action;
    b.label[..label.len()].copy_from_slice(label);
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

#[test]
fn the_list_has_each_binding_with_its_keys_the_module_that_registered_it_and_its_text() {
    let _g = dkrt_test_support::contract::locked();
    let core = core_with_table();
    let mut s = start_boxed::<Owner>(&core).unwrap();
    s.bindings_mut()
        .bind(binding(3, [TRK, YES], 0x11, b"TRACK NAME HINT"));
    // another owner, the same keys: listed, disabled
    s.bindings_mut()
        .bind(binding(5, [TRK, YES], 0x12, b"ANOTHER"));
    s.bindings_mut().bind(binding(5, [TRK, NO], 0x13, b"OTHER"));
    let reply = list(&s, ANY_KIND, 0, 512).unwrap();
    let items = ListItems::parse(&reply).unwrap();
    assert_eq!(items.next_cursor(), CURSOR_END);
    let got: Vec<_> = items
        .map(|i| {
            let action = u32::from_be_bytes(i.body[..4].try_into().unwrap());
            let label = &i.body[4..4 + LABEL_BYTES];
            let end = |b: &[u8]| b.iter().position(|&c| c == 0).unwrap();
            (
                i.key,
                i.kind,
                i.consumer,
                action,
                String::from_utf8(label[..end(label)].to_vec()).unwrap(),
                i.body[4 + LABEL_BYTES],
            )
        })
        .collect();
    let keys = |a: u32, b: u32| a << 8 | b;
    assert_eq!(
        got,
        [
            (
                keys(TRK, YES),
                LIST_KIND_BINDING,
                3,
                0x11,
                "TRACK NAME HINT".into(),
                0
            ),
            (
                keys(TRK, YES),
                LIST_KIND_BINDING,
                5,
                0x12,
                "ANOTHER".into(),
                1
            ),
            (keys(TRK, NO), LIST_KIND_BINDING, 5, 0x13, "OTHER".into(), 0),
        ]
    );
}

#[test]
fn a_module_that_unloads_leaves_the_list_and_another_kind_lists_nothing() {
    let _g = dkrt_test_support::contract::locked();
    let core = core_with_table();
    let mut s = start_boxed::<Owner>(&core).unwrap();
    s.bindings_mut().bind(binding(3, [TRK, YES], 1, b"A"));
    s.bindings_mut().bind(binding(5, [TRK, NO], 2, b"B"));
    s.bindings_mut().unbind(3);
    let reply = list(&s, LIST_KIND_BINDING, 0, 512).unwrap();
    let consumers: Vec<u8> = ListItems::parse(&reply)
        .unwrap()
        .map(|i| i.consumer)
        .collect();
    assert_eq!(consumers, [5]);
    let none = list(&s, LIST_KIND_BINDING + 1, 0, 512).unwrap();
    assert_eq!(ListItems::parse(&none).unwrap().count(), 0);
}

#[test]
fn an_operation_of_another_number_is_refused() {
    let _g = dkrt_test_support::contract::locked();
    let core = core_with_table();
    let s = start_boxed::<Owner>(&core).unwrap();
    let mut reply = [0u8; 16];
    assert_eq!(
        Query::query(&*s, &core, 0x100, &[0; 4], &mut reply),
        Err(dkrt_sdk::E_NOT_FOUND)
    );
}

#[test]
fn a_binding_for_a_page_is_marked_and_so_is_one_that_takes_the_keys_of_a_global_binding() {
    let _g = dkrt_test_support::contract::locked();
    let core = core_with_table();
    let mut s = start_boxed::<Owner>(&core).unwrap();
    s.bindings_mut()
        .bind(binding(3, [TRK, YES], 0x11, b"GLOBAL"));
    // a page of another module on the same keys: both are enabled, the page's wins while its page is on top
    let mut page = binding(5, [TRK, YES], 0x12, b"PAGE");
    page.scope = 0x77;
    s.bindings_mut().bind(page);
    // a page binding on keys no global binding has
    let mut alone = binding(5, [TRK, NO], 0x13, b"ALONE");
    alone.scope = 0x77;
    s.bindings_mut().bind(alone);
    let reply = list(&s, ANY_KIND, 0, 512).unwrap();
    let flags: Vec<u8> = ListItems::parse(&reply)
        .unwrap()
        .map(|i| i.body[4 + LABEL_BYTES + 3])
        .collect();
    assert_eq!(flags, [0, FLAG_PAGE | FLAG_SHADOWS, FLAG_PAGE]);
}
