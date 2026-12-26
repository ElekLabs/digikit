//! [`PageDef`]: one `dk_page_def`, a canvas page of a machine.

use crate::identity::text;
use crate::{Entry, Fault, Memory};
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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PageDef<'m> {
    pub(crate) unit: &'m [u8],
    pub(crate) label: &'m [u8],
    pub(crate) short_label: &'m [u8],
    pub(crate) flags: u32,
    pub(crate) draw: Option<u32>,
    pub(crate) input: Option<u32>,
    pub(crate) binds: [Bind; layout::PAGE_BINDS as usize],
    pub(crate) arg: Option<u32>,
}

impl<'m> PageDef<'m> {
    pub(crate) fn read<M: Memory>(memory: &'m M, entry: &Entry) -> Result<Self, (u32, Fault)> {
        let number = |field| entry.plain(memory, field).map_err(|fault| (field, fault));
        let code = |field| entry.code(memory, field).map_err(|fault| (field, fault));
        let mut binds = [Bind {
            kind: 0,
            index: 0,
            reserved: [0; 2],
        }; layout::PAGE_BINDS as usize];
        for (i, bind) in binds.iter_mut().enumerate() {
            let [kind, index, a, b] = number(layout::PAGE_DEF_BINDS + 4 * i as u32)?.to_be_bytes();
            *bind = Bind {
                kind,
                index,
                reserved: [a, b],
            };
        }
        // the argument is handed back to the module: its own number or address
        let arg = entry
            .value(memory, layout::PAGE_DEF_ARG)
            .map_err(|fault| (layout::PAGE_DEF_ARG, fault))?;
        Ok(PageDef {
            unit: text(memory, entry, layout::PAGE_DEF_UNIT)?,
            label: text(memory, entry, layout::PAGE_DEF_LABEL)?,
            short_label: text(memory, entry, layout::PAGE_DEF_SHORT_LABEL)?,
            flags: number(layout::PAGE_DEF_FLAGS)?,
            draw: code(layout::PAGE_DEF_DRAW)?,
            input: code(layout::PAGE_DEF_INPUT)?,
            binds,
            arg,
        })
    }

    pub fn unit(&self) -> &'m [u8] {
        self.unit
    }

    pub fn label(&self) -> &'m [u8] {
        self.label
    }

    pub fn short_label(&self) -> &'m [u8] {
        self.short_label
    }

    pub fn flags(&self) -> u32 {
        self.flags
    }

    pub fn draw(&self) -> Option<u32> {
        self.draw
    }

    pub fn input(&self) -> Option<u32> {
        self.input
    }

    /// The argument of `draw` and `input`: the module's own pointer, handed back to it.
    pub fn arg(&self) -> Option<u32> {
        self.arg
    }

    pub fn binds(&self) -> [Bind; layout::PAGE_BINDS as usize] {
        self.binds
    }
}
