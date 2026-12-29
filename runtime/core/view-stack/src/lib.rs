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

/// The reader both callers use: a word of the DDR window, aligned, read in one volatile load. An address outside the window (null, odd, past its end, a stale link) is `None`, never a fault, so a view that is
/// being built or torn down when the stack is read gives "none" and not a crash. The runtime gives its device's window (`dkrt_dev`: `ddr_cached_base`, `ddr_bytes`), and so does core/ui.
#[derive(Clone, Copy, Debug)]
pub struct DdrWords {
    base: u32,
    bytes: u32,
}

impl DdrWords {
    /// The window `bytes` long from `base`: the cached DDR of the device. The caller says it is mapped memory.
    pub const fn new(base: u32, bytes: u32) -> DdrWords {
        DdrWords { base, bytes }
    }

    /// Whether the word at `address` is inside the window and aligned.
    pub fn contains(&self, address: u32) -> bool {
        match address.checked_sub(self.base) {
            Some(offset) => {
                address & 3 == 0 && offset.checked_add(4).is_some_and(|end| end <= self.bytes)
            }
            None => false,
        }
    }
}

impl Words for DdrWords {
    fn word(&self, address: u32) -> Option<u32> {
        if !self.contains(address) {
            return None;
        }
        // SAFETY: the address is aligned and inside the window the constructor was given, which is mapped memory.
        Some(unsafe { core::ptr::read_volatile(address as *const u32) })
    }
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

/// The most views [`views`] gives: more than a stack of the firmware holds, so that a damaged list ends.
const MOST_VIEWS: usize = 32;

/// The views of the stack of the Brain `brain` from the top down. It ends at the bottom of the stack, at a word that cannot be read and at a view without a vtable.
pub fn views<'a>(brain: u32, words: &'a impl Words) -> impl Iterator<Item = TopView> + 'a {
    let sentinel = brain
        .wrapping_add(offset_of!(ViewStackBrain, controller) as u32)
        .wrapping_add(offset_of!(ViewStackController, sentinel) as u32);
    let below = move |node: u32| {
        let next = words.word(node.wrapping_add(offset_of!(ViewStackNode, prev) as u32))?;
        (next != sentinel).then_some(next)
    };
    let mut node = if brain == 0 { None } else { below(sentinel) };
    core::iter::from_fn(move || {
        let at = node?;
        let view = words.word(at.wrapping_add(offset_of!(ViewStackNode, view) as u32))?;
        let class = words.word(view.wrapping_add(offset_of!(View, vptr) as u32))?;
        node = below(at);
        (class != 0).then_some(TopView { view, class })
    })
    .take(MOST_VIEWS)
}

#[cfg(test)]
mod tests;
