use super::*;

fn header(name: u32, capacity: u16, first: u16, readers: u8, columns: u8) -> [u8; 32] {
    let mut h = [0u8; 32];
    h[0..4].copy_from_slice(&MAGIC.to_be_bytes());
    h[4..8].copy_from_slice(&name.to_be_bytes());
    h[8..10].copy_from_slice(&capacity.to_be_bytes());
    h[10..12].copy_from_slice(&first.to_be_bytes());
    h[12] = readers;
    h[13] = columns;
    h
}

fn column(stride: u16) -> [u8; 12] {
    let mut c = [0u8; 12];
    c[4..6].copy_from_slice(&stride.to_be_bytes());
    c
}

#[test]
fn parses_the_flashed_bytes() {
    let mut h = header(0x1234_5678, 8, 7, Readers::ABOVE_UI | Readers::IRQ, 2);
    h[14] = 1;
    h[15] = 3;
    h[16..20].copy_from_slice(&0x4000u32.to_be_bytes());
    let mut cols = [0u8; 24];
    cols[..12].copy_from_slice(&column(4));
    cols[12..].copy_from_slice(&column(60));
    let d = TableDesc::parse(&h, &cols).unwrap();
    assert_eq!((d.name(), d.capacity(), d.first()), (0x1234_5678, 8, 7));
    assert_eq!(
        (d.columns(), d.stride(0), d.stride(1), d.stride(2)),
        (2, 4, 60, 0)
    );
    assert_eq!(d.row_bytes(), 64);
    assert!(d.custom_fill() && !d.custom_vacate());
    assert!(d.shared());
    assert_eq!(d.grace(), 3);
}

#[test]
fn refuses_a_bad_descriptor() {
    let good = header(1, 4, 0, Readers::UI, 1);
    let col = column(4);
    assert!(TableDesc::parse(&good, &col).is_ok());
    let mut bad_magic = good;
    bad_magic[0] ^= 1;
    assert_eq!(TableDesc::parse(&bad_magic, &col), Err(TableError::BadDesc));
    assert_eq!(
        TableDesc::parse(&header(1, 0, 0, Readers::UI, 1), &col),
        Err(TableError::BadDesc)
    );
    let mut bad_flag = good;
    bad_flag[14] = 2;
    assert_eq!(TableDesc::parse(&bad_flag, &col), Err(TableError::BadDesc));
    assert_eq!(
        TableDesc::parse(&header(1, 4, 0, 0, 1), &col),
        Err(TableError::BadDesc)
    );
    assert_eq!(
        TableDesc::parse(&header(1, 4, 0, 0x10, 1), &col),
        Err(TableError::BadDesc)
    );
    assert_eq!(
        TableDesc::parse(&header(1, 4, 0, Readers::UI, 0), &col),
        Err(TableError::BadDesc)
    );
    assert_eq!(
        TableDesc::parse(&header(1, 4, 0, Readers::UI, 9), &[0; 108]),
        Err(TableError::BadDesc)
    );
    assert_eq!(
        TableDesc::parse(&header(1, 4, 0, Readers::UI, 2), &col),
        Err(TableError::BadDesc)
    );
    assert_eq!(
        TableDesc::parse(&good, &column(0)),
        Err(TableError::BadDesc)
    );
    assert_eq!(
        TableDesc::parse(&good[..31], &col),
        Err(TableError::BadDesc)
    );
}
