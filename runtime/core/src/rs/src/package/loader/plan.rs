//! The boot plan over the header tables of the selection: capture, provider search, admission and the numbering of keys.
use super::*;
use dkrt_abi::core_api::ItemsTooSmall;

impl<P: PackagePlatform, M: Images, R: Registry> Loader<P, M, R> {
    /// Keep the header table of the `.dkm` `file` (the whole file in the staging buffer) for selection index `k`.
    pub unsafe fn capture(&mut self, k: usize, file: &[u8]) {
        if k >= BOOT_ROWS || file.len() < dkheader::HEADER as usize {
            return;
        }
        self.log_name[k] = name_part(&file[H_NAME..H_NAME + dkheader::NAME_LEN as usize]);
        let be = |at: usize| {
            u32::from_be_bytes([file[at], file[at + 1], file[at + 2], file[at + 3]]) as usize
        };
        let (off, len) = (
            be(dkheader::H_KEYS_OFF as usize),
            be(dkheader::H_KEYS_SIZE as usize),
        );
        if len == 0 || len > TABLE_MAX || off > file.len() || len > file.len() - off {
            return;
        }
        self.tables.keep(k, &file[off..off + len]);
    }

    /// The items of tag `tag` in the header table of the accepted module at selection index `at`, copied into `out` (`CoreApi::header_items`): the table's own bytes, parsed no
    /// further than the entry head. The item count; `Ok(0)` for a refused index, a row without a table or an absent tag; `Err` for an `out` too small (nothing is written).
    pub fn header_items(&self, at: u32, tag: u16, out: &mut [u8]) -> Result<usize, ItemsTooSmall> {
        let k = at as usize;
        if k >= BOOT_ROWS || !self.tables.is_accepted(k) {
            return Ok(0);
        }
        let Ok(table) = PackageHeader::parse(self.tables.table(k)) else {
            return Ok(0);
        };
        match table.items(tag) {
            Some((count, bytes)) if bytes.len() <= out.len() => {
                out[..bytes.len()].copy_from_slice(bytes);
                Ok(count)
            }
            Some(_) => Err(ItemsTooSmall),
            None => Ok(0),
        }
    }

    /// Forget the tables (the start of a boot's planning).
    pub fn reset_plan(&mut self) {
        self.tables.forget();
    }

    /// Search the card for the services the selection `count` modules long needs, from the tables `capture` kept. The hard needs that the runtime does not meet are looked up as
    /// `services/<name>.dks` (`discover::find`, one listing, only when there is such a need); the providers found are the package graph's services, and the manager brings
    /// them up before the modules that need them.
    #[inline(never)]
    pub unsafe fn find_providers(&mut self, count: usize) {
        let n = count.min(BOOT_ROWS);
        let mut mods: [Option<PackageHeader>; BOOT_ROWS] = [None; BOOT_ROWS];
        let mut i = 0;
        while i < n {
            if self.tables.is_kept(i) {
                mods[i] = PackageHeader::parse(self.tables.table(i)).ok();
            }
            i += 1;
        }
        // the hard needs that no service of the runtime meets
        self.found.n = 0;
        let mut want = [0u32; WANT_MAX];
        let nw = unmet_needs(&mods[..n], &mut want);
        if nw != 0 {
            discover::find(
                &mut self.m,
                &want[..nw],
                dkrt_abi::fw_id::image_fw_id(&self.p),
                &mut self.found,
            );
            // a limit of the search was passed: a need may be unmet for that reason, not for a missing file; each cause has its own name word (`(tab`, `(fil`, `(nee`) and its `TRUNC_*` bit as the hash word, which `loadFailureText` of runtime-log.ts turns into text
            let t = self.found.truncated;
            if t & discover::TRUNC_TABLE != 0 {
                crate::package::resident::boot::report_provider(
                    b"(tab",
                    E_PLAN_FIT,
                    discover::TRUNC_TABLE as u32,
                    0,
                );
            }
            if t & discover::TRUNC_FILES != 0 {
                crate::package::resident::boot::report_provider(
                    b"(fil",
                    E_PLAN_FIT,
                    discover::TRUNC_FILES as u32,
                    0,
                );
            }
            if t & discover::TRUNC_NEEDS != 0 {
                crate::package::resident::boot::report_provider(
                    b"(nee",
                    E_PLAN_FIT,
                    discover::TRUNC_NEEDS as u32,
                    0,
                );
            }
        }
    }

    /// The judgment of package `id` by the rules of the core (`Admission`): a module against the providers and the modules admitted before it, a provider against the providers.
    pub(crate) unsafe fn admit_package(&mut self, adm: &mut Admission, id: PackageId) -> Verdict {
        let mut mods: [Option<PackageHeader>; BOOT_ROWS] = [None; BOOT_ROWS];
        let mut i = 0;
        while i < BOOT_ROWS {
            if self.tables.is_kept(i) {
                mods[i] = PackageHeader::parse(self.tables.table(i)).ok();
            }
            i += 1;
        }
        let provs = parse_provs(&self.found, self.found.n);
        let rec = id.0 as usize;
        if rec < PROVIDER_BASE {
            adm.judge_module(
                &services(),
                &mods,
                &provs[..self.found.n.min(PROVIDER_MAX)],
                rec,
            )
        } else {
            adm.judge_provider(
                &services(),
                &provs[..self.found.n.min(PROVIDER_MAX)],
                rec - PROVIDER_BASE,
            )
        }
    }

    /// The services plan what they keep per selected module, once every service of the boot has been tried: `admitted[k]` says that the module at selection index `k` was admitted and
    /// every service it needs is up, so a module that is refused (a repeated key, no room, a missing need) takes no number and a key that it repeats never reaches a service's
    /// assignment. `keys_of` gives the keys of such a module only.
    #[inline(never)]
    pub unsafe fn number_boot_keys(&mut self, admitted: &[bool; BOOT_ROWS], count: usize) {
        let n = count.min(BOOT_ROWS);
        self.tables.accept_admitted(admitted, n);
        self.settle_logged(None, n);
    }
}

/// Keep the header table of the `.dkm` `file` (the whole file in the staging buffer) for selection index `k`.
pub unsafe fn capture(k: usize, file: &[u8]) {
    loader().capture(k, file)
}

/// The items of tag `tag` of the accepted module at selection index `at` (`CoreApi::header_items`). A read of the loader's tables, which `settle` and the loads that follow do
/// not change.
pub fn header_items(at: u32, tag: u16, out: &mut [u8]) -> Result<usize, ItemsTooSmall> {
    loader().header_items(at, tag, out)
}

/// Forget the tables (the start of a boot's planning).
pub unsafe fn reset_plan() {
    loader().reset_plan()
}

/// Reserve the settle block of the boot's numbering (`Loader::reserve_boot_settle`), once, before the boot places its first module block.
pub unsafe fn reserve_boot_settle() {
    loader().reserve_boot_settle()
}

/// Search the card for the services the selection `count` modules long needs, from the tables `capture` kept (`Loader::find_providers`).
pub unsafe fn find_providers(count: usize) {
    loader().find_providers(count)
}

/// A host test's boot: the module at selection index `at` has the header table `table` and the plan accepted it.
#[cfg(test)]
pub(crate) fn test_accept(at: usize, table: &[u8]) {
    let l = loader();
    l.tables.keep(at, table);
    l.tables.set_accepted(at, true);
}

/// The header table of a `.dkm`: its offset and length in `file`, `None` when the header is short, the table empty or outside the file.
pub(super) fn table_span(file: &[u8]) -> Option<(usize, usize)> {
    if file.len() < dkheader::HEADER as usize {
        return None;
    }
    let be = |at: usize| {
        u32::from_be_bytes([file[at], file[at + 1], file[at + 2], file[at + 3]]) as usize
    };
    let (off, len) = (
        be(dkheader::H_KEYS_OFF as usize),
        be(dkheader::H_KEYS_SIZE as usize),
    );
    if len == 0 || off > file.len() || len > file.len() - off {
        None
    } else {
        Some((off, len))
    }
}

/// The header table of `file` when it fits the planner's limit.
pub(super) fn table_of_file(file: &[u8]) -> Option<&[u8]> {
    let (off, len) = table_span(file)?;
    if len > TABLE_MAX {
        None
    } else {
        Some(&file[off..off + len])
    }
}

/// The header tables of the first `n` providers the search found.
#[inline(never)]
pub(super) fn service_import_owner(
    keys: PackageHeader<'_>,
    name: u32,
) -> Result<Option<(u32, u32)>, i32> {
    use dkheader::tag;
    let mut i = 0;
    while let Some((hash, service, _)) = keys.words(tag::SERVICE_IMPORTS, i) {
        if hash == name {
            let mut j = 0;
            while let Some((needed, version, flags)) = keys.words(tag::NEEDS, j) {
                if needed == service && version != 0 && flags & 1 != 0 {
                    return Ok(Some((service, version)));
                }
                j += 1;
            }
            return Err(E_IMPORT);
        }
        i += 1;
    }
    Ok(None)
}

pub(super) fn parse_provs(found: &Found, n: usize) -> [Option<PackageHeader<'_>>; PROVIDER_MAX] {
    let mut provs: [Option<PackageHeader>; PROVIDER_MAX] = [None; PROVIDER_MAX];
    let mut j = 0;
    while j < n.min(PROVIDER_MAX) {
        provs[j] = PackageHeader::parse(found.table(j)).ok();
        j += 1;
    }
    provs
}

/// Most hard needs the search is asked for: one boot's distinct needs of services that the runtime does not provide.
pub(super) const WANT_MAX: usize = 24;

/// The distinct hard needs of `mods` that no service of the runtime meets, into `out`; their count.
#[inline(never)]
pub(super) fn unmet_needs(mods: &[Option<PackageHeader>], out: &mut [u32; WANT_MAX]) -> usize {
    let mut n = 0;
    let mut m = 0;
    while m < mods.len() {
        if let Some(t) = &mods[m] {
            let mut i = 0;
            while let Some(w) = t.words(dkheader::tag::NEEDS, i) {
                i += 1;
                if w.2 & 1 == 0 || discover::is_runtime_service(w.0) {
                    continue;
                }
                let mut seen = false;
                let mut k = 0;
                while k < n {
                    seen |= out[k] == w.0;
                    k += 1;
                }
                if !seen && n < WANT_MAX {
                    out[n] = w.0;
                    n += 1;
                }
            }
        }
        m += 1;
    }
    n
}
