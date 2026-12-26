//! The DIGIKIT menu rows of packed files through the loader: a module's and a service file's are published with their file, withdrawn with it, and a bad row leaves
//! nothing. The host runs no module code, so an open of a live row is the registry's unit test.
use super::*;
use crate::package::lifecycle::Rt;
use crate::package::menu_rows::DeviceMenuRows;
use dkrt_menu_list::{MenuRowKey, MenuRows, RowText, ROOT_TEXT_BYTES};
use dkrt_sdk::{E_FORMAT, E_NOT_FOUND, OK};

/// The fixture with actions, bindings and a menu row.
const ROW_MODULE: Fixture = Fixture {
    leaf: "action-tables",
    nx: "test/action-tables",
};

/// The rows the menu sees: each key with its text (a module's text is read from the header tables of the device's one loader, which the test's is not).
fn shown() -> Vec<(MenuRowKey, String)> {
    (0..DeviceMenuRows.count())
        .map(|i| {
            let mut text = RowText::<ROOT_TEXT_BYTES>::EMPTY;
            let key = DeviceMenuRows.row(i, &mut text).unwrap();
            (key, text.as_str().to_string())
        })
        .collect()
}

/// The `size` of the menu row in the packed file of the fixture is set to 4: the row the packer checked is damaged afterwards.
fn break_the_row(leaf: &str, file: &mut Vec<u8>) {
    if leaf != ROW_MODULE.leaf {
        return;
    }
    let table = table_of(file);
    let at = PackageHeader::parse(&table)
        .unwrap()
        .exports()
        .find(|p| p.a == name_hash("dk_module_menu_row"))
        .unwrap()
        .b as usize;
    let image = be(file, dkheader::H_IMAGE_OFF) as usize;
    file[image + at..image + at + 4].copy_from_slice(&4u32.to_be_bytes());
    seal(file);
}

#[test]
fn a_row_is_published_and_withdrawn_with_its_file_and_a_file_loaded_again_has_a_new_key() {
    let _g = clean();
    for dev in DEVICES.iter().filter(|d| d.has_firmware()) {
        let image = Image::read(*dev, "emulator");
        unsafe {
            // the test service has a row and no DSP part, so it can be reloaded; a module needs it
            let both = [&ROW_MODULE, &SVC_USER];
            let (mut l, plan) = planned(*dev, &image, &both, &SERVICES);
            let _dsp = dsp_env(*dev, &l, &plan);
            let rec = boot_record(&[ROW_MODULE.leaf, SVC_USER.leaf]);
            let mut rt = Box::new(Rt::new(&mut l as *mut _));
            rt.boot(&dkrt_abi::boot_paths::BootPaths::of_head(&rec));
            crate::package::boot_idx::set(u32::MAX);
            l.phase = Phase::Closed;
            let service = (0..plan.np)
                .find(|j| l.found.path(*j) == b"services/svc-test.dks")
                .expect("svc-test.dks is found")
                + PROVIDER_BASE;

            // the service comes up before the modules; its user declares no row
            let boot = shown();
            assert_eq!(boot.len(), 2, "{}", dev.name);
            assert_eq!(boot[0].1, "SVC TEST", "{}", dev.name);
            let (service_row, module) = (boot[0].0, boot[1].0);

            // a module taken down and loaded again
            let before = DeviceMenuRows.revision();
            assert_eq!(rt.unload(0), OK, "{}", dev.name);
            assert_eq!(shown(), [(service_row, "SVC TEST".to_string())]);
            assert_ne!(DeviceMenuRows.revision(), before, "{}", dev.name);
            assert_eq!(DeviceMenuRows.open(module), E_NOT_FOUND, "{}", dev.name);
            let path = "modules/action-tables.dkm\0";
            assert_eq!(rt.reload_load(0, path.as_ptr()), OK, "{}", dev.name);
            let again = shown()[1].0;
            assert_eq!(again.path(), module.path(), "{}", dev.name);
            assert_ne!(again, module, "{}", dev.name);

            // the service reloaded with its consumers
            let path = "services/svc-test.dks\0";
            assert_eq!(
                rt.reload_closure(service, path.as_ptr()),
                OK,
                "{}",
                dev.name
            );
            let after = shown();
            assert_eq!(after.len(), 2, "{}", dev.name);
            let new = after.iter().find(|r| r.1 == "SVC TEST").unwrap().0;
            assert_eq!(new.path(), service_row.path(), "{}", dev.name);
            assert_ne!(new, service_row, "{}", dev.name);
            assert_eq!(
                DeviceMenuRows.open(service_row),
                E_NOT_FOUND,
                "{}",
                dev.name
            );
        }
        let _ = clean_state();
    }
}

#[test]
fn a_bad_row_refuses_the_load_and_a_reload_before_the_old_module_goes() {
    let _g = clean();
    for dev in DEVICES.iter().filter(|d| d.has_firmware()) {
        let image = Image::read(*dev, "emulator");
        unsafe {
            let (mut l, plan) =
                planned_with(*dev, &image, &[&ROW_MODULE], &SERVICES, &break_the_row);
            let before = DeviceMenuRows.revision();
            let run = boot_run(&mut l, &plan, &[&ROW_MODULE], false);
            assert_eq!(run.code(0), E_FORMAT, "{}", dev.name);
            assert_eq!(DeviceMenuRows.count(), 0, "{}", dev.name);
            assert_eq!(DeviceMenuRows.revision(), before, "{}", dev.name);
        }
        let _ = clean_state();
        unsafe {
            let (mut l, plan) = planned(*dev, &image, &[&ROW_MODULE], &SERVICES);
            let rec = boot_record(&[ROW_MODULE.leaf]);
            let mut rt = Box::new(Rt::new(&mut l as *mut _));
            rt.boot(&dkrt_abi::boot_paths::BootPaths::of_head(&rec));
            crate::package::boot_idx::set(u32::MAX);
            l.phase = Phase::Closed;
            let loaded = shown();
            assert_eq!(loaded.len(), 1, "{}", dev.name);
            let mut damaged = packed(*dev, ROW_MODULE.leaf, "dkm", ROW_MODULE.nx);
            break_the_row(ROW_MODULE.leaf, &mut damaged);
            swap_module(&mut l, 0, ROW_MODULE.leaf, damaged);
            let path = "modules/action-tables.dkm\0";
            assert_eq!(l.reload_check(0, path.as_ptr()), E_FORMAT, "{}", dev.name);
            assert_eq!(shown(), loaded, "{}", dev.name);
        }
        let _ = clean_state();
    }
}
