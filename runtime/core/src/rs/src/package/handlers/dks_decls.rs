//! The `service!` glue of the service files that the runtime's tests start as the real owner (the fx and machines files: their rows and owners). The declarations of
//! every service file, for the assembly test that compares them with the packed header table, come from the generated crate `dk-service-declarations`, not from a list here.

/// The row of the fx file: what its `service!` call declares.
pub fn fx_row() -> &'static dkrt_abi::provider::ProviderRow {
    dkrt_svc_fx_dks::dk_svc_row()
}

/// The owner of the fx file in its cell, made as the file's `init` makes it before the declarations, except that no table of the effect pages is bound: a host test binds it
/// when it first needs it (`image::info`), as the file's own code does. `E_LOADED` when the cell holds one.
pub fn fx_start() -> Result<*mut u8, i32> {
    dkrt_svc_fx_dks::DK_SVC_OWNER
        .start(|slot| {
            slot.write(dkrt_svc_fx::fx::Fx::new());
            Ok(())
        })
        .map(|instance| instance as *mut u8)
}

/// What the file's `fini` does: the owner is dropped (nothing when there is none).
pub fn fx_stop() {
    dkrt_svc_fx_dks::dk_svc_stop()
}

/// The row of the machines file: what its `service!` call declares.
pub fn machines_file_row() -> &'static dkrt_abi::provider::ProviderRow {
    dkrt_svc_machines_dks::dk_svc_row()
}

/// The owner of the machines file in its cell, made as the file's `init` makes it before the declarations, except that no image table is bound (the hooks do not run on a host).
/// The instance of a started owner is kept: a case that needs the file's owner and finds one uses it. `E_LOADED` never comes back.
pub fn machines_start() -> *mut u8 {
    let live = dkrt_svc_machines_dks::DK_SVC_OWNER.instance();
    if !live.is_null() {
        return live as *mut u8;
    }
    dkrt_svc_machines_dks::DK_SVC_OWNER
        .start(|slot| {
            // SAFETY: as in the file's `init`: one owner of the file at a time
            let numbers = unsafe { dkrt_svc_machines::type_numbers::TypeNumbers::at_its_place() };
            slot.write(dkrt_svc_machines::machines::Machines::new(numbers));
            Ok(())
        })
        .expect("the owner of the machines file starts") as *mut u8
}

/// The rest of the file's start for a host whose image has a registry: the row tables of its `rows_info` (`dkrt_svc_rows::image_tables`, the declaration the image's tables are
/// made from), and the owner opens them, so that the machines of a module commit as on a device. An image with no run-time rows has none.
pub fn machines_open_rows(rec: usize) {
    let core = &crate::package::core_api::REAL_CORE;
    let places = dkrt_svc_rows::image_tables(core);
    if places.iter().all(|p| p.rows == 0) {
        return;
    }
    let owner = dkrt_svc_machines_dks::DK_SVC_OWNER.instance();
    super::lfo_tests::add_row_tables(
        &places,
        owner as *mut u8,
        core::mem::size_of::<dkrt_svc_machines::machines::Machines>(),
    );
    // a table's handle is issued only to the service that is starting
    let tables = crate::package::tables::get().expect("the tables are bound");
    tables.begin_start(dkrt_abi::package::PackageId(rec as u8));
    let opened = dkrt_svc_machines_dks::DK_SVC_OWNER.run(Ok(()), |owner| owner.open_rows(core));
    tables.end_start();
    opened.expect("the owner opens its row tables");
}

/// What the machines file's `fini` does: the owner is dropped (nothing when there is none).
pub fn machines_stop() {
    // `stop` builds the machine selection view's list again: a host has no view
    crate::package::cleanup_tests::without_rows_info(|| dkrt_svc_machines_dks::dk_svc_stop())
}

/// The row of the machines file as a loaded service file has it, over its owner (started when no one is).
pub fn machines_source() -> crate::package::provider_rows::RowSource<'static> {
    crate::package::provider_rows::RowSource {
        row: machines_file_row(),
        instance: machines_start(),
        extent: 0..usize::MAX,
    }
}
