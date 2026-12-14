//! Rows that the loader builds at boot instead of the image storing them.
//!
//! A section of appended rows holds runs of identical rows: the free rows of a reservation and the gap row behind it. The image keeps the
//! first row of each run; the rest is a zeroed hole in the expansion segment, and a fill record after the segment tells the loader to copy
//! the row before the hole over it (`core/expansion`, `pk_loader`). The chain is read by [`Seg`]'s two readers, so tools that view the
//! image as memory see the rows as the loader leaves them.

/// The chain's marker for a fill record (`len` word): `[0xfffffffe][dest][row bytes][hole bytes]`.
pub const FILL_MARK: u32 = 0xffff_fffe;
/// The chain's end marker.
pub const END_MARK: u32 = u32::MAX;

/// A run is only worth a hole when it saves more than its two headers (a data segment's 12 bytes, a fill record's 16) and the loader work.
const MIN_SAVING: usize = 64;

/// One entry of the segment chain.
pub enum Seg {
    /// Copy `payload` to `dest`, then zero `bss` bytes behind it.
    Data {
        dest: u64,
        payload: Vec<u8>,
        bss: u64,
    },
    /// Fill the `bytes` at `dest` with the `row` bytes before `dest`, repeated.
    Fill { dest: u64, row: u64, bytes: u64 },
}

impl Seg {
    /// A plain segment.
    pub fn data(dest: u64, payload: Vec<u8>, bss: u64) -> Seg {
        Seg::Data { dest, payload, bss }
    }

    /// The chain bytes of this entry.
    pub fn encode(&self, out: &mut Vec<u8>) {
        let word = |out: &mut Vec<u8>, v: u64| out.extend_from_slice(&(v as u32).to_be_bytes());
        match self {
            Seg::Data { dest, payload, bss } => {
                word(out, payload.len() as u64);
                word(out, *dest);
                word(out, *bss);
                out.extend_from_slice(payload);
            }
            Seg::Fill { dest, row, bytes } => {
                word(out, u64::from(FILL_MARK));
                word(out, *dest);
                word(out, *row);
                word(out, *bytes);
            }
        }
    }
}

/// The chain entries that store the rows at `addr` (`image`; the rows of `row` bytes start `rows_from` bytes in) with every long run of
/// identical rows kept as one row and a fill record. Rows that are not a multiple of 4 bytes, or not aligned, stay whole.
pub fn split(addr: u64, image: &[u8], rows_from: usize, row: usize) -> Vec<Seg> {
    let whole = || vec![Seg::data(addr, image.to_vec(), 0)];
    if row == 0
        || !row.is_multiple_of(4)
        || !(addr as usize + rows_from).is_multiple_of(4)
        || rows_from > image.len()
    {
        return whole();
    }
    let rows = (image.len() - rows_from) / row;
    let at = |k: usize| &image[rows_from + k * row..rows_from + (k + 1) * row];
    let mut out = vec![];
    let mut kept = 0; // image bytes already in an entry
    let mut k = 0;
    while k < rows {
        let mut end = k + 1;
        while end < rows && at(end) == at(k) {
            end += 1;
        }
        if (end - k - 1) * row > MIN_SAVING {
            let hole_at = rows_from + (k + 1) * row;
            let hole = (end - k - 1) * row;
            out.push(Seg::data(
                addr + kept as u64,
                image[kept..hole_at].to_vec(),
                hole as u64,
            ));
            out.push(Seg::Fill {
                dest: addr + hole_at as u64,
                row: row as u64,
                bytes: hole as u64,
            });
            kept = hole_at + hole;
        }
        k = end;
    }
    if kept < image.len() || out.is_empty() {
        out.push(Seg::data(addr + kept as u64, image[kept..].to_vec(), 0));
    }
    out
}

/// Fill `bytes` at `dest` of `mem` (a byte view of the run's memory) with the `row` bytes before it, as the loader does.
pub fn fill_in_place(mem: &mut [u8], row: usize, bytes: usize) {
    for i in 0..bytes {
        mem[row + i] = mem[i];
    }
}

#[cfg(test)]
mod tests;
