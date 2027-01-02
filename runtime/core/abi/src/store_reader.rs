//! Leased access to a file in the digikit store, via the optional image info
//! table. The store owns the extent while a reader holds a lease.

use crate::core_api::CoreApi;
use dkrt_sdk::{DkrtStoreFile, E_READ};

const NAME: &[u8] = b"store_reader_info";
const MAGIC: u32 = 0x444b_5352;
const VERSION: u32 = 1;
const SECTOR_BYTES: usize = 512;

type Open = unsafe extern "C" fn(*const u8, *mut DkrtStoreFile) -> i32;
type Read = unsafe extern "C" fn(*const DkrtStoreFile, u32, u32, *mut u8) -> i32;
type Close = unsafe extern "C" fn(i32);

#[repr(C)]
struct Info {
    magic: u32,
    version: u32,
    open: Option<Open>,
    read: Option<Read>,
    close: Option<Close>,
}

#[derive(Clone, Copy)]
pub struct StoreReader {
    open: Open,
    read: Read,
    close: Close,
}

#[repr(align(16))]
pub struct Sector([u8; SECTOR_BYTES]);

impl Sector {
    pub const fn zeroed() -> Self {
        Self([0; SECTOR_BYTES])
    }

    pub fn bytes(&self) -> &[u8; SECTOR_BYTES] {
        &self.0
    }
}

/// Most sectors one `Lease::read_run` takes: 8 (4 KiB). A bigger run is fewer card commands (on a real card each command costs about 0.5 ms before its data, finding 126) and a longer hold of the store lock (about 0.25 ms of transfer for 4 KiB). The emulator shows no difference between 4 and 8 or any size: it moves no data in time, and the counting of the PCM costs the same for a byte whatever the run (measured: 0.44 ms for 4 KiB of PCM, 4 sectors take half). A run of 8 ends with status 0 on the Syntakt in the emulator for every window of an 80 s stereo file; the earlier report that 8 or 16 fail was not reproduced [O: a real card].
pub const RUN_SECTORS: usize = 8;

/// A buffer for a run of up to `RUN_SECTORS` sectors read at once: one card transaction for the run instead of one for each sector.
#[repr(align(16))]
pub struct Run([u8; RUN_SECTORS * SECTOR_BYTES]);

impl Run {
    pub const fn zeroed() -> Self {
        Self([0; RUN_SECTORS * SECTOR_BYTES])
    }

    pub fn bytes(&self) -> &[u8; RUN_SECTORS * SECTOR_BYTES] {
        &self.0
    }
}

/// A leased file as a value: what another task reads while the `Lease` is held, and the identity the store found it by (first sector,
/// size, content hash).
#[derive(Clone, Copy)]
pub struct FileRef {
    reader: StoreReader,
    first: u32,
    size: u32,
    sha: [u8; 32],
}

/// Most sectors one `FileRef::read_into` takes (64 KiB, the store's limit). The store lock is held for the whole read.
pub const BULK_SECTORS: usize = 128;

impl FileRef {
    pub fn size(&self) -> u32 {
        self.size
    }

    /// Is this the same committed file: its place, size and content hash?
    pub fn same(&self, other: &FileRef) -> bool {
        self.first == other.first && self.size == other.size && self.sha == other.sha
    }

    /// Whole sectors (1 to `BULK_SECTORS`) from `sector` on, in one call. The store asks for `dst` on a 16-byte border.
    pub fn read_into(&self, sector: u32, dst: &mut [u8]) -> Result<(), i32> {
        let count = dst.len() / SECTOR_BYTES;
        if !dst.len().is_multiple_of(SECTOR_BYTES) || count == 0 || count > BULK_SECTORS {
            return Err(dkrt_sdk::E_CONTRACT);
        }
        let file = DkrtStoreFile {
            first: self.first,
            size: self.size,
            sha: self.sha,
        };
        match unsafe { (self.reader.read)(&file, sector, count as u32, dst.as_mut_ptr()) } {
            0 => Ok(()),
            error => Err(error),
        }
    }
}

pub struct Lease {
    reader: StoreReader,
    id: i32,
    file: DkrtStoreFile,
}

impl StoreReader {
    /// # Safety
    /// A present image info entry must point to the table described by its
    /// magic and version. Use the reader from the task that owns card reads.
    pub unsafe fn from_info<C: CoreApi>(core: &C) -> Option<Self> {
        if cfg!(not(target_pointer_width = "32")) {
            return None;
        }
        Self::from_table(core.info(dkheader::name_hash_bytes(NAME)))
    }

    /// The reader of a `store_reader_info` table (null: none). `from_info` gives it the table of the image; a host test gives its own.
    ///
    /// # Safety
    /// A non-null `table` points to a table laid out as `store_reader_info` of the running target, valid for as long as the reader is used.
    pub unsafe fn from_table(table: *const u32) -> Option<Self> {
        if table.is_null() || table.read() != MAGIC || table.add(1).read() != VERSION {
            return None;
        }
        let info = &*table.cast::<Info>();
        Some(Self {
            open: info.open?,
            read: info.read?,
            close: info.close?,
        })
    }

    pub fn lease(&self, path: &core::ffi::CStr) -> Result<Lease, i32> {
        let mut file = DkrtStoreFile {
            first: 0,
            size: 0,
            sha: [0; 32],
        };
        let id = unsafe { (self.open)(path.as_ptr().cast(), &mut file) };
        if id > 0 {
            Ok(Lease {
                reader: *self,
                id,
                file,
            })
        } else if id == 0 {
            Err(E_READ)
        } else {
            Err(id)
        }
    }
}

impl Lease {
    pub fn size(&self) -> u32 {
        self.file.size
    }

    /// The leased file as a value; valid while this lease is held.
    pub fn file(&self) -> FileRef {
        FileRef {
            reader: self.reader,
            first: self.file.first,
            size: self.file.size,
            sha: self.file.sha,
        }
    }

    /// The content hash of the file the store keeps in its table (the first four bytes of the hash slot): another file at the same path has another one.
    pub fn hash(&self) -> u32 {
        u32::from_be_bytes([
            self.file.sha[0],
            self.file.sha[1],
            self.file.sha[2],
            self.file.sha[3],
        ])
    }

    /// `count` (1 to `RUN_SECTORS`) sectors from `sector` on, in one call; the bytes are at the start of `dst`. The store lock is held for the whole run, so a run is short.
    pub fn read_run(&self, sector: u32, count: usize, dst: &mut Run) -> Result<(), i32> {
        if count == 0 || count > RUN_SECTORS {
            return Err(dkrt_sdk::E_CONTRACT);
        }
        match unsafe { (self.reader.read)(&self.file, sector, count as u32, dst.0.as_mut_ptr()) } {
            0 => Ok(()),
            error => Err(error),
        }
    }

    pub fn read(&self, sector: u32, dst: &mut Sector) -> Result<(), i32> {
        match unsafe { (self.reader.read)(&self.file, sector, 1, dst.0.as_mut_ptr()) } {
            0 => Ok(()),
            error => Err(error),
        }
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        unsafe { (self.reader.close)(self.id) }
    }
}
