use super::*;
use crate::package::bindings::fixture::*;
use crate::package::bindings::reason::{Reason, Refusal, Table};
use dkheader::name_hash;
use dkrt_abi::binding::SourceKind;

const BASE: u32 = 0x7000;

fn good() -> Image {
    lay_out(
        BASE,
        &[
            Act {
                scope: Some("page"),
                ..action("show", "Show page")
            },
            action("hint", "Hint"),
        ],
        &[key("show", 16, 22), cc("hint", 20)],
    )
}

fn refused(image: &Image) -> Refusal {
    image.parse(b"mod/x").expect_err("the tables are refused")
}

#[test]
fn a_good_table_is_read_whole_with_its_ids_labels_scopes_callbacks_and_sources() {
    let image = good();
    let m = image.parse(b"mod/x").unwrap();
    assert_eq!(m.module(), ModuleId(dkheader::name_hash_bytes(b"mod/x")));
    let a: Vec<_> = m.actions().collect();
    assert_eq!(a.len(), 2);
    assert_eq!(a[0].item, ItemId(name_hash("show")));
    assert_eq!(&a[0].label[..9], b"Show page");
    assert_eq!(a[0].label[9], 0);
    assert_eq!(a[0].scope, name_hash("page"));
    assert_eq!((a[0].on, a[0].off, a[0].arg), (BASE + ON, BASE + OFF, 0x55));
    assert_eq!(a[1].scope, 0);
    let d: Vec<_> = m.defaults().collect();
    assert_eq!(d.len(), 2);
    assert_eq!(d[0].target(), ItemId(name_hash("show")));
    assert_eq!(
        (d[0].source().kind(), d[0].source().code()),
        (SourceKind::KEY, [0, 16, 0, 22])
    );
    assert_eq!(
        (d[1].source().kind(), d[1].source().code()),
        (SourceKind::CC, [0, 20, 0, 0])
    );
}

#[test]
fn a_field_an_older_shorter_entry_does_not_have_reads_0() {
    let act = Act {
        scope: Some("page"),
        ..action("show", "Show page")
    };
    let mut image = lay_out(BASE, &[act], &[]);
    // an entry built before `scope`: the word after it is still in the image and is no part of the entry
    image.put32(
        image.action_field(0, 0),
        dkrt_sdk::shortcuts::ACTION_DEF_BYTES_V1,
    );
    let m = image.parse(b"m").unwrap();
    let a: Vec<_> = m.actions().collect();
    assert_eq!((a[0].scope, a[0].arg), (0, 0x55));
}

#[test]
fn a_module_with_no_table_or_an_empty_one_gives_an_empty_value() {
    assert!(lay_out(BASE, &[], &[]).parse(b"m").unwrap().is_empty());
    // a count of 0 with its export
    let mut image = good();
    image.put32(BASE + COUNTS, 0);
    image.put32(BASE + COUNTS + 8, 0);
    assert!(image.parse(b"m").unwrap().is_empty());
}

#[test]
fn a_table_without_its_count_or_not_whole_inside_the_image_is_refused() {
    let mut image = good();
    let whole = |table| Refusal::of(table, None, Reason::NotWhole);
    let no_count = image.without_export("dk_module_actions_count");
    let r = image.parse_with(b"m", &no_count);
    assert_eq!(r, Err(whole(Table::Actions)));
    // the first entry of the bindings table lies in the last four bytes of the image: its entries run past the end
    image.put32(BASE + COUNTS + 8, 2);
    image.put32(BASE + SIZE - 4, 16);
    let mut exports = image.without_export("dk_module_bindings");
    exports.extend(
        [
            name_hash("dk_module_bindings").to_be_bytes(),
            (SIZE - 4).to_be_bytes(),
        ]
        .concat(),
    );
    let r = image.parse_with(b"m", &exports);
    assert_eq!(r, Err(whole(Table::Bindings)));
}

#[test]
fn a_count_over_the_limit_and_a_stride_under_the_least_are_refused() {
    let mut image = good();
    image.put32(BASE + COUNTS, dkrt_sdk::shortcuts::MODULE_ACTIONS + 1);
    assert_eq!(
        refused(&image),
        Refusal::of(Table::Actions, None, Reason::OverLimit)
    );
    image.put32(BASE + COUNTS, 2);
    image.put32(image.action_field(0, 0), 28);
    assert_eq!(
        refused(&image),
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
        let mut image = good();
        // the last byte of the image is no terminator, so a string that starts there has no end inside it
        image.put(BASE + SIZE - 1, b"x");
        image.put32(image.action_field(entry, field), value);
        assert_eq!(refused(&image), outside(entry), "field {field}");
    }
}

#[test]
fn an_action_that_is_not_a_trigger_or_has_a_reserved_field_set_is_refused() {
    let mut image = good();
    image.put32(image.action_field(1, 12), 2);
    assert_eq!(
        refused(&image),
        Refusal::of(Table::Actions, Some(1), Reason::NotTrigger)
    );
    for field in [16, 20, 32] {
        let mut image = good();
        image.put32(image.action_field(0, field), 1);
        assert_eq!(
            refused(&image),
            Refusal::of(Table::Actions, Some(0), Reason::ReservedSet),
            "field {field}"
        );
    }
}

#[test]
fn an_id_given_twice_a_trigger_without_on_and_a_binding_of_no_action_are_refused() {
    let mut image = good();
    image.put32(
        image.action_field(1, 4),
        image.word(image.action_field(0, 4)),
    );
    assert_eq!(
        refused(&image),
        Refusal::of(Table::Actions, Some(1), Reason::BadId)
    );
    let mut image = good();
    image.put32(image.action_field(0, 24), 0);
    assert_eq!(
        refused(&image),
        Refusal::of(Table::Actions, Some(0), Reason::BadId)
    );
    let mut image = good();
    // the target of the second binding is the label of an action: a string that is no action id
    image.put32(
        image.binding_field(1, 4),
        image.word(image.action_field(0, 8)),
    );
    assert_eq!(
        refused(&image),
        Refusal::of(Table::Bindings, Some(1), Reason::BadId)
    );
}

#[test]
fn a_source_of_a_kind_this_runtime_does_not_know_is_refused_not_half_read() {
    for kind in [0u8, 5, 0xff] {
        let mut image = good();
        image.put(image.binding_field(1, 8), &[kind]);
        assert_eq!(
            refused(&image),
            Refusal::of(Table::Bindings, Some(1), Reason::UnknownSource),
            "kind {kind}"
        );
    }
}

#[test]
fn a_binding_whose_keys_are_none_of_the_sdk_is_refused_not_cut() {
    for (hold, press) in [(16, 0x0110), (0x0110, 22), (16, 16), (16, 0)] {
        assert_eq!(
            refused(&lay_out(
                BASE,
                &[action("hint", "Hint")],
                &[key("hint", hold, press)]
            )),
            Refusal::of(Table::Bindings, Some(0), Reason::BadKeys),
            "{hold} {press}"
        );
    }
}

#[test]
fn a_module_built_with_the_old_key_table_is_refused_not_loaded_without_keys() {
    let image = good();
    let mut exports = image.without_export("dk_module_bindings");
    exports.extend(
        [
            name_hash("dk_module_key_bindings").to_be_bytes(),
            BINDINGS.to_be_bytes(),
        ]
        .concat(),
    );
    assert_eq!(
        image.parse_with(b"m", &exports),
        Err(Refusal::of(Table::Bindings, None, Reason::Replaced))
    );
}

#[test]
fn an_empty_page_id_and_a_name_or_label_past_its_limit_are_refused() {
    let scoped = |scope: &'static str| Act {
        scope: Some(scope),
        ..action("a", "A")
    };
    let bad = |act: Act, reason| {
        let r = refused(&lay_out(BASE, &[act], &[]));
        assert_eq!(r, Refusal::of(Table::Actions, Some(0), reason));
    };
    bad(scoped(""), Reason::EmptyPage);
    let long = |n: usize| -> &'static str { "i".repeat(n).leak() };
    // the longest ones are taken
    let longest = action(long(64), long(dkrt_sdk::shortcuts::ACTION_LABEL_BYTES - 1));
    assert!(lay_out(BASE, &[longest], &[]).parse(b"m").is_ok());
    bad(action(long(65), "A"), Reason::OutsideImage);
    bad(
        action("a", long(dkrt_sdk::shortcuts::ACTION_LABEL_BYTES)),
        Reason::OutsideImage,
    );
}

#[test]
fn a_larger_entry_is_stepped_over_by_its_own_size_and_a_count_may_be_two_byte_aligned() {
    let mut image = lay_out(BASE, &[action("a", "A"), action("b", "B")], &[]);
    // entries of a later SDK, 8 bytes longer: the second starts that much later
    let (second, stride) = (image.action_field(1, 0), ACTION_STRIDE + 8);
    let at = (second - BASE) as usize;
    let entry = image.bytes[at..at + ACTION_STRIDE as usize].to_vec();
    image.put(BASE + ACTIONS + stride, &entry);
    image.put32(image.action_field(0, 0), stride);
    // the count word moves to an address that is only 2-byte aligned
    image.put32(BASE + COUNTS + 2, 2);
    let mut exports = image.without_export("dk_module_actions_count");
    exports.extend(
        [
            name_hash("dk_module_actions_count").to_be_bytes(),
            (COUNTS + 2).to_be_bytes(),
        ]
        .concat(),
    );
    let m = image.parse_with(b"m", &exports).unwrap();
    let ids: Vec<_> = m.actions().map(|a| a.item).collect();
    assert_eq!(ids, [ItemId(name_hash("a")), ItemId(name_hash("b"))]);
}
