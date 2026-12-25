//! The `service!` glue of the service files that the runtime's tests start as the real owner (the fx and machines files: their rows, owners and builder calls). The declarations of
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

/// The builder call `dk_fx_add` of the file, for the module whose context is `ctx`: the export that a module's `init` calls.
///
/// # Safety
/// `ctx` is any pointer (the core only compares it).
pub unsafe fn fx_add_fx(ctx: *mut u8, index: u32) {
    dkrt_svc_fx_dks::builder::dk_fx_add(ctx, index, b"Test\0".as_ptr(), b"TST\0".as_ptr());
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

/// The builder call `dk_machine_add` of the file, for the module whose context is `ctx`: the export that a module's `init` calls (the owner is started when no one is).
///
/// # Safety
/// `ctx` is any pointer (the core only compares it).
pub unsafe fn machines_add_machine(ctx: *mut u8, index: u32) {
    machines_start();
    dkrt_svc_machines_dks::builder::dk_machine_add(
        ctx,
        index,
        b"Test\0".as_ptr(),
        b"TST\0".as_ptr(),
    );
}
