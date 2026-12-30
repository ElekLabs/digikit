//! [`page_kind`]: what entry `i` of the page table is, the one rule of the packer's check and the device's read. A page with a `draw` and an `input` is a canvas page. A page with
//! neither names the knob page of its machine: only its two texts count, so it binds no encoder and has no flags and no argument, a machine has one, and the machine has a knob.

use crate::{Bind, Memory, PageDef};
use dkrt_sdk::declaration as layout;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum PageKind {
    Canvas,
    /// The texts of the knob page of its machine.
    KnobPage,
}

/// Why an entry is neither.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum PageFault {
    /// Only one of `draw` and `input`; the one that is missing.
    OneCallback(&'static str),
    /// A field of a canvas page on the texts of a knob page, by its name.
    FieldOfKnobPage(&'static str),
    /// An earlier entry names this knob page.
    Taken,
    /// The machine has no parameter, so it has no knob page.
    NoKnobPage,
}

fn is_knob_page<M: Memory>(page: &PageDef<M>) -> bool {
    page.draw().is_none() && page.input().is_none()
}

/// The kind of entry `i`, of a module with `parameters` parameters; `page` reads an entry and `unit_of` the unit of a parameter.
pub(crate) fn page_kind<'m, M: Memory + 'm, E>(
    i: u32,
    parameters: u32,
    page: impl Fn(u32) -> Result<PageDef<'m, M>, E>,
    unit_of: impl Fn(u32) -> Result<Option<&'m [u8]>, E>,
) -> Result<Result<PageKind, PageFault>, E> {
    let this = page(i)?;
    match (this.draw(), this.input()) {
        (Some(_), Some(_)) => return Ok(Ok(PageKind::Canvas)),
        (None, None) => {}
        (None, _) => return Ok(Err(PageFault::OneCallback("draw"))),
        (_, None) => return Ok(Err(PageFault::OneCallback("input"))),
    }
    let unbound = Bind {
        kind: layout::BIND_NONE as u8,
        index: 0,
        reserved: [0; 2],
    };
    let field = if this.binds() != [unbound; layout::PAGE_BINDS as usize] {
        Some("binds")
    } else if this.flags() != 0 {
        Some("flags")
    } else {
        this.arg().map(|_| "arg")
    };
    if let Some(name) = field {
        return Ok(Err(PageFault::FieldOfKnobPage(name)));
    }
    for earlier in 0..i {
        let other = page(earlier)?;
        if is_knob_page(&other) && other.unit() == this.unit() {
            return Ok(Err(PageFault::Taken));
        }
    }
    for parameter in 0..parameters {
        if unit_of(parameter)? == Some(this.unit()) {
            return Ok(Ok(PageKind::KnobPage));
        }
    }
    Ok(Err(PageFault::NoKnobPage))
}
