//! `PathList`: the paths of one selection in one block of the arena, as the card holds them: the first `SEL_V1_PATHS` as the head record has them, then the tail file's image. The
//! same block serves the draft that is being written, the boot's view of a long selection and a read of the saved one. It is taken from the top of the arena (`alloc_tail`) when the
//! first path comes, and goes back when the list drops: a list of no path holds nothing.

use super::tail_file::TailFile;
use crate::arena;
use dkrt_abi::dev_addr::DevAddr;
use dkrt_sdk::sel::{Record, TailRef};
use dkrt_sdk::sel_tail::{Tail, TAIL_CEIL};
use dkrt_sdk::{E_FORMAT, E_NOMEM, E_SEL_COUNT, E_SEL_PATH, SEL_CEIL, SEL_PATH, SEL_V1_PATHS};

/// Bytes of the head's paths at the start of the block (a multiple of 16: the tail's image after it is 16-byte aligned, as the card write needs).
const HEAD_BYTES: usize = SEL_V1_PATHS * SEL_PATH;
/// Bytes of the block: the head's paths and the largest tail file.
const LIST_BYTES: usize = HEAD_BYTES + Tail::bytes(TAIL_CEIL);
const _: () = assert!(HEAD_BYTES % 16 == 0 && SEL_CEIL == SEL_V1_PATHS + TAIL_CEIL);

pub(crate) struct PathList {
    block: DevAddr,
    count: usize,
}

impl PathList {
    /// A list of no path (no memory taken).
    pub(crate) const fn empty() -> PathList {
        PathList { block: DevAddr::NULL, count: 0 }
    }

    pub(crate) fn count(&self) -> usize {
        self.count
    }

    unsafe fn bytes(&mut self) -> &mut [u8] {
        core::slice::from_raw_parts_mut(self.block.ptr::<u8>(), LIST_BYTES)
    }

    /// The block, taken on the first path.
    unsafe fn take_block(&mut self) -> Result<(), i32> {
        if !self.block.is_null() {
            return Ok(());
        }
        let a = arena::alloc_tail(LIST_BYTES as u32);
        if a.is_null() {
            return Err(E_NOMEM);
        }
        self.block = a;
        // the head's paths past the count read as zero (a record that names fewer paths than it holds)
        self.bytes()[..HEAD_BYTES].fill(0);
        Ok(())
    }

    /// Where path `k` is in the block.
    fn at(k: usize) -> usize {
        if k < SEL_V1_PATHS {
            k * SEL_PATH
        } else {
            HEAD_BYTES + Tail::path_at(k - SEL_V1_PATHS)
        }
    }

    /// Path `k`, NUL padded; `None` at or past the count.
    pub(crate) unsafe fn path(&self, k: usize) -> Option<&[u8; SEL_PATH]> {
        if k >= self.count {
            return None;
        }
        let at = Self::at(k);
        Some(&*(self.block.ptr::<u8>().add(at) as *const [u8; SEL_PATH]))
    }

    /// Where the first path past the head's is (the paths of the tail follow each other, `SEL_PATH` bytes apart); null for a list with no block.
    pub(crate) fn tail_base(&self) -> *const u8 {
        if self.block.is_null() {
            core::ptr::null()
        } else {
            unsafe { self.block.ptr::<u8>().add(Self::at(SEL_V1_PATHS)) as *const u8 }
        }
    }

    /// Whether `path` (without its NUL) is in the list.
    pub(crate) unsafe fn contains(&self, path: &[u8]) -> bool {
        (0..self.count).any(|k| {
            self.path(k).is_some_and(|p| p[..path.len()] == *path && p[path.len()] == 0)
        })
    }

    /// Add `path` (no NUL): `E_SEL_PATH` when it is empty, too long or holds a byte outside the printable ASCII of a store path, `E_SEL_COUNT` at the ceiling, `E_NOMEM` when the arena has
    /// no block. Nothing changes on an error.
    pub(crate) unsafe fn push(&mut self, path: &[u8]) -> Result<(), i32> {
        if path.is_empty() || path.len() >= SEL_PATH || !path.iter().all(|c| (0x21..0x7f).contains(c)) {
            return Err(E_SEL_PATH);
        }
        if self.count >= SEL_CEIL {
            return Err(E_SEL_COUNT);
        }
        self.take_block()?;
        let at = Self::at(self.count);
        let slot = &mut self.bytes()[at..at + SEL_PATH];
        slot.fill(0);
        slot[..path.len()].copy_from_slice(path);
        self.count += 1;
        Ok(())
    }

    /// The first `SEL_V1_PATHS` paths as the head record holds them, for `Record`: the block's first bytes, or zeros for a list with no block.
    pub(crate) unsafe fn head_paths(&self) -> &[[u8; SEL_PATH]; SEL_V1_PATHS] {
        const NONE: [[u8; SEL_PATH]; SEL_V1_PATHS] = [[0; SEL_PATH]; SEL_V1_PATHS];
        if self.block.is_null() {
            &NONE
        } else {
            &*(self.block.ptr::<u8>() as *const [[u8; SEL_PATH]; SEL_V1_PATHS])
        }
    }

    /// The paths past the head's, finished as a tail file for `slot`: the image's bytes and the reference the head names it with. `None` for a list the head holds whole.
    pub(crate) unsafe fn seal_tail(&mut self, slot: u32) -> Option<(TailRef, *mut u8, usize)> {
        if self.count <= SEL_V1_PATHS {
            return None;
        }
        let n = self.count - SEL_V1_PATHS;
        let image = &mut self.bytes()[HEAD_BYTES..];
        let r = Tail::seal(image, n, slot);
        Some((r, image.as_mut_ptr(), Tail::bytes(n)))
    }

    /// The list of the paths `head` holds (copied) and, when it names a tail, the tail's: the file is read into the block and checked against the head's tag. `Err` is the code that
    /// kept the tail out (`E_NOT_FOUND`, `E_FORMAT`, `E_BUSY`, ...) or `E_NOMEM`; for a head with a tail the list then holds the head's paths only (`count` is `head.count`). A record
    /// that names more paths than it holds is not read.
    pub(crate) unsafe fn of_record(head: &Record) -> (PathList, Result<(), i32>) {
        let mut list = PathList::empty();
        let n = (head.count as usize).min(SEL_V1_PATHS);
        for k in 0..n {
            let len = head.paths[k].iter().position(|&c| c == 0).unwrap_or(SEL_PATH);
            if let Err(e) = list.push(&head.paths[k][..len]) {
                return (list, Err(e));
            }
        }
        let status = match head.tail_ref() {
            Some(t) if n == SEL_V1_PATHS => list.read_tail(t),
            Some(_) => Err(E_FORMAT),
            None => Ok(()),
        };
        (list, status)
    }

    unsafe fn read_tail(&mut self, t: TailRef) -> Result<(), i32> {
        let image = &mut self.bytes()[HEAD_BYTES..];
        let len = TailFile::read(t.slot, image.as_mut_ptr(), image.len())?;
        let found = Tail::decode(&image[..len], t.tag).ok_or(E_FORMAT)?.count();
        self.count = SEL_V1_PATHS + found;
        Ok(())
    }
}

impl Drop for PathList {
    fn drop(&mut self) {
        if !self.block.is_null() {
            unsafe { arena::free(self.block) };
        }
    }
}

#[cfg(test)]
mod tests;
