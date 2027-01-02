use super::*;

/// The table of a core of this version.
const TODAY: [u32; 8] = [MAGIC, 32, 1, 88, 4160, 1, 0x8053_1000, 0x0ff8_0000];

fn read(table: &[u32]) -> Result<PortInfo, i32> {
    PortInfo::read(|i| table[i])
}

/// `TODAY` with word `i` set to `value`.
fn with(i: usize, value: u32) -> [u32; 8] {
    let mut table = TODAY;
    table[i] = value;
    table
}

const RANGE: PortInfo = PortInfo {
    base: 0x8053_1000,
    bytes: 0x0ff8_0000,
};

#[test]
fn an_equal_port_gives_its_range() {
    assert_eq!(read(&TODAY), Ok(RANGE));
}

#[test]
fn a_newer_port_with_more_words_and_larger_parts_gives_its_range() {
    let newer = [MAGIC, 40, 1, 120, 8192, 2, 0x8053_1000, 0x0ff8_0000, 7, 7];
    assert_eq!(read(&newer), Ok(RANGE));
}

#[test]
fn an_older_port_says_flash() {
    // a shorter table: no word past its size is read
    assert_eq!(read(&[MAGIC, 16]), Err(E_DSP_IMPORT));
    assert_eq!(read(&with(2, 0)), Err(E_DSP_IMPORT));
    for (i, short) in [(3, 68), (4, 4096), (5, 0)] {
        assert_eq!(read(&with(i, short)), Err(E_DSP_IMPORT), "word {i}");
    }
}

#[test]
fn a_port_of_another_meaning_says_update_the_system_package() {
    assert_eq!(read(&with(2, 2)), Err(E_SVC_ABI));
    assert_eq!(read(&with(0, 0x444b_5350)), Err(E_SVC_ABI));
}
