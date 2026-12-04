use super::super::provider_cells::{DKRT_PROVIDERS, PROVIDER_PATHS};
use super::super::REC_MAX;
use super::*;
use crate::state::{DKRT_MENUS, DKRT_MENU_OBJS, DKRT_PATHS};
use crate::test_lock::LOCK;
use core::ptr::addr_of_mut;
use dkrt_abi::REC_CEIL;
use dkrt_sdk::PROVIDER_MAX;

#[test]
fn module_and_provider_records_are_apart_and_the_state_layout_holds() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        assert_eq!(REC_MAX, REC_CEIL + PROVIDER_MAX);
        module(REC_CEIL - 1).base = 1;
        module(PROVIDER_BASE).base = 2;
        module(REC_MAX - 1).base = 3;
        assert_eq!(
            (
                st().modules[REC_CEIL - 1].base,
                module(PROVIDER_BASE).base,
                module(REC_MAX - 1).base
            ),
            (1, 2, 3)
        );
        path(0)[0] = b'm';
        path(PROVIDER_BASE)[0] = b'p';
        assert_eq!(
            (
                DKRT_PATHS[0][0],
                path(PROVIDER_BASE)[0],
                path(REC_MAX - 1)[0]
            ),
            (b'm', b'p', 0)
        );
        // a provider has no menu or runtime cell: the call is a no-op
        set_menu(PROVIDER_BASE, 7);
        set_runtime(REC_MAX - 1, 7);
        DKRT_MENU_OBJS[0] = 3;
        set_menu(0, 9);
        assert_eq!(DKRT_MENUS[0], 9);
        assert_eq!(
            DKRT_MENU_OBJS[0], 0,
            "a module that loads into the record starts with no menu objects"
        );
        *st() = core::mem::zeroed();
        *addr_of_mut!(DKRT_PROVIDERS) = core::mem::zeroed();
        *addr_of_mut!(PROVIDER_PATHS) = [[0; 64]; PROVIDER_MAX];
        DKRT_PATHS[0][0] = 0;
        DKRT_MENUS[0] = 0;
    }
}
