//! The DIGIKIT menu rows of packed files through the loader: a module's and a service file's are published with their file, withdrawn with it, and a bad row leaves
//! nothing. The host runs no module code, so an open of a live row is the registry's unit test.
use super::*;
use crate::package::lifecycle::Rt;
use crate::package::menu_rows::DeviceMenuRows;
use crate::package::reload::Change;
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

/// The `size` of the menu row in the packed file is set to 4: the row the packer checked is damaged afterwards.
fn damage_the_row(file: &mut Vec<u8>) {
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

/// The `EXPORTS` item of the row is renamed in the header table of the packed file: the file has no menu row any more.
fn drop_the_row(file: &mut Vec<u8>) {
    let table = table_of(file);
    let at = file.windows(table.len()).position(|w| w == table).unwrap();
    let item = table
        .windows(4)
        .position(|w| w == dkheader::MENU_ROW_EXPORT.to_be_bytes())
        .unwrap();
    let other = dkheader::MENU_ROW_EXPORT + 1;
    file[at + item..at + item + 4].copy_from_slice(&other.to_be_bytes());
    seal(file);
}

fn break_the_row(leaf: &str, file: &mut Vec<u8>) {
    if leaf == ROW_MODULE.leaf {
        damage_the_row(file);
    }
}

/// Replace the service file of the test service on the card by what `edit` makes of it.
fn edit_the_service(l: &mut Boot, edit: fn(&mut Vec<u8>)) {
    let at =
        l.m.files
            .iter()
            .position(|(n, _)| n.as_slice() == b"services/svc-test.dks")
            .unwrap();
    edit(&mut l.m.files[at].1);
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
            assert_eq!(rt.unload(0), Change::Over(OK), "{}", dev.name);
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
                Change::Over(OK),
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
fn a_module_rows_text_is_the_name_of_its_packed_file() {
    let _g = clean();
    for dev in DEVICES.iter().filter(|d| d.has_firmware()) {
        let image = Image::read(*dev, "emulator");
        unsafe {
            let (mut l, _plan) = planned(*dev, &image, &[&ROW_MODULE], &SERVICES);
            let mut rt = Box::new(Rt::new(&mut l as *mut _));
            rt.boot(&dkrt_abi::boot_paths::BootPaths::of_head(&boot_record(&[
                ROW_MODULE.leaf,
            ])));
            crate::package::boot_idx::set(u32::MAX);
            // the menu reads the name from the header tables of the device's one loader, not of the test's: that one gets the table of the same file at the same selection index
            let file = packed(*dev, ROW_MODULE.leaf, "dkm", ROW_MODULE.nx);
            let device = crate::package::loader::loader();
            device.reset_plan();
            device.tables.keep(0, &table_of(&file));
            device.tables.set_accepted(0, true);
            let texts: Vec<String> = shown().into_iter().map(|r| r.1).collect();
            device.reset_plan();
            assert_eq!(texts, ["Action tables"], "{}", dev.name);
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

#[test]
fn a_service_with_a_bad_row_is_refused_at_load_and_leaves_no_row() {
    let _g = clean();
    for dev in DEVICES.iter().filter(|d| d.has_firmware()) {
        let image = Image::read(*dev, "emulator");
        unsafe {
            let both = [&ROW_MODULE, &SVC_USER];
            let mut files = card_of(*dev, &both, &SERVICES);
            for (name, bytes) in files.iter_mut() {
                if name == "services/svc-test.dks" {
                    damage_the_row(bytes);
                }
            }
            let (mut l, plan) = planned_over(*dev, &image, &both, files);
            let run = boot_run(&mut l, &plan, &both, false);
            assert_eq!(run.verdict(0), Verdict::Accepted, "{}", dev.name);
            // the module that needs the refused service does not load
            assert_ne!(run.code(1), OK, "{}", dev.name);
            assert_eq!(DeviceMenuRows.count(), 1, "{}", dev.name);
        }
        let _ = clean_state();
    }
}

#[test]
fn a_service_reload_keeps_the_row_of_a_refused_file_and_drops_it_for_a_file_without_one() {
    let _g = clean();
    for dev in DEVICES.iter().filter(|d| d.has_firmware()) {
        let image = Image::read(*dev, "emulator");
        unsafe {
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
            let path = "services/svc-test.dks\0";
            let loaded = shown();
            assert_eq!(loaded.len(), 2, "{}", dev.name);

            let whole = l.m.files.clone();
            edit_the_service(&mut l, damage_the_row);
            assert_eq!(
                l.provider_check(service, path.as_ptr()),
                E_FORMAT,
                "{}",
                dev.name
            );
            assert_eq!(shown(), loaded, "{}", dev.name);

            l.m.files = whole;
            edit_the_service(&mut l, drop_the_row);
            assert_eq!(l.provider_check(service, path.as_ptr()), OK, "{}", dev.name);
            assert_eq!(
                rt.reload_closure(service, path.as_ptr()),
                Change::Over(OK),
                "{}",
                dev.name
            );
            let after = shown();
            assert_eq!(after.len(), 1, "{}", dev.name);
            assert_eq!(
                DeviceMenuRows.open(loaded[0].0),
                E_NOT_FOUND,
                "{}",
                dev.name
            );
        }
        let _ = clean_state();
    }
}
