use super::*;

/// The identity record, holding `identity`, and a caller of a function the compiler named `callee`, which holds `body`.
fn of(callee: &str, body: &str, identity: &str) -> Print {
    let obj: Dko = serde_json::from_value(serde_json::json!({
        "format": 1,
        "arch": "cf",
        "sections": [
            { "name": ".text.entry", "kind": "text", "align": 2, "size": 6, "hex": "4eb900000000" },
            { "name": callee, "kind": "text", "align": 2, "size": 2, "hex": body },
            { "name": ".rodata.DKRT_IDENTITY", "kind": "data", "align": 4, "size": 8, "hex": identity },
        ],
        "symbols": [
            { "name": "entry", "section": ".text.entry", "value": 0, "global": true },
            { "name": IDENTITY, "section": ".rodata.DKRT_IDENTITY", "value": 0, "global": true, "size": 8 },
        ],
        "relocs": [{ "section": ".text.entry", "offset": 2, "type": "cf.32", "symbol": callee, "addend": 0 }],
    }))
    .unwrap();
    digest(&obj, &|_| None)
}

#[test]
fn the_identity_record_and_the_names_the_compiler_made_up_leave_the_digest() {
    assert_eq!(
        of(".text.@0011", "4e75", "000015070000aaaa"),
        of(".text.@ffee", "4e75", "000015080000bbbb")
    );
}

#[test]
fn a_change_of_what_is_called_changes_the_digest() {
    assert_ne!(
        of(".text.@0011", "4e75", "0000150700000000"),
        of(".text.@0011", "4e71", "0000150700000000")
    );
}

#[test]
fn a_stock_address_that_moves_changes_the_digest() {
    let obj: Dko = serde_json::from_value(serde_json::json!({
        "format": 1,
        "arch": "cf",
        "sections": [{ "name": ".text.entry", "kind": "text", "align": 2, "size": 6, "hex": "4eb900000000" }],
        "symbols": [{ "name": "entry", "section": ".text.entry", "value": 0, "global": true }],
        "relocs": [{ "section": ".text.entry", "offset": 2, "type": "cf.32", "symbol": "cf.stock", "addend": 0 }],
    }))
    .unwrap();
    assert_ne!(
        digest(&obj, &|_| Some(0x4000_1000)),
        digest(&obj, &|_| Some(0x4000_1002))
    );
}
