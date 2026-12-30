//! [`Wanted`]: which entry of a declaration is asked for, and where it goes.

use crate::TableKind;
use dkrt_abi::declared::{DeclaredEffect, DeclaredMachine, DeclaredPage, DeclaredParameter};

pub enum Wanted<'a> {
    Machine(&'a mut DeclaredMachine),
    Effect(&'a mut DeclaredEffect),
    Parameter(&'a mut DeclaredParameter),
    Page(&'a mut DeclaredPage),
}

impl Wanted<'_> {
    pub fn table(&self) -> TableKind {
        match self {
            Wanted::Machine(_) => TableKind::Machines,
            Wanted::Effect(_) => TableKind::Effects,
            Wanted::Parameter(_) => TableKind::Parameters,
            Wanted::Page(_) => TableKind::Pages,
        }
    }
}
