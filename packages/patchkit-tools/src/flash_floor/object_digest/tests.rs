use super::*;

/// A caller of a function the compiler named `callee`, which holds `body`; the caller holds the version number `version`.
fn object(callee: &str, body: &str, version: &str) -> Dko {
    serde_json::from_value(serde_json::json!({
        "format": 1,
        "arch": "cf",
        "sections": [
            { "name": ".text.entry", "kind": "text", "align": 2, "size": 10, "hex": format!("4878{version}4eb900000000") },
            { "name": callee, "kind": "text", "align": 2, "size": 2, "hex": body },
        ],
        "symbols": [{ "name": "entry", "section": ".text.entry", "value": 0, "global": true }],
        "relocs": [{ "section": ".text.entry", "offset": 6, "type": "cf.32", "symbol": callee, "addend": 0 }],
    }))
    .unwrap()
}

fn of(callee: &str, body: &str, version: u32) -> Print {
    let immediate = format!("{:04x}", version as u16);
    digest(
        &object(callee, body, &immediate),
        &VersionWords::new(version, None),
    )
}

#[test]
fn a_new_version_number_and_the_names_it_moves_leave_the_digest() {
    assert_eq!(
        of(".text.@0011", "4e75", 0x1507),
        of(".text.@ffee", "4e75", 0x1508)
    );
}

#[test]
fn a_change_of_what_is_called_changes_the_digest() {
    assert_ne!(
        of(".text.@0011", "4e75", 0x1507),
        of(".text.@0011", "4e71", 0x1507)
    );
}
