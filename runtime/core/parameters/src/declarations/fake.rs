//! Declared parameters as plain data: the modules of a test, by record.
use super::Declarations;
use dkrt_abi::declared::{unit_kind, DeclaredParameter};

pub(crate) const MACHINE: u32 = unit_kind::MACHINE;
pub(crate) const EFFECT: u32 = unit_kind::EFFECT;
pub(crate) const SETTING: u32 = unit_kind::SETTING;

/// The parameter table of one module: its record (+ 1), the number of its id and its entries (unit kind, unit, id).
#[derive(Clone, Copy)]
pub(crate) struct Module {
    pub owner: u8,
    pub id: u32,
    pub entries: &'static [(u32, u32, u32)],
}

pub(crate) struct Tables(pub &'static [Module]);

std::thread_local! {
    /// The words of the settings of a test, by their `unit` in the entry, which is their address.
    pub(crate) static WORDS: std::cell::RefCell<[i32; 4]> = const { std::cell::RefCell::new([0; 4]) };
}

impl Declarations for Tables {
    fn parameter(&self, owner: u8, index: u32, out: &mut DeclaredParameter) -> bool {
        let found = self
            .0
            .iter()
            .find(|m| m.owner == owner)
            .and_then(|m| m.entries.get(index as usize));
        if let Some(&(unit_kind, unit, id)) = found {
            *out = DeclaredParameter {
                id,
                unit_kind,
                unit,
                // a setting with a word names it in `unit`
                arg: match unit {
                    u32::MAX => 0,
                    address if unit_kind == SETTING => address,
                    _ => 0,
                },
                max: 0x7f00,
                ..DeclaredParameter::EMPTY
            };
        }
        found.is_some()
    }

    fn module(&self, owner: u8) -> u32 {
        self.0.iter().find(|m| m.owner == owner).map_or(0, |m| m.id)
    }

    fn glyph_kind(&self, _: u32) -> u8 {
        0
    }

    fn word(&self, address: u32) -> i32 {
        WORDS.with_borrow(|words| words[address as usize])
    }

    fn set_word(&self, address: u32, value: i32) {
        WORDS.with_borrow_mut(|words| words[address as usize] = value)
    }
}
