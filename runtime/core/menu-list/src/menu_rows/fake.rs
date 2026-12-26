//! [`FakeMenuRows`]: a registry held in memory, for the tests and the stories; never linked into the runtime.

use super::{MenuRowKey, MenuRows};
use crate::{root, RowText};
use core::cell::Cell;
use dkrt_sdk::{E_NOT_FOUND, OK};

/// One more than the root takes, so that a test can show the limit.
const ROOM: usize = root::MODULE_ROWS + 1;

#[derive(Clone, Copy)]
struct FakeRow {
    key: MenuRowKey,
    text: RowText<{ root::TEXT_BYTES }>,
}

const NO_ROW: FakeRow = FakeRow {
    key: MenuRowKey::new(0, 0),
    text: RowText::EMPTY,
};

/// Rows in load order. A row's path hash is the number [`FakeMenuRows::add`] gave.
pub struct FakeMenuRows {
    rows: [FakeRow; ROOM],
    count: usize,
    added: u32,
    revision: u32,
    refusal: i32,
    opens: Cell<u32>,
    opened: Cell<u32>,
}

impl FakeMenuRows {
    pub const fn new() -> FakeMenuRows {
        FakeMenuRows {
            rows: [NO_ROW; ROOM],
            count: 0,
            added: 0,
            revision: 0,
            refusal: OK,
            opens: Cell::new(0),
            opened: Cell::new(0),
        }
    }

    /// Publishes a row; returns its path hash.
    pub fn add(&mut self, text: &str) -> u32 {
        self.added += 1;
        let mut row = FakeRow {
            key: MenuRowKey::new(self.added, 1),
            ..NO_ROW
        };
        row.text.out().put(text);
        self.rows[self.count] = row;
        self.count += 1;
        self.revision += 1;
        self.added
    }

    fn find(&self, path: u32) -> Option<usize> {
        self.rows[..self.count]
            .iter()
            .position(|r| r.key.path() == path)
    }

    /// Withdraws the row of `path`.
    pub fn remove(&mut self, path: u32) {
        if let Some(at) = self.find(path) {
            self.rows.copy_within(at + 1..self.count, at);
            self.count -= 1;
            self.revision += 1;
        }
    }

    /// The module of `path` was loaded again: a new generation.
    pub fn reload(&mut self, path: u32) {
        if let Some(at) = self.find(path) {
            let key = self.rows[at].key;
            self.rows[at].key = MenuRowKey::new(path, key.generation + 1);
            self.revision += 1;
        }
    }

    /// What `open` answers for a row that is there.
    pub fn refuse(&mut self, code: i32) {
        self.refusal = code;
    }

    /// How many pages opened.
    pub fn opens(&self) -> u32 {
        self.opens.get()
    }

    /// The path hash of the page that opened last, 0 for none.
    pub fn opened(&self) -> u32 {
        self.opened.get()
    }
}

impl Default for FakeMenuRows {
    fn default() -> Self {
        FakeMenuRows::new()
    }
}

impl MenuRows for FakeMenuRows {
    fn count(&self) -> usize {
        self.count
    }

    fn row(&self, i: usize, text: &mut RowText<{ root::TEXT_BYTES }>) -> Option<MenuRowKey> {
        let row = self.rows[..self.count].get(i)?;
        *text = row.text;
        Some(row.key)
    }

    fn open(&self, key: MenuRowKey) -> i32 {
        if !self.rows[..self.count].iter().any(|r| r.key == key) {
            return E_NOT_FOUND;
        }
        if self.refusal == OK {
            self.opens.set(self.opens.get() + 1);
            self.opened.set(key.path());
        }
        self.refusal
    }

    fn revision(&self) -> u32 {
        self.revision
    }
}
