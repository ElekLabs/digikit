use super::*;
use std::collections::BTreeMap;

const SYMS: [(&str, i64); 5] = [
    ("rows", 0x4700_0000),
    ("first", 16),
    ("fill_fn", 0x4700_1000),
    ("row_size", 0x40),
    ("gap", 15),
];

fn eval(src: &str) -> Result<i64> {
    let syms: BTreeMap<&str, i64> = SYMS.into_iter().collect();
    // `a`, `a - 1` and numbers are all the tests need
    let mut total = 0;
    let mut sign = 1;
    for tok in src.split_whitespace() {
        match tok {
            "-" => sign = -1,
            "+" => sign = 1,
            t => {
                let v = match syms.get(t) {
                    Some(v) => *v,
                    None => t.parse().map_err(|_| err!("no symbol {t}"))?,
                };
                total += sign * v;
                sign = 1;
            }
        }
    }
    Ok(total)
}

fn def(text: &str) -> TableDef {
    toml::from_str(text).unwrap()
}

const MACHINES: &str = r#"
name = "machine_types"
limit = "machine_rows"
first = "first"
readers = ["ui", "task", "above_ui", "irq"]
[[column]]
base = "rows"
origin = "first"
bytes = "row_size"
vacant = "first - 1"
[[column]]
base = "rows"
bytes = "4"
vacant_word = 0xdead
"#;

#[test]
fn a_table_has_its_capacity_from_the_device_limit_times_per_and_none_when_the_limit_is_zero() {
    let m = def(MACHINES);
    let mut fx = def(MACHINES);
    fx.name = "fx".into();
    fx.per = 8;
    let none = def(MACHINES);
    let limits = |k: &str| match k {
        "machine_rows" => Some(16),
        _ => None,
    };
    let t = plan([("a".to_string(), &m), ("b".to_string(), &fx)], &limits).unwrap();
    assert_eq!(t.iter().map(|t| t.capacity).collect::<Vec<_>>(), [16, 128]);
    let zero = |_: &str| Some(0);
    assert!(plan([("a".to_string(), &none)], &zero).unwrap().is_empty());
    // a key the device lacks is not a device without rows
    let e = plan([("a".to_string(), &none)], &|_| None).unwrap_err().0;
    assert!(e.contains("`[limits] machine_rows`"), "{e}");
}

#[test]
fn two_tables_with_one_name_hash_are_refused() {
    let a = def(MACHINES);
    let b = def(MACHINES);
    let e = plan([("a".to_string(), &a), ("b".to_string(), &b)], &|_| Some(4))
        .unwrap_err()
        .to_string();
    assert!(e.contains("name hash"), "{e}");
}

#[test]
fn a_descriptor_is_the_flashed_layout_with_the_vacant_row_below_the_table_negative() {
    let m = def(MACHINES);
    let t = plan([("core/rows".to_string(), &m)], &|_| Some(16)).unwrap();
    let (bytes, rec) = build(&t[0], 0x4800_0000, &eval).unwrap();
    assert_eq!(bytes.len(), 32 + 24);
    assert_eq!(&bytes[..4], &0x444b_5054u32.to_be_bytes());
    assert_eq!(
        &bytes[4..8],
        &dkheader::name_hash("machine_types").to_be_bytes()
    );
    // capacity, first, readers (ui|task|above_ui|irq), columns, flags, grace
    assert_eq!(&bytes[8..16], &[0, 16, 0, 16, 15, 2, 0, 0]);
    // no fill or vacate function; the column array and the state follow the header
    assert_eq!(&bytes[16..24], &[0; 8]);
    assert_eq!(&bytes[24..28], &0x4800_0020u32.to_be_bytes());
    assert_eq!(&bytes[28..32], &(0x4800_0000u32 + 56).to_be_bytes());
    assert_eq!(rec.state, 0x4800_0038);
    // column 0: the base is the address of row `first`; the vacant row is one below it
    assert_eq!(&bytes[32..36], &0x4700_0000u32.to_be_bytes());
    assert_eq!(&bytes[36..38], &[0, 0x40]);
    assert_eq!(&bytes[38..40], &0xffffu16.to_be_bytes());
    // column 1: no vacant row (0x8000) and its vacant word; its base is `rows` shifted by `first` rows of 4 bytes
    assert_eq!(&bytes[44..48], &(0x4700_0000u32 + 16 * 4).to_be_bytes());
    assert_eq!(&bytes[50..52], &0x8000u16.to_be_bytes());
    assert_eq!(&bytes[52..56], &0xdeadu32.to_be_bytes());
    assert_eq!(rec.columns[0].vacant_row, Some(-1));
    assert_eq!(rec.columns[1].vacant_row, None);
    assert_eq!(
        rec.columns[0].span(16),
        Some((0x4700_0000 - 0x40, 17 * 0x40))
    );
    assert_eq!(t[0].state_bytes(), 16 * 12);
}

#[test]
fn a_table_with_the_platforms_own_functions_has_their_addresses_and_a_column_without_memory() {
    let mut d = def(MACHINES);
    d.fill = Some("fill_fn".into());
    d.vacate = Some("fill_fn + 4".into());
    d.column.truncate(1);
    d.column[0].base = None;
    d.column[0].vacant = None;
    let t = plan([("core/lfo-table".to_string(), &d)], &|_| Some(8)).unwrap();
    let (bytes, rec) = build(&t[0], 0x4800_0000, &eval).unwrap();
    assert_eq!(&bytes[16..20], &0x4700_1000u32.to_be_bytes());
    assert_eq!(&bytes[20..24], &0x4700_1004u32.to_be_bytes());
    assert_eq!(&bytes[32..36], &[0; 4]);
    assert_eq!(rec.columns[0].span(8), None);
}

#[test]
fn a_bad_declaration_is_refused_with_its_table_named() {
    let mut d = def(MACHINES);
    d.readers = vec!["dma".into()];
    let t = plan([("core/rows".to_string(), &d)], &|_| Some(4)).unwrap();
    let e = build(&t[0], 0, &eval).unwrap_err().to_string();
    assert!(e.contains("machine_types") && e.contains("dma"), "{e}");
    let mut d = def(MACHINES);
    d.column[0].vacant = Some("first - 40000".into());
    let t = plan([("core/rows".to_string(), &d)], &|_| Some(4)).unwrap();
    let e = build(&t[0], 0, &eval).unwrap_err().to_string();
    assert!(e.contains("vacant row"), "{e}");
}

#[test]
fn the_info_blocks_are_a_count_and_the_entries() {
    assert_eq!(
        tables_block(&[0x4800_0000, 0x4800_0100]),
        [0, 0, 0, 2, 0x48, 0, 0, 0, 0x48, 0, 1, 0]
    );
    let b = platform_set_block(&[("core/input", "0.1.0"), ("core/rows", "0.2.0")]);
    assert_eq!(&b[..4], &[0, 0, 0, 2]);
    assert_eq!(&b[4..8], &dkheader::name_hash("core/input").to_be_bytes());
    assert_eq!(&b[8..12], &0x0000_0100u32.to_be_bytes());
    assert_eq!(&b[16..20], &0x0000_0200u32.to_be_bytes());
}
