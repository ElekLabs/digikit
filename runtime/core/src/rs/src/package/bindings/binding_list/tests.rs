use super::*;
use crate::package::bindings::fixture::*;
use dkrt_test_support::FakeCore;

const NONE: BindingRow = BindingRow::EMPTY;

fn directory() -> Directory {
    let core = FakeCore::new();
    let mut d = Directory::new();
    for (rec, id, actions, bindings) in [
        (
            0usize,
            &b"mod/one"[..],
            vec![action("open", "Open"), action("solo", "Solo")],
            vec![key("open", 16, 22), cc("solo", 20), key("solo", 17, 23)],
        ),
        (
            1,
            b"mod/two",
            vec![action("bake", "Bake")],
            vec![cc("bake", 21)],
        ),
    ] {
        core.load_module(rec as u8 + 1, id);
        let image = lay_out(&core, 0x10000 * (rec as u32 + 1), &actions, &bindings);
        d.hold(rec, image.parse(&core, id).unwrap()).unwrap();
        d.publish(rec);
    }
    d
}

#[test]
fn the_rows_of_a_kind_come_in_load_order_with_their_owner_target_and_module_layer() {
    let d = directory();
    let list = BindingList::over(&d);
    let mut out = [NONE; 8];
    assert_eq!(list.rows(SourceKind::KEY, 0, &mut out), 2);
    assert_eq!(out[0].source, [0, 16, 0, 22]);
    assert_eq!(out[0].target, target(b"mod/one", "open"));
    assert_eq!(
        (out[0].owner.id(), out[0].layer),
        (1, layer::MODULE_DEFAULT)
    );
    assert_eq!(out[1].source, [0, 17, 0, 23]);
    assert_eq!(list.rows(SourceKind::CC, 0, &mut out), 2);
    assert_eq!(
        (out[0].target, out[0].owner.id()),
        (target(b"mod/one", "solo"), 1)
    );
    assert_eq!(
        (out[1].target, out[1].owner.id()),
        (target(b"mod/two", "bake"), 2)
    );
}

#[test]
fn from_and_a_short_buffer_page_through_the_rows() {
    let d = directory();
    let list = BindingList::over(&d);
    let mut one = [NONE; 1];
    assert_eq!(list.rows(SourceKind::CC, 0, &mut one), 1);
    assert_eq!(one[0].target, target(b"mod/one", "solo"));
    assert_eq!(list.rows(SourceKind::CC, 1, &mut one), 1);
    assert_eq!(one[0].target, target(b"mod/two", "bake"));
    assert_eq!(list.rows(SourceKind::CC, 2, &mut one), 0);
    assert_eq!(list.rows(SourceKind::CC, 0, &mut []), 0);
}

#[test]
fn a_kind_nobody_declared_has_no_rows_and_a_withdrawn_module_has_none_left() {
    let mut d = directory();
    let mut out = [NONE; 8];
    assert_eq!(BindingList::over(&d).rows(SourceKind::NRPN, 0, &mut out), 0);
    d.withdraw(0);
    let list = BindingList::over(&d);
    assert_eq!(list.rows(SourceKind::KEY, 0, &mut out), 0);
    assert_eq!(list.rows(SourceKind::CC, 0, &mut out), 1);
}
