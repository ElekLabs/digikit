//! The module categories and the one table that names them.

/// What a module is for the user (the menu's display category; the module type the loader uses is separate).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    Machine,
    Fx,
    Lfo,
    Tool,
    Core,
    Unknown,
}

/// Every category, in display and sort order.
pub const ALL: [Category; 6] = [
    Category::Machine,
    Category::Fx,
    Category::Lfo,
    Category::Tool,
    Category::Core,
    Category::Unknown,
];

/// The one table: category -> filter word and short row tag.
const TABLE: [(&str, &str); 6] = [
    ("MACHINE", "SYN"),
    ("FX", "FX"),
    ("LFO", "LFO"),
    ("TOOL", "TOOL"),
    ("CORE", "CORE"),
    ("OTHER", "?"),
];

impl Category {
    pub(crate) const fn index(self) -> usize {
        self as usize
    }

    /// The word the filter bar and the kind label show.
    pub fn word(self) -> &'static str {
        TABLE[self.index()].0
    }

    /// The short tag at the right of a compact row.
    pub fn tag(self) -> &'static str {
        TABLE[self.index()].1
    }
}

/// A set of categories: the filter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CategorySet(u8);

impl CategorySet {
    pub const EMPTY: CategorySet = CategorySet(0);

    pub fn contains(self, c: Category) -> bool {
        self.0 & (1 << c.index()) != 0
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub(crate) fn toggled(self, c: Category) -> CategorySet {
        CategorySet(self.0 ^ (1 << c.index()))
    }

    pub(crate) fn only(c: Category) -> CategorySet {
        CategorySet(1 << c.index())
    }

    /// The text the filter bar shows: the words of the members joined by `+`, or `ALL` when empty.
    pub fn label(self) -> FilterLabel {
        let mut label = FilterLabel {
            buf: [0; FilterLabel::CAP],
            len: 0,
        };
        if self.is_empty() {
            label.push("ALL");
            return label;
        }
        for c in ALL.into_iter().filter(|c| self.contains(*c)) {
            if label.len > 0 {
                label.push("+");
            }
            label.push(c.word());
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
    // All six words and five separators: 7 + 2 + 3 + 4 + 4 + 5 + 5.
    const CAP: usize = 32;

    fn push(&mut self, s: &str) {
        self.buf[self.len..self.len + s.len()].copy_from_slice(s.as_bytes());
        self.len += s.len();
    }

    pub fn as_str(&self) -> &str {
        // Only `push` writes, and only ASCII from the table.
        core::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }
}
