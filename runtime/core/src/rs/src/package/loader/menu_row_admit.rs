//! The menu row of a loading file (`menu_rows`): where the loader finds its exports and its name, for a module and for a service file.
use super::role::kept_table;
use super::*;
use crate::package::bindings::Unplaced;
use crate::package::menu_rows::{self, RowFile};
use dkheader::{table::BOOT_TABLE_MAX, tag, DisplayName, DISPLAY_NAME_BYTES};
use module_tables::LoadedModule;

impl<P: PackagePlatform, M: Images, R: Registry> Loader<P, M, R> {
    /// Would the load take the menu row of the checked file `c` that is about to replace the one in `rec`? Asked before anything is taken down; `exports` are the
    /// `EXPORTS` items of the new file's table. A refusal is logged as a load's is.
    pub(super) unsafe fn would_admit_menu_row(
        &self,
        rec: usize,
        c: &Checked,
        exports: &[u8],
        file: RowFile,
    ) -> Result<(), i32> {
        let memory = Unplaced::staged_file(c.f, &c.head);
        menu_rows::would_admit(
            &crate::package::core_api::REAL_CORE,
            rec,
            &memory,
            exports,
            file,
        )
        .map_err(|refusal| refusal.status())
    }

    /// Check the menu row of the file placed in `rec` and hold it until the file goes live (`go_live` publishes it, `fail` and `release_record` withdraw it). `Err`: the
    /// file is refused with this status, and the reason is logged.
    pub(super) unsafe fn admit_menu_row(
        &mut self,
        rec: usize,
        place: &PlaceArgs,
    ) -> Result<(), i32> {
        let mut exports = [0u8; BOOT_TABLE_MAX];
        let (len, file) = if rec < PROVIDER_BASE {
            let at = self.sel_of(rec);
            // the module's header table is kept under its selection index; a module with none has no exports
            let n = self
                .header_items(u32::from(at), tag::EXPORTS, &mut exports)
                .unwrap_or(0);
            let mut name = [0u8; DISPLAY_NAME_BYTES];
            let _ = self.header_items(u32::from(at), tag::NAME, &mut name);
            let named = DisplayName::read(&name).is_some();
            (n * 8, RowFile::Module { at, named })
        } else {
            let len = match kept_table(self, rec)? {
                Some((keys, _)) => keys.items(tag::EXPORTS).map_or(0, |(_, items)| {
                    exports[..items.len()].copy_from_slice(items);
                    items.len()
                }),
                None => 0,
            };
            (len, RowFile::Service)
        };
        let path = records::path(rec);
        // the image stays in its block until the record is released, after `fail` or `release_record` withdrew the row
        let memory = LoadedModule::<Unplaced>::placed(
            core::ptr::NonNull::new_unchecked(place.mem),
            place.base,
            place.image_size + place.bss,
        );
        menu_rows::admit(
            &crate::package::core_api::REAL_CORE,
            rec,
            &path[..cstr_len(path.as_ptr(), 63)],
            &memory,
            &exports[..len],
            file,
        )
        .map_err(|refusal| refusal.status())
    }
}
