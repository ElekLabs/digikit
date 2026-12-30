//! Which members are in one block so far.

pub(super) struct Blocks {
    parent: Vec<usize>,
    size: Vec<usize>,
}

impl Blocks {
    /// Each member alone.
    pub(super) fn new(count: usize) -> Self {
        Self {
            parent: (0..count).collect(),
            size: vec![1; count],
        }
    }

    /// The member that stands for the block of `member`: the lowest of them.
    pub(super) fn of(&mut self, member: usize) -> usize {
        let mut at = member;
        while self.parent[at] != at {
            self.parent[at] = self.parent[self.parent[at]];
            at = self.parent[at];
        }
        at
    }

    pub(super) fn size(&mut self, member: usize) -> usize {
        let block = self.of(member);
        self.size[block]
    }

    pub(super) fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.of(a), self.of(b));
        if a == b {
            return;
        }
        let (low, high) = (a.min(b), a.max(b));
        self.parent[high] = low;
        self.size[low] += self.size[high];
    }
}
