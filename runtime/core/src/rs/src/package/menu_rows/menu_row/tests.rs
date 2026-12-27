use super::*;
use crate::package::bindings::Unplaced;
use core::ptr::NonNull;
use module_tables::LoadedModule;

const BASE: u32 = 0x4000_0000;
const ROW: u32 = 8;
const TEXT: u32 = ROW + MENU_ROW_DEF_BYTES;

/// A loaded image: 8 bytes of code, the row, and `text` behind it.
struct Image {
    bytes: Vec<u8>,
}

impl Image {
    fn new(open: u32, text_at: u32, text: &str) -> Image {
        let mut bytes = vec![0u8; ROW as usize];
        for word in [MENU_ROW_DEF_BYTES, open, 0x1234, text_at] {
            bytes.extend_from_slice(&word.to_be_bytes());
        }
        bytes.extend_from_slice(text.as_bytes());
        bytes.push(0);
        Image { bytes }
    }

    fn parse(&mut self, file: RowFile) -> Result<Option<MenuRow>, Reason> {
        let exports: Vec<u8> = [MENU_ROW_EXPORT, ROW]
            .iter()
            .flat_map(|w| w.to_be_bytes())
            .collect();
        let len = self.bytes.len() as u32;
        // SAFETY: the vector outlives the reads of this call
        let memory = unsafe {
            LoadedModule::<Unplaced>::placed(
                NonNull::new(self.bytes.as_mut_ptr()).unwrap(),
                BASE,
                len,
            )
        };
        MenuRow::parse(&memory, &exports, file).map_err(|refusal| refusal.reason)
    }
}

const MODULE: RowFile = RowFile::Module { at: 3, named: true };

#[test]
fn a_module_row_takes_its_text_from_the_name_and_a_service_row_from_its_image() {
    let row = Image::new(BASE, 0, "").parse(MODULE).unwrap().unwrap();
    assert_eq!(
        (row.open, row.arg, row.text),
        (BASE, 0x1234, TextAt::Name(3))
    );
    let row = Image::new(BASE, BASE + TEXT, "FX ROUTING")
        .parse(RowFile::Service)
        .unwrap()
        .unwrap();
    assert!(matches!(row.text, TextAt::Image { len: 10, .. }));
}

#[test]
fn a_file_with_no_export_has_no_row() {
    let mut image = Image::new(BASE, 0, "");
    let len = image.bytes.len() as u32;
    // SAFETY: the vector outlives the read
    let memory = unsafe {
        LoadedModule::<Unplaced>::placed(NonNull::new(image.bytes.as_mut_ptr()).unwrap(), BASE, len)
    };
    assert_eq!(MenuRow::parse(&memory, &[], MODULE), Ok(None));
}

#[test]
fn a_bad_row_is_refused() {
    let unnamed = RowFile::Module {
        at: 3,
        named: false,
    };
    for (open, text_at, text, file, reason) in [
        (0, 0, "", MODULE, Reason::NoOpen),
        (BASE + 1, 0, "", MODULE, Reason::OutsideImage),
        (BASE - 2, 0, "", MODULE, Reason::OutsideImage),
        (BASE, 0, "", unnamed, Reason::BadText),
        (BASE, BASE + TEXT, "X", MODULE, Reason::BadText),
        (BASE, 0, "", RowFile::Service, Reason::BadText),
        (BASE, BASE + TEXT, "", RowFile::Service, Reason::BadText),
        (
            BASE,
            BASE + TEXT,
            "TWENTY CHARACTERS HE",
            RowFile::Service,
            Reason::OutsideImage,
        ),
    ] {
        let got = Image::new(open, text_at, text).parse(file);
        assert_eq!(got, Err(reason), "{open:#x} {text:?} {file:?}");
    }
}
