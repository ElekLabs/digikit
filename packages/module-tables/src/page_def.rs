//! [`PageDef`]: one `dk_page_def`, a canvas page of a machine.

use crate::row::{Field, Kind, Row};
use crate::Memory;
use dkrt_sdk::declaration as layout;

/// What one encoder of a page holds: a `DK_BIND_*` kind and the index it takes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Bind {
    pub(crate) kind: u8,
    pub(crate) index: u8,
    /// The two bytes after `index`: 0.
    pub(crate) reserved: [u8; 2],
}

impl Bind {
    pub fn kind(&self) -> u8 {
        self.kind
    }

    pub fn index(&self) -> u8 {
        self.index
    }
}

const fn bind(i: u32) -> Field {
    Field::new(layout::PAGE_DEF_BINDS + 4 * i, Kind::Number)
}

pub(crate) const FIELDS: [Field; 15] = [
    Field::new(layout::PAGE_DEF_UNIT, Kind::Text),
    Field::new(layout::PAGE_DEF_LABEL, Kind::Text),
    Field::new(layout::PAGE_DEF_SHORT_LABEL, Kind::Text),
    Field::new(layout::PAGE_DEF_FLAGS, Kind::Number),
    Field::new(layout::PAGE_DEF_DRAW, Kind::Code),
    Field::new(layout::PAGE_DEF_INPUT, Kind::Code),
    // the argument is handed back to the module: its own number or address
    Field::new(layout::PAGE_DEF_ARG, Kind::Value),
    bind(0),
    bind(1),
    bind(2),
    bind(3),
    bind(4),
    bind(5),
    bind(6),
    bind(7),
];
const _: () = assert!(layout::PAGE_BINDS == 8);

pub struct PageDef<'m, M: Memory>(pub(crate) Row<'m, M>);

impl<'m, M: Memory> PageDef<'m, M> {
    pub fn unit(&self) -> &'m [u8] {
        self.0.text(layout::PAGE_DEF_UNIT)
    }

    pub fn label(&self) -> &'m [u8] {
        self.0.text(layout::PAGE_DEF_LABEL)
    }

    pub fn short_label(&self) -> &'m [u8] {
        self.0.text(layout::PAGE_DEF_SHORT_LABEL)
    }

    pub fn flags(&self) -> u32 {
        self.0.number(layout::PAGE_DEF_FLAGS)
    }

    pub fn draw(&self) -> Option<u32> {
        self.0.pointer(layout::PAGE_DEF_DRAW)
    }

    pub fn input(&self) -> Option<u32> {
        self.0.pointer(layout::PAGE_DEF_INPUT)
    }

    /// The argument of `draw` and `input`: the module's own pointer, handed back to it.
    pub fn arg(&self) -> Option<u32> {
        self.0.pointer(layout::PAGE_DEF_ARG)
    }

    /// What encoder `i` holds.
    pub fn bind(&self, i: u32) -> Bind {
        let [kind, index, a, b] = self.0.number(layout::PAGE_DEF_BINDS + 4 * i).to_be_bytes();
        Bind {
            kind,
            index,
            reserved: [a, b],
        }
    }

    pub fn binds(&self) -> [Bind; layout::PAGE_BINDS as usize] {
        core::array::from_fn(|i| self.bind(i as u32))
    }
}
