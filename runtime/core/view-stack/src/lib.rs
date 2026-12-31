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

    /// The word, 0 for an address that must not be read: for a walk that ends on 0 whatever the reason.
    fn word_or_zero(&self, address: u32) -> u32 {
        self.word(address).unwrap_or(0)
    }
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

    /// As [`word`](Words::word) without the `Option`: one copy, a fraction of its bytes at each call.
    #[inline(never)]
    fn word_or_zero(&self, address: u32) -> u32 {
        let offset = address.wrapping_sub(self.base);
        if address & 3 != 0 || offset >= self.bytes.saturating_sub(3) {
            return 0;
        }
        // SAFETY: as `word`: aligned and inside the window.
        unsafe { core::ptr::read_volatile(address as *const u32) }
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

/// The name of every view that core/ui makes for a module (`runtime/platform/ui/src/module_views.c` gives it to the stock `View` constructor, which keeps it at +0x28).
const MODULE_VIEW_NAME: &[u8] = b"dkview\0";

/// Whether `view` is an overlay of a module: a view of ours that is not opaque. It is drawn over the screen below it and passes every key on, so the screen below is
/// still the one the user has. A full page of a module (opaque) and every view of the firmware are not. When the view pool is on the card, it answers this question.
pub fn is_module_overlay(view: u32, words: &impl Words) -> bool {
    let flags = offset_of!(View, dirty) as u32;
    let opaque = (offset_of!(View, opaque) as u32 - flags) as usize;
    view != 0
        && words.word_or_zero(view.wrapping_add(flags)).to_be_bytes()[opaque] == 0
        && names(
            words.word_or_zero(view.wrapping_add(offset_of!(View, name) as u32)),
            MODULE_VIEW_NAME,
            words,
        )
}

/// Whether the text at `address`, which need not be on a word, is `text`.
fn names(address: u32, text: &[u8], words: &impl Words) -> bool {
    address != 0
        && text
            .iter()
            .zip(address..)
            .all(|(&c, at)| words.word_or_zero(at & !3).to_be_bytes()[(at & 3) as usize] == c)
}

/// The most views [`view_under`] looks at: more than a stack of the firmware holds, so that a damaged list ends.
const MOST_VIEWS: usize = 32;
/// The most base classes [`view_under`] follows from a class.
const BASES: usize = 6;

/// The view that the user sees: the one right below the view of the class `cover`, when that is on top; 0 for none. The overlays of modules
/// ([`is_module_overlay`]) at the top of the stack do not count. A question of the firmware that is open is this view.
pub fn view_below_cover(brain: u32, words: &impl Words, cover: u32) -> u32 {
    let (mut node, sentinel) = under_overlays(brain, words);
    let held = offset_of!(ViewStackNode, view) as u32;
    let class_of =
        |view: u32| words.word_or_zero(view.wrapping_add(offset_of!(View, vptr) as u32));
    if brain == 0 || class_of(words.word_or_zero(node.wrapping_add(held))) != cover {
        return 0;
    }
    node = words.word_or_zero(node.wrapping_add(offset_of!(ViewStackNode, prev) as u32));
    if node == sentinel {
        return 0;
    }
    words.word_or_zero(node.wrapping_add(held))
}

/// The node of the first view from the top that is no module's overlay, and the list's sentinel.
fn under_overlays(brain: u32, words: &impl Words) -> (u32, u32) {
    let sentinel = brain
        .wrapping_add(offset_of!(ViewStackBrain, controller) as u32)
        .wrapping_add(offset_of!(ViewStackController, sentinel) as u32);
    let prev = offset_of!(ViewStackNode, prev) as u32;
    let held = offset_of!(ViewStackNode, view) as u32;
    let mut node = words.word_or_zero(sentinel.wrapping_add(prev));
    for _ in 1..MOST_VIEWS {
        if node == sentinel
            || !is_module_overlay(words.word_or_zero(node.wrapping_add(held)), words)
        {
            break;
        }
        node = words.word_or_zero(node.wrapping_add(prev));
    }
    (node, sentinel)
}

/// The first view below the top that is, or derives from, the class of `base`, when the view on top has the class `cover`; 0 for none. The overlays of modules
/// ([`is_module_overlay`]) at the top of the stack do not count: the top is the first view below them. That is every view of a module that is not opaque, also one
/// that takes input, such as a side panel.
///
/// Above the unit tests here, the device test of the MIDI mappings module proves it: it opens a real overlay (the header of LEARN) over a parameter page and the midi
/// service, which asks this function, takes the press of a knob. A class is a view's vtable
/// pointer. Derivation is read from GCC's typeinfo objects: the word before a vtable is its typeinfo, and the third word of a typeinfo with one base is that base.
///
/// The view that stays on top of the screen is the cover: whatever opens over a page (a menu, a popup, a list, a prompt, a module's view) is pushed above it, so a
/// view under it is what the user sees (finding 250).
pub fn view_under(brain: u32, words: &impl Words, cover: u32, base: u32) -> u32 {
    let read = |at: u32| words.word_or_zero(at);
    let prev = offset_of!(ViewStackNode, prev) as u32;
    let held = offset_of!(ViewStackNode, view) as u32;
    let class_of = |view: u32| read(view.wrapping_add(offset_of!(View, vptr) as u32));
    let wanted = read(base.wrapping_sub(4));
    if brain == 0 || wanted == 0 {
        return 0;
    }
    let (mut node, sentinel) = under_overlays(brain, words);
    if class_of(read(node.wrapping_add(held))) != cover {
        return 0;
    }
    for _ in 1..MOST_VIEWS {
        node = read(node.wrapping_add(prev));
        if node == 0 || node == sentinel {
            break;
        }
        let view = read(node.wrapping_add(held));
        let class = class_of(view);
        if class == 0 {
            break;
        }
        let mut info = read(class.wrapping_sub(4));
        for _ in 0..BASES {
            if info == 0 {
                break;
            }
            if info == wanted {
                return view;
            }
            info = read(info.wrapping_add(8));
        }
    }
    0
}

#[cfg(test)]
mod tests;
