use super::*;
use crate::package::declarations;
use crate::package::lifecycle::Rt;
use crate::package::reload::Change;
use dkrt_abi::boot_paths::BootPaths;
use dkrt_abi::declared::{text, unit_kind, DeclaredCounts, DeclaredParameter};
use dkrt_sdk::{E_FORMAT, E_NOT_FOUND, OK};
use module_tables::Wanted;

/// A compiled module with two settings in its parameter table and no `init`.
const DECLARED_TABLES: Fixture = Fixture {
    leaf: "declared-tables",
    nx: "test/declared-tables",
};

fn parameter(owner: u8, i: u32) -> Result<DeclaredParameter, i32> {
    let mut out = DeclaredParameter::EMPTY;
    match declarations::entry(owner, i, Wanted::Parameter(&mut out)) {
        OK => Ok(out),
        status => Err(status),
    }
}

/// The packed file as the compiler and the packer left it, loaded through the package manager: its entries are given from the load until the module goes.
#[test]
fn a_packed_module_gives_its_declaration_from_its_load_until_it_goes() {
    let _g = clean();
    for dev in DEVICES.iter().filter(|d| d.has_firmware()) {
        let image = Image::read(*dev, "emulator");
        unsafe {
            let (mut l, _plan) = planned(*dev, &image, &[&DECLARED_TABLES], &[]);
            let record = boot_record(&[DECLARED_TABLES.leaf]);
            let mut rt = Box::new(Rt::new(&mut l as *mut _));
            rt.boot(&BootPaths::of_head(&record));
            boot_idx::set(u32::MAX);
            assert_eq!(declarations::counts(0).parameters, 2, "{}", dev.name);
            let amount = parameter(1, 1).unwrap();
            assert_eq!(
                (
                    amount.id,
                    text(&amount.label),
                    text(&amount.short_label),
                    (amount.min, amount.max, amount.def),
                    (amount.unit_kind, amount.scope),
                ),
                (
                    name_hash("amount"),
                    &b"Amount"[..],
                    &b"AMT"[..],
                    (0, 127 << 8, 64 << 8),
                    (unit_kind::SETTING, 1),
                ),
                "{}",
                dev.name
            );
            assert_eq!(rt.unload(0), Change::Over(OK), "{}", dev.name);
            assert_eq!(parameter(1, 1), Err(E_NOT_FOUND), "{}", dev.name);
            assert_eq!(declarations::counts(0), DeclaredCounts::default());
        }
        let _ = clean_state();
    }
}

fn break_the_parameters_count(leaf: &str, file: &mut Vec<u8>) {
    if leaf == DECLARED_TABLES.leaf {
        damage_count(file, "dk_module_parameters_count");
    }
}

/// A table damaged after it was packed refuses its module at the load with `E_FORMAT`; nothing of it is held.
#[test]
fn a_module_with_a_damaged_declaration_is_refused() {
    let _g = clean();
    for dev in DEVICES.iter().filter(|d| d.has_firmware()) {
        let image = Image::read(*dev, "emulator");
        unsafe {
            let modules = [&DECLARED_TABLES];
            let (mut l, plan) =
                planned_with(*dev, &image, &modules, &[], &break_the_parameters_count);
            let run = boot_run(&mut l, &plan, &modules, false);
            assert_eq!(run.code(0), E_FORMAT, "{}", dev.name);
            assert_eq!(parameter(1, 0), Err(E_NOT_FOUND), "{}", dev.name);
        }
        let _ = clean_state();
    }
}
