//! `Q_LIST` of the shortcuts service: every binding with the module that registered it.
mod support;

use dkrt_abi::provider::query_list::{ListItems, ListRequest, ANY_KIND, CURSOR_END, Q_LIST};
use dkrt_abi::provider::{Query, Status};
use dkrt_sdk::keys::{NO, TRK, YES};
use dkrt_sdk::records::KIND_SHORTCUT;
use dkrt_svc_shortcuts::bindings::{Binding, ID_BYTES, LABEL_BYTES};
use dkrt_test_support::start_boxed;
use support::{core_with_table, Owner};

fn binding(owner: u8, keys: [u32; 2], id: &[u8], label: &[u8]) -> Binding {
    let mut b = Binding::free();
    b.owner = owner;
    b.keys = [keys[0] as u8, keys[1] as u8];
    b.id[..id.len()].copy_from_slice(id);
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
    let core = core_with_table();
    let mut s = start_boxed::<Owner>(&core).unwrap();
    s.table_mut()
        .add(binding(3, [TRK, YES], b"hint", b"TRACK NAME HINT"));
    // another owner, the same keys: listed, disabled
    s.table_mut()
        .add(binding(5, [TRK, YES], b"hint2", b"ANOTHER"));
    s.table_mut().add(binding(5, [TRK, NO], b"other", b"OTHER"));
    let reply = list(&s, ANY_KIND, 0, 512).unwrap();
    let items = ListItems::parse(&reply).unwrap();
    assert_eq!(items.next_cursor(), CURSOR_END);
    let got: Vec<_> = items
        .map(|i| {
            let id = &i.body[..ID_BYTES];
            let label = &i.body[ID_BYTES..ID_BYTES + LABEL_BYTES];
            let end = |b: &[u8]| b.iter().position(|&c| c == 0).unwrap();
            (
                i.key,
                i.kind,
                i.consumer,
                String::from_utf8(id[..end(id)].to_vec()).unwrap(),
                String::from_utf8(label[..end(label)].to_vec()).unwrap(),
                i.body[ID_BYTES + LABEL_BYTES],
            )
        })
        .collect();
    let keys = |a: u32, b: u32| a << 8 | b;
    assert_eq!(
        got,
        [
            (
                keys(TRK, YES),
                KIND_SHORTCUT as u16,
                3,
                "hint".into(),
                "TRACK NAME HINT".into(),
                0
            ),
            (
                keys(TRK, YES),
                KIND_SHORTCUT as u16,
                5,
                "hint2".into(),
                "ANOTHER".into(),
                1
            ),
            (
                keys(TRK, NO),
                KIND_SHORTCUT as u16,
                5,
                "other".into(),
                "OTHER".into(),
                0
            ),
        ]
    );
}

#[test]
fn a_module_that_unloads_leaves_the_list_and_another_kind_lists_nothing() {
    let core = core_with_table();
    let mut s = start_boxed::<Owner>(&core).unwrap();
    s.table_mut().add(binding(3, [TRK, YES], b"a", b"A"));
    s.table_mut().add(binding(5, [TRK, NO], b"b", b"B"));
    s.table_mut().remove(3);
    let reply = list(&s, KIND_SHORTCUT as u16, 0, 512).unwrap();
    let consumers: Vec<u8> = ListItems::parse(&reply)
        .unwrap()
        .map(|i| i.consumer)
        .collect();
    assert_eq!(consumers, [5]);
    let none = list(&s, KIND_SHORTCUT as u16 + 1, 0, 512).unwrap();
    assert_eq!(ListItems::parse(&none).unwrap().count(), 0);
}

#[test]
fn an_operation_of_another_number_is_refused() {
    let core = core_with_table();
    let s = start_boxed::<Owner>(&core).unwrap();
    let mut reply = [0u8; 16];
    assert_eq!(
        Query::query(&*s, &core, 0x100, &[0; 4], &mut reply),
        Err(dkrt_sdk::E_NOT_FOUND)
    );
}
