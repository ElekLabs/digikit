//! A firmware of a few knobs: a machine knob, a knob of each of two filter types, and one every sound has.
use crate::host::{Host, Name, SoundsInKit};
use crate::sound_replacements::SoundReplacements;
use crate::track_knobs::KnobFacts;
use dkrt_abi::core_api::CoreApi;
use dkrt_svc_device_knob_rows::{StockRow, NAME_WORD, OWNER_NAME_WORD, SHORT_NAME_WORD};
use std::cell::{Cell, RefCell};

pub const FACTS: KnobFacts = KnobFacts {
    machine_owners: 3,
    filter_owner_first: Some(3),
    filter_types: 2,
    common: &[10],
};

/// The texts, by address.
const TEXTS: [&str; 7] = ["", "Src", "Tune", "TUNE", "Filter", "Frequency", "FREQ"];

pub struct FakeHost {
    pub rows: Vec<StockRow>,
    pub filter: Cell<u8>,
    pub kit: Cell<u32>,
    pub recording: Cell<bool>,
    pub grid: Cell<bool>,
    /// The first byte of the sound's name and of the kit's.
    pub named: Cell<(u8, u8)>,
    /// The firmware's id of the key that is held, 0 for none.
    pub held: Cell<u32>,
    /// The codes that the encoder steps as a list.
    pub stepped: Vec<u32>,
    /// The live stamp of the project, 0 for none.
    pub project: Cell<u32>,
    pub marks: RefCell<SoundReplacements>,
}

/// The project's data: a kit record lies after it.
pub const DATA: u32 = 0x4100_0000;
/// Where the first sound lies in a kit record.
pub const SOUNDS_OFF: u32 = 0x34;
/// The bytes of one sound's record.
pub const STRIDE: u32 = 0x40;
/// The Sound object of the first track of the live kit.
pub const SOUNDS: u32 = 0x4200_0000;

fn row(owner: u32, place: u32, range: [u32; 3], texts: [u32; 3]) -> StockRow {
    let mut row = [0; 13];
    (row[0], row[1]) = (owner, place);
    row[2..5].copy_from_slice(&range);
    [row[OWNER_NAME_WORD], row[NAME_WORD], row[SHORT_NAME_WORD]] = texts;
    row
}

impl FakeHost {
    /// Codes: 1 a knob of machine 2, 2 and 3 the frequency of filter types 0 and 1, 4 a knob of every sound.
    pub fn new() -> FakeHost {
        FakeHost {
            rows: vec![
                [0; 13],
                row(2, 25, [0, 0x7f00, 0x4000], [1, 2, 3]),
                row(3, 40, [0, 0x7f00, 0x7f00], [4, 5, 6]),
                row(4, 40, [0, 0x100, 0], [4, 5, 6]),
                row(10, 60, [0x100, 0x200, 0x100], [4, 5, 6]),
            ],
            filter: Cell::new(0),
            kit: Cell::new(0x100 + SOUNDS_OFF),
            recording: Cell::new(false),
            grid: Cell::new(false),
            named: Cell::new((b'A', b'K')),
            held: Cell::new(0),
            stepped: vec![2],
            project: Cell::new(0x0102_0304),
            marks: RefCell::new(SoundReplacements::NONE),
        }
    }
}

impl Default for FakeHost {
    fn default() -> Self {
        FakeHost::new()
    }
}

impl Host for FakeHost {
    fn facts(_: u32) -> Option<KnobFacts> {
        Some(FACTS)
    }

    fn start<C: CoreApi>(_: &C) -> FakeHost {
        FakeHost::new()
    }

    fn row(&self, code: u32) -> Option<&StockRow> {
        self.rows.get(code as usize).filter(|_| code != 0)
    }

    fn turns_in_steps(&self, code: u32) -> Option<bool> {
        Some(self.stepped.contains(&code))
    }

    fn text(&self, address: u32, out: &mut [u8]) -> usize {
        let text = TEXTS[address as usize].as_bytes();
        out[..text.len()].copy_from_slice(text);
        text.len()
    }

    fn filter_of(&self, _: u32, _: u32) -> Option<u8> {
        Some(self.filter.get())
    }

    fn sound_names(&self, _: u32) -> Option<(Name, Name)> {
        let (sound, kit) = self.named.get();
        Some(([sound; 16], [kit; 16]))
    }

    fn live_kit(&self) -> u32 {
        self.kit.get()
    }

    fn kit_place(&self, record: u32) -> u32 {
        record.wrapping_add(SOUNDS_OFF).wrapping_sub(DATA)
    }

    fn sounds_in_kit(&self) -> Option<SoundsInKit> {
        Some(SoundsInKit {
            first: SOUNDS_OFF,
            stride: STRIDE,
        })
    }

    fn track_sound(&self, track: u32) -> u32 {
        SOUNDS + track * 4
    }

    fn project_stamp(&self) -> u32 {
        self.project.get()
    }

    fn replacements<R>(&self, f: impl FnOnce(&mut SoundReplacements) -> R) -> R {
        f(&mut self.marks.borrow_mut())
    }

    fn pattern(&self) -> u32 {
        3
    }

    fn live_recording(&self) -> bool {
        self.recording.get()
    }

    fn grid_recording(&self) -> bool {
        self.grid.get()
    }

    fn key_down(&self, id: u32) -> bool {
        id == self.held.get()
    }
}
