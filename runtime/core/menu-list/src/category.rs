//! The module categories as the list sees them: a declared value (`sdk/decl` `[[limits.format.module_category]]`, `dkheader::category`) with the words the one dictionary gives it.

use dkheader::category;

/// What a module is for the user (the menu's display category; the module type the loader uses is separate). A declared `dkheader::category` value; its words and its place in the display order come from the generated dictionary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Category(u8);

impl Category {
    /// The category of a header's value, or none for a value `sdk/decl` does not declare.
    pub fn of(value: u8) -> Option<Category> {
        category::row(value).map(|r| Category(r.1))
    }

    /// The category of no group of its own.
    pub const OTHER: Category = Category(category::OTHER);

    /// The declared value.
    pub fn value(self) -> u8 {
        self.0
    }

    /// The place in the display and sort order (the order of the declaration).
    pub(crate) fn rank(self) -> usize {
        category::ROWS
            .iter()
            .position(|r| r.1 == self.0)
            .unwrap_or(category::ROWS.len())
    }

    /// The word the filter bar and the kind label show.
    pub fn word(self) -> &'static str {
        category::word(self.0).unwrap_or("?")
    }

    /// The short tag at the right of a compact row.
    pub fn tag(self) -> &'static str {
        category::tag(self.0).unwrap_or("?")
    }
}

/// A set of categories: the filter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CategorySet(u32);

impl CategorySet {
    pub const EMPTY: CategorySet = CategorySet(0);

    pub fn contains(self, c: Category) -> bool {
        self.0 & (1 << c.0) != 0
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub(crate) fn toggled(self, c: Category) -> CategorySet {
        CategorySet(self.0 ^ (1 << c.0))
    }

    pub(crate) fn only(c: Category) -> CategorySet {
        CategorySet(1 << c.0)
    }

    /// The text the filter bar shows: the words of the members, in display order, joined by `+`, or `ALL` when empty.
    pub fn label(self) -> FilterLabel {
        let mut label = FilterLabel {
            buf: [0; FilterLabel::CAP],
            len: 0,
        };
        if self.is_empty() {
            label.push("ALL");
            return label;
        }
        for r in category::ROWS.iter().filter(|r| self.0 & (1 << r.1) != 0) {
            if label.len > 0 {
                label.push("+");
            }
            label.push(r.2);
        }
        label
    }
}

/// A filter label in a fixed buffer.
#[derive(Clone, Copy, Debug)]
pub struct FilterLabel {
    buf: [u8; FilterLabel::CAP],
    len: usize,
}

impl FilterLabel {
    /// Every word and a separator between each two.
    const CAP: usize = {
        let mut n = category::ROWS.len() - 1;
        let mut i = 0;
        while i < category::ROWS.len() {
            n += category::ROWS[i].2.len();
            i += 1;
        }
        n
    };

    fn push(&mut self, s: &str) {
        self.buf[self.len..self.len + s.len()].copy_from_slice(s.as_bytes());
        self.len += s.len();
    }

    pub fn as_str(&self) -> &str {
        // Only `push` writes, and only the ASCII of the declaration (checked at `patchkit gen`).
        core::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }
}
