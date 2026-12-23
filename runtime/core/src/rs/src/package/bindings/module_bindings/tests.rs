use super::*;
use crate::package::bindings::fixture::*;
use crate::package::bindings::reason::{Reason, Refusal, Table};
use dkheader::name_hash;
use dkrt_abi::binding::SourceKind;
use dkrt_test_support::FakeCore;

const BASE: u32 = 0x7000;

fn good() -> (FakeCore, Image) {
    let core = FakeCore::new();
    let image = lay_out(
        &core,
        BASE,
        &[
            Act {
                scope: Some("page"),
                ..action("show", "Show page")
            },
            action("hint", "Hint"),
        ],
        &[key("show", 16, 22), cc("hint", 20)],
    );
    (core, image)
}

fn refused(core: &FakeCore, image: &Image) -> Refusal {
    image
        .parse(core, b"mod/x")
        .expect_err("the tables are refused")
}

#[test]
fn a_good_table_is_read_whole_with_its_ids_labels_scopes_callbacks_and_sources() {
    let (core, image) = good();
    let m = image.parse(&core, b"mod/x").unwrap();
    assert_eq!(m.module(), ModuleId(dkheader::name_hash_bytes(b"mod/x")));
    let a = m.actions();
    assert_eq!(a.len(), 2);
    assert_eq!(a[0].item, ItemId(name_hash("show")));
    assert_eq!(&a[0].label[..9], b"Show page");
    assert_eq!(a[0].label[9], 0);
    assert_eq!(a[0].scope, name_hash("page"));
    assert_eq!((a[0].on, a[0].off, a[0].arg), (BASE + ON, BASE + OFF, 0x55));
    assert_eq!(a[1].scope, 0);
    let d = m.defaults();
    assert_eq!(d.len(), 2);
    assert_eq!(d[0].target, ItemId(name_hash("show")));
    assert_eq!(
        (d[0].source.kind(), d[0].source.code()),
        (SourceKind::KEY, [0, 16, 0, 22])
    );
    assert_eq!(
        (d[1].source.kind(), d[1].source.code()),
        (SourceKind::CC, [0, 20, 0, 0])
    );
}

#[test]
fn a_module_with_no_table_or_an_empty_one_gives_an_empty_value() {
    let core = FakeCore::new();
    let none = lay_out(&core, BASE, &[], &[]);
    assert!(none.parse(&core, b"m").unwrap().is_empty());
    // a count of 0 with its export
    let (core, image) = good();
    put32(&core, BASE + COUNTS, 0);
    put32(&core, BASE + COUNTS + 8, 0);
    assert!(image.parse(&core, b"m").unwrap().is_empty());
}

#[test]
fn a_table_without_its_count_or_not_whole_inside_the_image_is_refused() {
    let (core, image) = good();
    let whole = |table| Refusal::of(table, None, Reason::NotWhole);
    let r = ModuleBindings::parse(
        &core,
        ModuleId(1),
        image.range(),
        &image.without_export("dk_module_actions_count"),
    );
    assert_eq!(r, Err(whole(Table::Actions)));
    // the first entry of the bindings table lies in the last four bytes of the image: its entries run past the end
    put32(&core, BASE + COUNTS + 8, 2);
    put32(&core, BASE + SIZE - 4, 16);
    let mut exports = image.without_export("dk_module_bindings");
    exports.extend(
        [
            name_hash("dk_module_bindings").to_be_bytes(),
            (SIZE - 4).to_be_bytes(),
        ]
        .concat(),
    );
    let r = ModuleBindings::parse(&core, ModuleId(1), image.range(), &exports);
    assert_eq!(r, Err(whole(Table::Bindings)));
}

#[test]
fn a_count_over_the_limit_and_a_stride_under_the_least_are_refused() {
    let (core, image) = good();
    put32(
        &core,
        BASE + COUNTS,
        dkrt_sdk::shortcuts::MODULE_ACTIONS + 1,
    );
    assert_eq!(
        refused(&core, &image),
        Refusal::of(Table::Actions, None, Reason::OverLimit)
    );
    put32(&core, BASE + COUNTS, 2);
    put32(&core, image.action_field(0, 0), 28);
    assert_eq!(
        refused(&core, &image),
        Refusal::of(Table::Actions, None, Reason::BadStride)
    );
}

#[test]
fn a_string_or_callback_outside_the_image_is_refused_naming_its_entry() {
    let outside = |entry| Refusal::of(Table::Actions, Some(entry), Reason::OutsideImage);
    for (field, value, entry) in [
        (4, 0u32, 1u32),         // the id: a null pointer
        (4, BASE + SIZE + 8, 1), // the id: beyond the image
        (8, BASE + SIZE - 1, 1), // the label: no end before the image ends
        (24, BASE + 0x203, 0),   // `on`: an odd address
        (24, 0x10, 0),           // `on`: before the image
        (28, BASE + SIZE, 0),    // `off`: at the end of it
    ] {
        let (core, image) = good();
        // the last byte of the image is no terminator, so a string that starts there has no end inside it
        put(&core, BASE + SIZE - 1, b"x");
        put32(&core, image.action_field(entry, field), value);
        assert_eq!(refused(&core, &image), outside(entry), "field {field}");
    }
}

#[test]
fn an_action_that_is_not_a_trigger_or_has_a_reserved_field_set_is_refused() {
    let (core, image) = good();
    put32(&core, image.action_field(1, 12), 2);
    assert_eq!(
        refused(&core, &image),
        Refusal::of(Table::Actions, Some(1), Reason::NotTrigger)
    );
    for field in [16, 20, 32] {
        let (core, image) = good();
        put32(&core, image.action_field(0, field), 1);
        assert_eq!(
            refused(&core, &image),
            Refusal::of(Table::Actions, Some(0), Reason::ReservedSet),
            "field {field}"
        );
    }
}

#[test]
fn an_id_given_twice_a_trigger_without_on_and_a_binding_of_no_action_are_refused() {
    let (core, image) = good();
    put32(
        &core,
        image.action_field(1, 4),
        core_word(&core, image.action_field(0, 4)),
    );
    assert_eq!(
        refused(&core, &image),
        Refusal::of(Table::Actions, Some(1), Reason::BadId)
    );
    let (core, image) = good();
    put32(&core, image.action_field(0, 24), 0);
    assert_eq!(
        refused(&core, &image),
        Refusal::of(Table::Actions, Some(0), Reason::BadId)
    );
    let (core, image) = good();
    put32(
        &core,
        image.binding_field(1, 4),
        core_word(&core, image.action_field(0, 8)),
    );
    assert_eq!(
        refused(&core, &image),
        Refusal::of(Table::Bindings, Some(1), Reason::BadId)
    );
}

fn core_word(core: &FakeCore, at: u32) -> u32 {
    use dkrt_abi::mem::FwMem;
    // SAFETY: a read of the fake memory.
    unsafe { core.rd(at) }
}

#[test]
fn a_source_of_a_kind_this_runtime_does_not_know_is_refused_not_half_read() {
    for kind in [0u8, 5, 0xff] {
        let (core, image) = good();
        put(&core, image.binding_field(1, 8), &[kind]);
        assert_eq!(
            refused(&core, &image),
            Refusal::of(Table::Bindings, Some(1), Reason::UnknownSource),
            "kind {kind}"
        );
    }
}
