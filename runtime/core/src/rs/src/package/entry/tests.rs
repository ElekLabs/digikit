use super::*;

#[test]
fn a_context_is_one_live_entry_of_the_table() {
    let _g = crate::test_lock::LOCK
        .lock_with_package()
        .unwrap_or_else(|e| e.into_inner());
    unsafe {
        let rec = REC_CEIL - 1;
        // the table of contexts at a device address
        let map = crate::fake_platform::address_map::AddressMap::new();
        map.map(
            0x3000_0000..0x3000_0000 + core::mem::size_of::<[Ctx; REC_MAX]>() as u32,
            addr_of_mut!(DKRT_CTXS) as *mut u8,
        );
        let _space = map.install();
        unbind(rec);
        let before = addr_of!(DKRT_CTXS[rec]) as usize as *mut u8;
        assert!(
            ctx_rec(before).is_none(),
            "an unbound record is not a context"
        );
        assert_eq!(dk_module_ctx_device(before), 0);
        let c = bind(rec);
        assert_eq!(c as usize, before as usize);
        assert_eq!(ctx_rec(before), Some(rec));
        assert!(is_entry(rec) && ctx_addr(rec) == DevAddr::of_ptr(before));
        assert!(
            ctx_rec((before as usize + 1) as *mut u8).is_none(),
            "an unaligned pointer is no context"
        );
        assert!(ctx_rec(core::ptr::null_mut()).is_none());
        assert!(
            ctx_rec(addr_of!(DKRT_TICKS) as usize as *mut u8).is_none(),
            "another table is no context"
        );
        unbind(rec);
        assert!(ctx_rec(before).is_none() && ctx_addr(rec).is_null());
    }
}

#[test]
fn a_bound_context_gives_the_device_and_the_runtime_version_and_an_unbound_one_gives_zero() {
    let _g = crate::test_lock::LOCK
        .lock_with_package()
        .unwrap_or_else(|e| e.into_inner());
    unsafe {
        let rec = REC_CEIL - 1;
        unbind(rec);
        let ctx = bind(rec) as usize as *mut u8;
        assert_eq!(
            dk_module_ctx_device(ctx),
            crate::package::resident::platform::device()
        );
        assert_eq!(dk_module_ctx_runtime_version(ctx), RUNTIME_VERSION);
        unbind(rec);
        assert_eq!(
            (
                dk_module_ctx_device(ctx),
                dk_module_ctx_runtime_version(ctx)
            ),
            (0, 0)
        );
    }
}

#[test]
fn a_handle_is_the_client_number() {
    unsafe {
        let mut out: *mut u8 = core::ptr::null_mut();
        assert_eq!(give(&mut out, 3), OK);
        assert_eq!(client(out), 3);
        assert_eq!(give(&mut out, E_NOT_FOUND), E_NOT_FOUND);
        assert_eq!(client(out), 3, "a refusal leaves the handle as it was");
        let mut none: *mut u8 = core::ptr::null_mut();
        assert_eq!(give(&mut none, 0), E_NOT_FOUND);
        assert!(none.is_null());
    }
}

#[test]
fn open_needs_the_running_modules_own_context() {
    unsafe {
        let mut out: *mut u8 = core::ptr::null_mut();
        assert_eq!(
            dk_settings_open(core::ptr::null_mut(), &mut out),
            E_CONTRACT
        );
        assert_eq!(dk_files_open(core::ptr::null_mut(), &mut out), E_CONTRACT);
        assert!(out.is_null());
    }
}
