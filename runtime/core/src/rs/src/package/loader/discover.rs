//! Find the service providers of a boot (docs/plans/runtime-and-services.md section 13.2): the hard needs of the selection that no runtime service meets are
//! looked up as `services/<name>.dks` in the store. NEEDS carries only the hash of a service name, so the boot lists `services/` once and matches
//! `name_hash_bytes(stem)` of each file against the needs. A provider found adds its own hard needs to the search (transitively), up to `PROVIDER_MAX` providers.
//!
//! The port file is the one provider that is no service file: a need of `port` (`PORT_NAME`) is met by the file of `ports/` whose `FW` item equals the image's `fw_id`
//! (the name of the file does not matter, and the other port files are not read further). No such file: the need stays unmet and the planner refuses its dependents.
//!
//! The listing and the file read are the runtime's own (`Cards`: `store::list` with the prefix `services/`, and `Images::stage`, the read that loads a module),
//! so the search links no code of its own for the card. Nothing is allocated: the candidates, the search list and the result are fixed arrays. A provider is
//! checked in this order, and the first failure skips the file (the planner then reports the need as missing): the file's header and role word, the header
//! table range, the table walk and its parse.
use super::role::role_ok;
use super::TABLE_MAX;
use super::{Images, Staged};
use dkheader::{name_hash, name_hash_bytes, tag, PackageHeader};
use dkrt_sdk::{DkrtStoreEntry, PROVIDER_MAX};

/// Whether service name hash `h` is one the runtime provides itself (the `runtime` floor and the services of the image): a need of it is no provider's to meet,
/// and a provider file cannot take the name. The services that have handle types in the SDK but are service files (`fx`) are not here.
pub(crate) fn is_runtime_service(h: u32) -> bool {
    if h == name_hash("runtime") {
        return true;
    }
    let mut k = 0;
    while k < dkrt_sdk::records::HANDLE_SERVICES.len() {
        if name_hash(dkrt_sdk::records::HANDLE_SERVICES[k]) == h {
            return true;
        }
        k += 1;
    }
    false
}

/// The folder of the provider files in the store root, and the file extension.
pub(crate) const DIR: &[u8] = b"services/";
const EXT: &[u8] = b".dks";
/// The name a port file provides (`PROVIDES`), and the folder and extension of its files.
pub const PORT_NAME: &[u8] = b"port";
const PORT_DIR: &[u8] = b"ports/";
const PORT_EXT: &[u8] = b".dkport";
/// Longest file stem the search considers (50: `services/<stem>.dks` and its NUL fit the 64 bytes of a selection path), and the longest path it builds.
const STEM_MAX: usize = 50;
pub const PATH_CAP: usize = DIR.len() + STEM_MAX + EXT.len();
/// Most `.dks` files of the folder the search remembers. A folder with more `.dks` files sets `Found::truncated`; the files past the limit are not looked at. `truncated` is also
/// set when every provider slot (`PROVIDER_MAX`) is taken and a need is left unsearched, or the port file has no slot: `find_providers` logs it (`E_PLAN_FIT`).
pub(crate) const CAND_MAX: usize = 32;
/// Most service hashes the search keeps. Distinct non-runtime needs beyond the provider slots can never all be met; 4 times `PROVIDER_MAX` leaves room for
/// needs of refused or unmatched services. A need past the limit sets `Found::truncated`.
const WANT_MAX: usize = 4 * PROVIDER_MAX;

/// The causes of `Found::truncated` (a set of bits): the provider table has no slot left for a service or the port file, the folder has more files than `CAND_MAX`,
/// the search list has no room for a need (`WANT_MAX`). Each has its own text in the provider log (`Loader::find_providers`).
pub const TRUNC_TABLE: u8 = 1;
pub const TRUNC_FILES: u8 = 2;
pub const TRUNC_NEEDS: u8 = 4;

/// What the search needs of the card: the runtime's store listing (`prefix` NUL-terminated, files only, in path order) and the read of one whole file into
/// the staging buffer. Every `Images` is one (the real one lists and reads the store; the fakes of the host tests list and read a map).
pub trait Cards {
    unsafe fn list(&mut self, prefix: *const u8, out: *mut DkrtStoreEntry, max: u32) -> i32;
    unsafe fn stage(&mut self, path: *const u8) -> Result<Staged, i32>;
}

impl<M: Images> Cards for M {
    unsafe fn list(&mut self, prefix: *const u8, out: *mut DkrtStoreEntry, max: u32) -> i32 {
        Images::list(self, prefix, out, max)
    }
    unsafe fn stage(&mut self, path: *const u8) -> Result<Staged, i32> {
        Images::stage(self, path)
    }
}

/// The providers found: for provider `k`, its store path and its header table (the bytes the planner parses).
pub struct Found {
    pub n: usize,
    /// The limits of the search that were passed (`TRUNC_*` bits: no provider slot left, more `.dks` files than `CAND_MAX`, more needs than `WANT_MAX`): a provider may be missing from the result.
    pub truncated: u8,
    /// The store was busy (`E_BUSY`) at a listing or a file read of the last search: the result may lack providers that are on the card.
    pub busy: bool,
    // the search's work arrays live here, not on the boot thread's stack: the files of the folder and whether each is taken, and the service hashes searched for
    cands: [DkrtStoreEntry; CAND_MAX + 1],
    c_used: [bool; CAND_MAX],
    search: [u32; WANT_MAX],
    pub path_len: [usize; PROVIDER_MAX],
    pub paths: [[u8; PATH_CAP]; PROVIDER_MAX],
    pub table_len: [usize; PROVIDER_MAX],
    pub tables: [[u8; TABLE_MAX]; PROVIDER_MAX],
    /// The relay sites of the found port file that take many owners (the chain and all policies): the hook name hash and the owners it takes. The planner's copy of the port table has no
    /// `SITES`, and the ledger needs the capacity of a site's platform pool before the port file is loaded.
    shared: [(u32, u32); SHARED_MAX],
    n_shared: usize,
}

/// Most many-owner relay sites a port file may declare: the relay pool has `RELAY_SITES` entries, so no more could ever be claimed. A port file with more is not usable.
const SHARED_MAX: usize = dkheader::RELAY_SITES as usize;

impl Found {
    pub const fn new() -> Found {
        Found {
            n: 0,
            truncated: 0,
            busy: false,
            cands: unsafe { core::mem::zeroed() },
            c_used: [false; CAND_MAX],
            search: [0; WANT_MAX],
            path_len: [0; PROVIDER_MAX],
            paths: [[0; PATH_CAP]; PROVIDER_MAX],
            table_len: [0; PROVIDER_MAX],
            tables: [[0; TABLE_MAX]; PROVIDER_MAX],
            shared: [(0, 0); SHARED_MAX],
            n_shared: 0,
        }
    }
    /// How many owners the hook site `hash` takes: the owners the port file's policy gives it, one for any other site.
    pub fn site_owners(&self, hash: u32) -> u32 {
        self.shared[..self.n_shared]
            .iter()
            .find(|s| s.0 == hash)
            .map_or(1, |s| s.1)
    }
    /// The store path of provider `k`.
    pub fn path(&self, k: usize) -> &[u8] {
        &self.paths[k][..self.path_len[k]]
    }
    /// The header table of provider `k`.
    pub fn table(&self, k: usize) -> &[u8] {
        &self.tables[k][..self.table_len[k]]
    }
}

fn has(list: &[u32], n: usize, h: u32) -> bool {
    let mut i = 0;
    while i < n {
        if list[i] == h {
            return true;
        }
        i += 1;
    }
    false
}

/// The length of the NUL-terminated path of candidate `c`.
fn path_of(c: &DkrtStoreEntry) -> &[u8] {
    let mut n = 0;
    while n < c.path.len() && c.path[n] != 0 {
        n += 1;
    }
    &c.path[..n]
}

/// The service a file of `services/` provides, as a boot finds it: the hash of its stem (`services/<stem>.dks`; `None` for another file). The one rule that names a provider
/// file, the boot search and the menu's scan (`dkrt_scan`) both use.
pub(crate) fn service_name(path: &[u8]) -> Option<u32> {
    stem_of(path).map(name_hash_bytes)
}

/// The names of the services the candidates `cands` (a listing of `services/`) provide, into `out`; how many (at most `out.len()`).
pub(crate) fn provided_names(cands: &[DkrtStoreEntry], out: &mut [u32]) -> usize {
    let mut n = 0;
    for c in cands {
        if let (Some(h), true) = (service_name(path_of(c)), n < out.len()) {
            out[n] = h;
            n += 1;
        }
    }
    n
}

/// The stem of `services/<stem>.dks`: None for another extension, a stem over `STEM_MAX` bytes or a file in a subfolder.
fn stem_of(path: &[u8]) -> Option<&[u8]> {
    if path.len() <= DIR.len() + EXT.len() || !path.ends_with(EXT) {
        return None;
    }
    let stem = &path[DIR.len()..path.len() - EXT.len()];
    if stem.len() > STEM_MAX || stem.contains(&b'/') {
        return None;
    }
    Some(stem)
}

#[inline(never)]
/// Check the staged file `file` as a provider and put its table, without the FW, FWNAMES and SITES entries, into slot `k` of `out`; false when the file is not a usable provider.
fn table_of(file: &[u8], k: usize, out: &mut Found, role: u32, fw: Option<[u8; 8]>) -> bool {
    let be = |p: usize| u32::from_be_bytes([file[p], file[p + 1], file[p + 2], file[p + 3]]);
    if file.len() < dkheader::H_REG_SIZE as usize + 4 || be(dkheader::H_ROLE as usize) != role {
        return false;
    }
    let (off, len) = (
        be(dkheader::H_REG_OFF as usize) as usize,
        be(dkheader::H_REG_SIZE as usize) as usize,
    );
    if len < 8 || off > file.len() || len > file.len() - off {
        return false;
    }
    let src = &file[off..off + len];
    // The full table must parse (heads and sizes fit, the entries use it up exactly). The planner's copy is the table without its FW, FWNAMES and SITES entries: the
    // port file's table has many names and is over TABLE_MAX, and the planner never needs them (the load reads them). The entries are in ascending tag order and these
    // have the highest tags, so they are the last entries: the copy is the table up to the first of them, with fewer entries.
    let full = match PackageHeader::parse(src) {
        Ok(k) => k,
        Err(_) => return false,
    };
    if role_ok(role, &full).is_err() {
        return false;
    }
    // a port file is for one firmware: the one whose `FW` is the image's `fw_id`
    if role == 2 && (fw.is_none() || full.fw(0) != fw) {
        return false;
    }
    let mut n_entries = u16::from_be_bytes([src[6], src[7]]) as usize;
    let mut end = len;
    if full.count(tag::FW) != 0 {
        let mut pos = 8;
        let mut e = 0;
        while e < n_entries {
            if u16::from_be_bytes([src[pos], src[pos + 1]]) >= tag::FW {
                break;
            }
            pos += 8 + u32::from_be_bytes([src[pos + 4], src[pos + 5], src[pos + 6], src[pos + 7]])
                as usize;
            e += 1;
        }
        end = pos;
        n_entries = e;
    }
    if end > TABLE_MAX {
        return false; // the copy does not hold the table
    }
    let t = &mut out.tables[k];
    t[..end].copy_from_slice(&src[..end]);
    t[6..8].copy_from_slice(&(n_entries as u16).to_be_bytes());
    out.table_len[k] = end;
    if role == 2 {
        return keep_shared_sites(&full, out);
    }
    true
}

/// Keep the many-owner relay sites of the port file `full` in `out` (`Found::shared`); false when the port file declares more than `SHARED_MAX`.
fn keep_shared_sites(full: &PackageHeader, out: &mut Found) -> bool {
    out.n_shared = 0;
    let mut i = 0;
    while let Some(s) = full.site(i) {
        i += 1;
        let owners = if s.flags & dkheader::FLAG_RELAY == 0 {
            1
        } else {
            dkheader::RelayPolicy::from_flags(s.flags).map_or(1, |p| p.owners())
        };
        if owners > 1 {
            if out.n_shared == SHARED_MAX {
                return false;
            }
            out.shared[out.n_shared] = (s.hash, owners);
            out.n_shared += 1;
        }
    }
    true
}

/// Read provider candidate `c` into slot `out.n` of `out`; false when the file is not a usable provider.
unsafe fn read_provider<C: Cards>(
    cards: &mut C,
    c: usize,
    out: &mut Found,
    role: u32,
    fw: Option<[u8; 8]>,
) -> bool {
    let k = out.n;
    let at = path_of(&out.cands[c]).len();
    out.paths[k][..at].copy_from_slice(path_of(&out.cands[c]));
    out.path_len[k] = at;
    let mut path = [0u8; PATH_CAP + 1];
    path[..at].copy_from_slice(&out.paths[k][..at]);
    let staged = match cards.stage(path.as_ptr()) {
        Ok(s) => s,
        Err(e) => {
            out.busy |= e == dkrt_sdk::E_BUSY;
            return false;
        }
    };
    let file = core::slice::from_raw_parts(staged.ptr, staged.size as usize);
    if table_of(file, k, out, role, fw) {
        return true;
    }
    // a service file of the old format is skipped, and the boot log says why
    if role == 1 {
        if let Some((code, hash)) = stale(file) {
            crate::package::resident::boot::report_provider(out.path(k), code, hash, 0);
        }
    }
    false
}

/// A service file bound to one firmware (`BIND` or `FW` items, the format before the port file): why this runtime does not take it, and the service it provides. A Rust service
/// carries the ABI fingerprint, which `FIRMWARE_REFERENCES` changed, so the refusal is `E_SVC_ABI`; a C service has the word 0 and is `E_FORMAT`.
fn stale(file: &[u8]) -> Option<(i32, u32)> {
    let be = |p: usize| u32::from_be_bytes([file[p], file[p + 1], file[p + 2], file[p + 3]]);
    if file.len() < dkheader::HEADER as usize || be(dkheader::H_ROLE as usize) != 1 {
        return None;
    }
    let (off, len) = (
        be(dkheader::H_REG_OFF as usize) as usize,
        be(dkheader::H_REG_SIZE as usize) as usize,
    );
    if len < 8 || off > file.len() || len > file.len() - off {
        return None;
    }
    let keys = PackageHeader::parse(&file[off..off + len]).ok()?;
    if keys.count(tag::BIND) == 0 && keys.count(tag::FW) == 0 {
        return None;
    }
    let code = if be(dkheader::H_SVC_ABI as usize) != 0 {
        dkrt_sdk::E_SVC_ABI
    } else {
        dkrt_sdk::E_FORMAT
    };
    Some((code, keys.words(tag::PROVIDES, 0).map_or(0, |w| w.0)))
}

/// Is `path` a file `ports/<name>.dkport`: the stem within `STEM_MAX`, no subfolder.
fn is_port_path(path: &[u8]) -> bool {
    if path.len() <= PORT_DIR.len() + PORT_EXT.len()
        || !path.starts_with(PORT_DIR)
        || !path.ends_with(PORT_EXT)
    {
        return false;
    }
    let stem = &path[PORT_DIR.len()..path.len() - PORT_EXT.len()];
    stem.len() <= STEM_MAX && !stem.contains(&b'/')
}

/// Find the port file for the firmware `fw` (the image's `fw_id`): the first file of `ports/` that is a port file whose `FW` item equals it. Other files are skipped,
/// and a folder with more files than `CAND_MAX` sets `truncated`. The file is provider `out.n`.
unsafe fn find_port<C: Cards>(cards: &mut C, fw: Option<[u8; 8]>, out: &mut Found) {
    if fw.is_none() {
        return;
    }
    if out.n >= PROVIDER_MAX {
        // no slot left for the port file
        out.truncated |= TRUNC_TABLE;
        return;
    }
    // the port provider may be in `out` already (a live search after one that found it): it is not added twice
    let mut j = 0;
    while j < out.n {
        if is_port_path(out.path(j)) {
            return;
        }
        j += 1;
    }
    let found = cards.list(
        b"ports/\0".as_ptr(),
        out.cands.as_mut_ptr(),
        (CAND_MAX + 1) as u32,
    );
    if found <= 0 {
        out.busy |= found == dkrt_sdk::E_BUSY;
        return;
    }
    let nc = if found as usize > CAND_MAX {
        out.truncated |= TRUNC_FILES;
        CAND_MAX
    } else {
        found as usize
    };
    let mut c = 0;
    while c < nc {
        if is_port_path(path_of(&out.cands[c])) && read_provider(cards, c, out, 2, fw) {
            out.n += 1;
            return;
        }
        c += 1;
    }
}

/// Find the providers for the service hashes `want` (the unresolved hard needs of the selection); `fw` is the image's `fw_id`, which picks the port file. No `services/` folder, a busy store (`E_BUSY`) or any
/// listing error finds nothing, without an error. A need of a runtime service (`is_runtime_service`) is not searched for.
pub unsafe fn find<C: Cards>(cards: &mut C, want: &[u32], fw: Option<[u8; 8]>, out: &mut Found) {
    out.n = 0;
    out.truncated = 0;
    search(cards, want, fw, out);
}

/// Find the providers for `want` and add them after the ones `out` holds (a live load whose service the boot did not look for): the providers already in `out` keep their
/// slots (their records may be up) and their files are not read again. `OK`, or `E_BUSY` when the store was busy (a provider may be on the card that was not read: the caller
/// asks again later, and does not take the result for "no such service"); any other listing error finds nothing, as in `find`.
pub unsafe fn find_more<C: Cards>(
    cards: &mut C,
    want: &[u32],
    fw: Option<[u8; 8]>,
    out: &mut Found,
) -> i32 {
    search(cards, want, fw, out);
    if out.busy {
        dkrt_sdk::E_BUSY
    } else {
        dkrt_sdk::OK
    }
}

unsafe fn search<C: Cards>(cards: &mut C, want: &[u32], fw: Option<[u8; 8]>, out: &mut Found) {
    out.busy = false;
    if want.is_empty() {
        return;
    }
    // the folder is listed once: the `.dks` files are remembered
    out.c_used = [false; CAND_MAX];
    let found = cards.list(
        b"services/\0".as_ptr(),
        out.cands.as_mut_ptr(),
        (CAND_MAX + 1) as u32,
    );
    out.busy |= found == dkrt_sdk::E_BUSY;
    let nc = if found <= 0 {
        0
    } else if found as usize > CAND_MAX {
        out.truncated |= TRUNC_FILES;
        CAND_MAX
    } else {
        found as usize
    };
    // the files of the providers already found are taken
    let mut c = 0;
    while c < nc {
        let mut j = 0;
        while j < out.n {
            if out.path(j) == path_of(&out.cands[c]) {
                out.c_used[c] = true;
            }
            j += 1;
        }
        c += 1;
    }
    // the search list: the needs given, then the needs of each provider found
    let mut ns = 0;
    let mut i = 0;
    while i < want.len() {
        if !has(&out.search, ns, want[i]) {
            if ns < WANT_MAX {
                out.search[ns] = want[i];
                ns += 1;
            } else {
                out.truncated |= TRUNC_NEEDS;
            }
        }
        i += 1;
    }
    let mut w = 0;
    while w < ns && out.n < PROVIDER_MAX {
        let h = out.search[w];
        w += 1;
        let mut c = 0;
        while c < nc {
            let hit = !out.c_used[c] && service_name(path_of(&out.cands[c])) == Some(h);
            if hit {
                out.c_used[c] = true;
                if read_provider(cards, c, out, 1, None) {
                    let k = out.n;
                    if let Ok(t) = PackageHeader::parse(&out.tables[k][..out.table_len[k]]) {
                        let mut ni = 0;
                        while let Some(n) = t.words(tag::NEEDS, ni) {
                            ni += 1;
                            if n.2 & 1 != 0
                                && !is_runtime_service(n.0)
                                && !has(&out.search, ns, n.0)
                            {
                                if ns < WANT_MAX {
                                    out.search[ns] = n.0;
                                    ns += 1;
                                } else {
                                    out.truncated |= TRUNC_NEEDS;
                                }
                            }
                        }
                    }
                    out.n += 1;
                    break;
                }
            }
            c += 1;
        }
    }
    // needs left unsearched because every provider slot is taken: the table is full (the planner reports it)
    if w < ns && out.n >= PROVIDER_MAX {
        out.truncated |= TRUNC_TABLE;
    }
    // the port file is the provider of `port`, found by its firmware identity, after the services (it reuses the listing buffer)
    if has(&out.search, ns, name_hash_bytes(PORT_NAME)) {
        find_port(cards, fw, out);
    }
}

/// The store of the host tests: files by path, and a switch that makes every listing busy.
#[cfg(test)]
pub(crate) mod fake {
    use super::*;
    use std::vec::Vec;

    pub struct FakeCards {
        pub files: Vec<(Vec<u8>, Vec<u8>)>,
        pub busy: bool,
        staged: Vec<u8>,
    }

    impl Cards for FakeCards {
        unsafe fn list(&mut self, prefix: *const u8, out: *mut DkrtStoreEntry, max: u32) -> i32 {
            if self.busy {
                return dkrt_sdk::E_BUSY;
            }
            let n = dkrt_abi::mem::cstr_len(prefix, 64);
            let prefix = core::slice::from_raw_parts(prefix, n);
            let mut k = 0;
            for (name, bytes) in &self.files {
                if k < max as usize && name.starts_with(prefix) && name.len() < 64 {
                    let e = &mut *out.add(k);
                    e.path = [0; 64];
                    e.path[..name.len()].copy_from_slice(name);
                    e.size = bytes.len() as u32;
                    k += 1;
                }
            }
            k as i32
        }
        unsafe fn stage(&mut self, path: *const u8) -> Result<Staged, i32> {
            let n = dkrt_abi::mem::cstr_len(path, 64);
            let key = core::slice::from_raw_parts(path, n);
            match self.files.iter().find(|(name, _)| name == key) {
                Some((_, bytes)) => {
                    self.staged = bytes.clone();
                    Ok(Staged {
                        ptr: self.staged.as_ptr(),
                        size: self.staged.len() as u32,
                        hash: self.staged.len() as u32,
                    })
                }
                None => Err(dkrt_sdk::E_NOT_FOUND),
            }
        }
    }

    pub fn cards(files: Vec<(std::string::String, Vec<u8>)>) -> FakeCards {
        FakeCards {
            files: files
                .into_iter()
                .map(|(n, b)| (n.into_bytes(), b))
                .collect(),
            busy: false,
            staged: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests;
