//! The machine list the firmware's list getter returns (RC4-3, RC4-4; Phase 2 lane B: one hook on the getter replaced the patches of its builder, the sort's rank hook and the copy).
//!
//! The getter returns a `std::vector<int>` of machine types, the order of the machine chooser: the stock order with every row of the registry inserted at its `position` (a
//! position above the length is the end; position `0xffff_ffff` is a gap row, a number nobody selected, which the list does not show), and a reserved row with no name (no module
//! has filled it) left out. The service's hook builds that order from the rows when the getter is called, so the list state of the service is nothing: no buffer, no rank pairs, no
//! patched operand. `order` is pure; `list` reads the rows and the stock order through the core's memory; `vector` fills the vector the getter returns.
pub mod image_table;
pub mod selection_view;
use dkrt_abi::mem::FwMem;

/// The most machine types the list holds: the registry's rows and the stock types (`[limits.max] machine_types` of sdk/sdk.toml).
pub const MAX_TYPES: usize = dkrt_sdk::limits::MACHINE_TYPES;
/// A row whose position is this one is a gap row: not listed.
pub const GAP: u32 = 0xffff_ffff;

/// The displayed order: `stock` with the type `first + k` inserted at `positions[k]` (clamped to the length so far); a gap row is left out. Writes the order to `list` (room for
/// `stock.len() + positions.len()` types) and returns its length.
pub fn order(stock: &[u32], positions: &[u32], first: u32, list: &mut [u32]) -> usize {
    let mut len = stock.len();
    list[..len].copy_from_slice(stock);
    for (k, &pos) in positions.iter().enumerate() {
        if pos == GAP {
            continue;
        }
        let at = (pos as usize).min(len);
        let mut i = len;
        while i > at {
            list[i] = list[i - 1];
            i -= 1;
        }
        list[at] = first + k as u32;
        len += 1;
    }
    len
}

/// The registry words the list needs, as the bound table `DKRT_MF_TAB` holds them: the stock order (`first` words at `stock`), the registry rows (`count` of them from type `first`, at
/// `rows`, `row_size` bytes each, the position at byte `o_pos`, the name pointer at byte `o_name`) and the reserved types (`dyn0`, `dyn_n`), whose rows are in the list only once a
/// module has given them a name.
#[derive(Clone, Copy)]
pub struct MachineList {
    stock: u32,
    first: u32,
    count: u32,
    rows: u32,
    row_size: u32,
    o_pos: u32,
    dyn0: u32,
    dyn_n: u32,
    o_name: u32,
}

impl MachineList {
    /// The words of the bound table `DKRT_MF_TAB`.
    ///
    /// # Safety
    /// `bind` has run.
    pub unsafe fn bound() -> MachineList {
        let t = core::ptr::addr_of!(crate::machine_list::image_table::DKRT_MF_TAB) as *const u32;
        let word = |i: usize| core::ptr::read_volatile(t.add(i));
        MachineList {
            stock: word(crate::machine_list::image_table::w::LIST_STOCK),
            first: word(crate::machine_list::image_table::w::FIRST),
            count: word(crate::machine_list::image_table::w::COUNT),
            rows: word(crate::machine_list::image_table::w::ROWS),
            row_size: word(crate::machine_list::image_table::w::ROW_SIZE),
            o_pos: word(crate::machine_list::image_table::w::O_POS),
            dyn0: word(crate::machine_list::image_table::w::DYN0),
            dyn_n: word(crate::machine_list::image_table::w::DYN_N),
            o_name: word(crate::machine_list::image_table::w::O_NAME),
        }
    }

    /// The image gives a stock order and a registry that fits the list.
    pub fn usable(&self) -> bool {
        self.stock != 0 && (self.first + self.count) as usize <= MAX_TYPES
    }

    /// Bytes of the longest list: 4 for each of the registry's types and the stock ones.
    pub fn most_bytes(&self) -> u32 {
        4 * MAX_TYPES as u32
    }

    /// Writes the types of the list at `dest` (room for `most_bytes`), one word each, and returns how many: the stock order with the rows by position, without the reserved rows that
    /// have no name. Nothing when the image gives no stock order or a registry that does not fit.
    ///
    /// # Safety
    /// `stock` is the address of `first` words, `rows` of `count` rows of `row_size` bytes, and `dest` has room for the list.
    pub unsafe fn list(&self, m: &impl FwMem, dest: u32) -> u32 {
        let (first, count) = (self.first as usize, self.count as usize);
        if !self.usable() {
            return 0;
        }
        let mut stock = [0u32; MAX_TYPES];
        let mut pos = [0u32; MAX_TYPES];
        for (i, w) in stock[..first].iter_mut().enumerate() {
            *w = m.rd(self.stock + 4 * i as u32);
        }
        for (k, w) in pos[..count].iter_mut().enumerate() {
            *w = m.rd(self.rows + k as u32 * self.row_size + self.o_pos);
        }
        let mut listed = [0u32; MAX_TYPES];
        let n = order(&stock[..first], &pos[..count], self.first, &mut listed);
        let mut out = 0;
        for &ty in &listed[..n] {
            if ty.wrapping_sub(self.dyn0) < self.dyn_n {
                // a reserved row with an empty name is free: leave the type out. A vacated reserved row holds the vacant value of the table, the gap row, whose name word is the
                // pointer at the empty string (never 0: the platform tables test `the_boot_rows_of_machine_types_...` pins it), so the byte read below is the string's terminator
                let row = self.rows + (ty - self.first) * self.row_size;
                let name = m.rd(row + self.o_name);
                if name == 0 || m.rd8(name) == 0 {
                    continue;
                }
            }
            m.wr(dest + 4 * out, ty);
            out += 1;
        }
        out
    }

    /// Fills the vector the getter returns (`slot`: `begin`, `end`, `cap` words): a buffer from the firmware's allocator (`alloc(bytes)`, 0 when it has no memory), which the caller
    /// frees with the firmware's operator delete, and the list in it. An empty vector when the allocator gives nothing.
    ///
    /// # Safety
    /// `slot` is the vector the getter was asked to fill; as for `list`.
    pub unsafe fn vector(&self, m: &impl FwMem, slot: u32, alloc: impl FnOnce(u32) -> u32) {
        let begin = alloc(self.most_bytes());
        let (end, cap) = if begin == 0 {
            (0, 0)
        } else {
            (begin + 4 * self.list(m, begin), begin + self.most_bytes())
        };
        m.wr(slot, begin);
        m.wr(slot + 4, end);
        m.wr(slot + 8, cap);
    }
}

#[cfg(test)]
mod tests;
