use super::*;

const OPEN: u32 = 0;
const BSS_LIKE: u32 = 4;

/// An image of one function at 0, a row at 4 and `text` behind it; `text` None leaves the pointer null.
fn image(open: Option<u32>, text: Option<&str>) -> (Vec<u8>, Vec<(u32, u32)>) {
    let mut bytes = vec![0x4e, 0x75, 0x4e, 0x75];
    let mut relocs = vec![];
    let at = bytes.len() as u32;
    let text_at = at + MENU_ROW_DEF_BYTES;
    let words = [
        MENU_ROW_DEF_BYTES,
        open.unwrap_or(0),
        0,
        text.map_or(0, |_| text_at),
    ];
    for w in words {
        bytes.extend_from_slice(&w.to_be_bytes());
    }
    if open.is_some() {
        relocs.push((at + MENU_ROW_DEF_OPEN, 0));
    }
    if let Some(text) = text {
        relocs.push((at + MENU_ROW_DEF_TEXT, 0));
        bytes.extend_from_slice(text.as_bytes());
        bytes.push(0);
    }
    (bytes, relocs)
}

fn read(open: Option<u32>, text: Option<&str>, file: RowFile) -> Result<Option<MenuRowDecl>> {
    let (bytes, relocs) = image(open, text);
    MenuRowDecl::extract(
        &bytes,
        &relocs,
        &|name| Ok((name == SYMBOL).then_some(4)),
        &|at| at < BSS_LIKE,
        file,
    )
}

fn refused(open: Option<u32>, text: Option<&str>, file: RowFile) -> String {
    read(open, text, file).expect_err("refused").0
}

const MODULE: RowFile = RowFile::Module { named: true };

#[test]
fn a_named_module_and_a_service_with_a_text_have_a_row() {
    let row = read(Some(OPEN), None, MODULE).unwrap().unwrap();
    assert_eq!(row.export().1, 4);
    assert!(
        read(Some(OPEN), Some("FX ROUTING"), RowFile::Service)
            .unwrap()
            .is_some()
    );
}

#[test]
fn a_file_without_the_constant_has_no_row() {
    let none = MenuRowDecl::extract(&[0; 4], &[], &|_| Ok(None), &|_| true, MODULE);
    assert_eq!(none.unwrap(), None);
}

#[test]
fn open_is_a_function_in_the_code() {
    assert!(refused(None, None, MODULE).contains("open is NULL"));
    // the row itself is data
    assert!(refused(Some(8), None, MODULE).contains("not point to a function"));
}

#[test]
fn a_module_takes_its_text_from_its_name_and_a_service_gives_one() {
    assert!(refused(Some(OPEN), Some("X"), MODULE).contains("only a service file"));
    assert!(refused(Some(OPEN), None, RowFile::Module { named: false }).contains("[module] name"));
    assert!(refused(Some(OPEN), None, RowFile::Service).contains("needs a text"));
}

#[test]
fn a_service_text_fits_the_menu_and_its_font() {
    for text in ["", "A TEXT OF TWENTY CH.", "TAB\there"] {
        assert!(
            refused(Some(OPEN), Some(text), RowFile::Service).contains("1 to 19"),
            "{text:?}"
        );
    }
}
