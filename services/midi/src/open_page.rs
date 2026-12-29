//! [`open_page`]: whether a parameter page is open and which view it is, from the classes on the firmware's view stack (finding 250).

/// The page among `views`, the view and class of each entry of the stack from the top down. It is open when the view on top has the class `cover`, the view that stays
/// on top of the screen: everything that opens over a page (a menu, a popup, a list, a prompt, a module's view) is pushed above it. The page is then the first view
/// from there whose class `is_page` accepts.
pub fn open_page(
    mut views: impl Iterator<Item = (u32, u32)>,
    cover: u32,
    mut is_page: impl FnMut(u32) -> bool,
) -> Option<u32> {
    views.next().filter(|&(_, class)| class == cover)?;
    views
        .find(|&(_, class)| is_page(class))
        .map(|(view, _)| view)
}

/// The most base classes followed from a class.
const BASES: usize = 6;

/// Whether the class with the vtable pointer `class` is, or derives from, the class of `base`: the chain of GCC typeinfo objects (the typeinfo is the word before the
/// vtable, the base of a single base class is its third word). `word` gives `None` for an address that must not be read.
pub fn derives(class: u32, base: u32, word: impl Fn(u32) -> Option<u32>) -> bool {
    let info = |vptr: u32| word(vptr.wrapping_sub(4));
    let Some(target) = info(base) else {
        return false;
    };
    let mut at = info(class);
    let mut i = 0;
    while let Some(info) = at.filter(|_| i < BASES) {
        if info == target {
            return true;
        }
        at = word(info.wrapping_add(8));
        i += 1;
    }
    false
}

#[cfg(test)]
mod tests;
