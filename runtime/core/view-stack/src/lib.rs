//! The firmware's view stack, read once: the walk from the Brain to the view on top (`ports/fw/view.toml`: `cf.view.struct.ViewStackBrain`, `ViewStackController`, `ViewStackNode`).
//!
//! The runtime (the debug read of the active view) and core/ui (which module page is on top) both ask the same question, so the walk is here and nowhere else. What is theirs is how one word
//! of firmware memory is read ([`Words`]): the runtime checks it against the DDR, core/ui reads the stack it is walking in the UI task. The crate holds no state and calls no firmware.
#![cfg_attr(not(test), no_std)]

use core::mem::offset_of;
use dkfw::view::{View, ViewStackBrain, ViewStackController, ViewStackNode};

/// How one word of firmware memory is read: `None` for an address that must not be read (null, odd, outside the memory the reader knows).
pub trait Words {
    fn word(&self, address: u32) -> Option<u32>;
}

/// The view on top of the stack and its class (the view's vtable pointer).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TopView {
    view: u32,
    class: u32,
}

impl TopView {
    /// The firmware's view object.
    pub const fn view(self) -> u32 {
        self.view
    }

    /// The vtable pointer of the view (never 0).
    pub const fn class(self) -> u32 {
        self.class
    }
}

/// A word on the way could not be read, or the view on top has no vtable yet (it is being built): ask again later.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unreadable;

/// The view on top of the stack of the Brain `brain`: `Ok(None)` when there is no Brain yet (`brain` is 0) or the stack is empty.
pub fn top_view(brain: u32, words: &impl Words) -> Result<Option<TopView>, Unreadable> {
    if brain == 0 {
        return Ok(None);
    }
    let controller = brain.wrapping_add(offset_of!(ViewStackBrain, controller) as u32);
    let sentinel = controller.wrapping_add(offset_of!(ViewStackController, sentinel) as u32);
    let top = words
        .word(sentinel.wrapping_add(offset_of!(ViewStackNode, prev) as u32))
        .ok_or(Unreadable)?;
    if top == sentinel {
        return Ok(None);
    }
    let view = words
        .word(top.wrapping_add(offset_of!(ViewStackNode, view) as u32))
        .ok_or(Unreadable)?;
    let class = words
        .word(view.wrapping_add(offset_of!(View, vptr) as u32))
        .ok_or(Unreadable)?;
    if class == 0 {
        return Err(Unreadable);
    }
    Ok(Some(TopView { view, class }))
}

#[cfg(test)]
mod tests;
