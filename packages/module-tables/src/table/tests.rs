use super::Table;
use crate::{Fault, PackedImage, TableFault};

/// A count word, then two entries of 8 bytes.
fn image(count: u32, size: u32) -> Vec<u8> {
    [count, size, 1, size, 2]
        .iter()
        .flat_map(|w| w.to_be_bytes())
        .collect()
}

fn read(image: &[u8], relocs: &[(u32, u32)]) -> Result<Table, TableFault<u32>> {
    let judge = |stride, _count| if stride < 8 { Err(stride) } else { Ok(()) };
    Table::read(&PackedImage::new(image, relocs), 4, 0, 4, judge)
}

#[test]
fn a_whole_table_gives_its_entries() {
    let image = image(2, 8);
    let table = read(&image, &[]).unwrap();
    assert_eq!(table.count(), 2);
    let memory = PackedImage::new(&image, &[]);
    assert_eq!(table.entry(1).word(&memory, 4), Ok(2));
    assert_eq!(table.entry(1).at(), 12);
}

#[test]
fn a_count_of_zero_is_no_table_whatever_follows() {
    assert_eq!(read(&image(0, 3), &[]), Ok(Table::NONE));
}

#[test]
fn a_count_too_large_a_size_and_a_table_that_does_not_fit_are_refused() {
    assert_eq!(read(&image(5, 8), &[]), Err(TableFault::OverLimit(5)));
    assert_eq!(read(&image(2, 4), &[]), Err(TableFault::Refused(4)));
    assert_eq!(read(&image(3, 8), &[]), Err(TableFault::NotWhole));
    assert_eq!(read(&image(4, 0x4000_0000), &[]), Err(TableFault::NotWhole));
    assert_eq!(
        read(&image(2, 8), &[(0, 0)]),
        Err(TableFault::Count(Fault::Pointer))
    );
    assert_eq!(
        read(&image(2, 8), &[(4, 0)]),
        Err(TableFault::Size(Fault::Pointer))
    );
    assert_eq!(
        read(&[0, 0, 0, 1], &[]),
        Err(TableFault::Size(Fault::Outside))
    );
}
