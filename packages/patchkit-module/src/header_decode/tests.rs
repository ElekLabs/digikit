use super::*;
use crate::dkm::H_ROLE;
use dkheader::{Group, H_REG_OFF, H_REG_SIZE, HEADER, MAGIC, Need, Pair, Table, write_table};

fn file(role: u32, table: &[u8], name: &str) -> Vec<u8> {
    let mut f = vec![0u8; HEADER as usize];
    f[..4].copy_from_slice(&MAGIC.to_be_bytes());
    f[H_ROLE..H_ROLE + 4].copy_from_slice(&role.to_be_bytes());
    f[H_NAME..H_NAME + name.len()].copy_from_slice(name.as_bytes());
    f[H_REG_OFF as usize..H_REG_OFF as usize + 4].copy_from_slice(&HEADER.to_be_bytes());
    f[H_REG_SIZE as usize..H_REG_SIZE as usize + 4]
        .copy_from_slice(&(table.len() as u32).to_be_bytes());
    f.extend_from_slice(table);
    f
}

fn table(t: &Table) -> Vec<u8> {
    let mut out = vec![0u8; dkheader::table_size(t)];
    write_table(t, &mut out).unwrap();
    out
}

fn keyed(service: u32, kind: u32) -> Vec<u8> {
    table(&Table {
        groups: &[Group::of_kind(service, kind, &[7])],
        ..Table::default()
    })
}

#[test]
fn the_group_follows_the_role_and_the_first_kind_of_record_with_keys() {
    let machine = keyed(SERVICE_MACHINE, KIND_MACHINE);
    let effect = keyed(SERVICE_EFFECT, KIND_EFFECT);
    let shape = keyed(SERVICE_LFO_SHAPE, KIND_LFO_SHAPE);
    let none = table(&Table::default());
    for (role, bytes, group) in [
        (0, &machine, "Machines"),
        (0, &effect, "Effects"),
        (0, &shape, "LFO shapes"),
        (0, &none, "Tools"),
        (ROLE_SERVICE, &machine, "Services"),
    ] {
        let v = header_json(&file(role, bytes, "x/m")).unwrap();
        assert_eq!(v["group"], group);
    }
}

#[test]
fn the_type_of_the_identity_entry_wins_over_the_keys() {
    use dkheader::{Identity, category, module_type};
    for (kind, group) in [
        (module_type::MACHINE, "Machines"),
        (module_type::FX, "Effects"),
        (module_type::LFO_SHAPE, "LFO shapes"),
        (module_type::TOOL, "Tools"),
        (module_type::RAW, "Tools"),
    ] {
        // the keys say effect for every type but that one
        let keys = if kind == module_type::FX {
            (SERVICE_MACHINE, KIND_MACHINE)
        } else {
            (SERVICE_EFFECT, KIND_EFFECT)
        };
        let bytes = table(&Table {
            groups: &[Group::of_kind(keys.0, keys.1, &[7])],
            identity: Identity::new(kind, category::TOOLS, "x"),
            ..Table::default()
        });
        let v = header_json(&file(0, &bytes, "x/m")).unwrap();
        assert_eq!(v["group"], group);
    }
}

#[test]
fn a_file_with_no_table_of_this_runtime_has_no_group_and_the_reason() {
    let mut old = table(&Table::default());
    old[5] = 3; // version 3
    let v = header_json(&file(ROLE_SERVICE, &old, "x/old")).unwrap();
    assert_eq!(
        (v["group"].is_null(), v["table"].is_null()),
        (true, true)
    );
    assert_eq!(v["tableError"], "no header table of this runtime");
    let outside = file(0, &[], "x/short");
    let mut cut = outside.clone();
    cut[H_REG_SIZE as usize + 3] = 40; // a table that ends past the file
    assert_eq!(
        header_json(&cut).unwrap()["tableError"],
        "the header table is outside the file"
    );
}

#[test]
fn the_table_comes_back_as_the_workbench_reads_it() {
    let bytes = table(&Table {
        needs: &[Need {
            service: 5,
            min_version: 0x010203,
            hard: true,
        }],
        platform_needs: &[Need {
            service: 6,
            min_version: 0,
            hard: false,
        }],
        provides: &[Pair { a: 9, b: 2 }],
        ..Table::default()
    });
    let v = header_json(&file(0, &bytes, "acme/module")).unwrap();
    assert_eq!(v["name"], "acme/module");
    assert_eq!(v["table"]["needs"], json!([[5, 0x010203, true]]));
    assert_eq!(v["table"]["platformNeeds"], json!([[6, 0, false]]));
    assert_eq!(v["table"]["provides"], json!([[9, 2]]));
    assert!(v["table"]["fw"].is_null());
}

#[test]
fn bytes_that_are_not_a_file_of_the_format_are_an_error_never_a_panic() {
    assert!(header_json(&[]).is_err());
    assert!(header_json(b"DKMF").is_err());
    let mut other = file(0, &[], "x");
    other[0] = b'X';
    assert!(header_json(&other).is_err());
    let whole = file(0, &keyed(SERVICE_MACHINE, KIND_MACHINE), "x");
    for n in 0..whole.len() {
        let _ = header_json(&whole[..n]);
    }
}
