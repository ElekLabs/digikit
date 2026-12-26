//! The contract of every module with a machine table on `machines`, over its packed file (docs/design/parameter-table.md section 5): on each device it targets the entries
//! decode as the system package gives them and carry the ids of the committed list; each knob has its row, range, default and page place and is an LFO destination; the
//! machine is listed once under its label; a second load changes nothing, a refused load leaves nothing, an unload gives everything back and a reload keeps the number. The
//! modules are found by convention (`dkrt_test_support::declared_modules`), so a new one needs no test. An artifact test (`tools/nx/cargo.mjs`, `ARTIFACT_TESTS`): it
//! reads `dist/`.
mod fixture;
use core::cell::RefCell;
use dkrt_abi::declared::{text, unit_kind, DeclaredParameter};
use dkrt_abi::mem::{iw, FwMem};
use dkrt_abi::profiles::ALL;
use dkrt_abi::registry::each_record;
use dkrt_sdk::declaration as layout;
use dkrt_sdk::limits;
use dkrt_sdk::records::{
    KIND_MACHINE, KIND_PAGE, KIND_PARAM_V2, LEN_MACHINE, LEN_PAGE, LEN_PARAM_V2, SERVICE_MACHINE,
    SERVICE_PAGE, SERVICE_PARAM,
};
use dkrt_svc_machines::published::types_of;
use dkrt_svc_rows::rows_info::w;
use dkrt_test_support::contract::{
    a_refused_commit_leaves_nothing, leaves_no_residue, locked, reload_equivalence,
    reload_ten_times, Dsp, Init, Lifecycle, Module,
};
use dkrt_test_support::declared_modules::{modules_declaring, DeclaredModule, PackedTables};
use dkrt_test_support::{DeclaredFake, Provided};
pub use fixture::file::*;
use fixture::*;

/// The mark of a knob word that names a parameter record.
const KNOB_PARAM: u32 = 0x8000_0000;
/// The word of the fader template that says which LFOs may move a knob (finding 237).
const LFO_WORD: u32 = 0x1e00;

thread_local! {
    /// The entries `from_file` gives the module that loads: an `init` of the suite is a plain function.
    static DECLARED: RefCell<DeclaredFake> = RefCell::new(DeclaredFake::default());
}

fn from_file(i: &mut Init) {
    let owner = i.rec as u8 + 1;
    let declared = DECLARED.with_borrow(Clone::clone);
    i.core.declared.borrow_mut().insert(owner, declared);
}

/// The same declaration with other names, defaults and ranges: what `a` leaves behind shows against it.
fn from_file_changed(i: &mut Init) {
    let owner = i.rec as u8 + 1;
    let mut declared = DECLARED.with_borrow(Clone::clone);
    for machine in &mut declared.machines {
        (machine.label[0], machine.short_label[0]) = (b'~', b'~');
    }
    for knob in &mut declared.parameters {
        (knob.label[0], knob.short_label[0]) = (b'~', b'~');
        knob.max = (knob.max - 256).max(knob.min);
        knob.def = (knob.min + 256).min(knob.max);
    }
    i.core.declared.borrow_mut().insert(owner, declared);
}

/// The parameters of the one machine, in table order.
fn knobs() -> Vec<DeclaredParameter> {
    DECLARED.with_borrow(|d| {
        d.parameters
            .iter()
            .filter(|p| p.unit_kind == unit_kind::MACHINE)
            .copied()
            .collect()
    })
}

/// The header table of the module: the key of module A and the rows its tables take.
fn keys_declared() -> dkrt_abi::keys::KeysCopy {
    let mut keys = keys_a();
    keys.param_rows = knobs().len() as _;
    keys
}

fn module_of(keys: fn() -> dkrt_abi::keys::KeysCopy, init: fn(&mut Init), salt: u32) -> Module {
    Module {
        sel: 0,
        keys,
        groups: &[],
        init,
        dsp: Dsp {
            voices: 1,
            salt,
            ..Dsp::default()
        },
    }
}

fn be(body: &[u8], at: usize) -> u32 {
    u32::from_be_bytes(body[at..at + 4].try_into().unwrap())
}

/// The record bodies of the service `of` and `kind` in a registry section, `len` bytes of each.
fn bodies(section: &[u8], of: u32, kind: u32, len: u32) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    // SAFETY: the section the walker checked, whose records of this kind are `len` bytes with their head
    unsafe {
        each_record(section.as_ptr(), |service, k, body| {
            if service == of && k == kind {
                out.push(std::slice::from_raw_parts(body, len as usize - 8).to_vec());
            }
        });
    }
    out
}

/// Each knob has its row, range, default, page place and LFO word, and the machine is listed once under its label.
fn each_knob_has_its_row(device: u32, what: &str) {
    let f = fixture(device);
    let l = Lifecycle::<Provided<MachinesRecipe>>::new(&f);
    // SAFETY: the image's `rows_info`
    let info = |word| unsafe { iw(dkrt_svc_rows::rows_info(&l.core), word) };
    let fader = info(w::P_TABLE) + info(w::P_TPL + 1) * info(w::PF_SIZE);
    // SAFETY: a word of the fake's memory
    unsafe { l.core.wr(fader + 4 * 9, LFO_WORD) };
    let section = l
        .load_staged(0, &module_of(keys_declared, from_file, 1))
        .unwrap_or_else(|e| panic!("{what}: status {e}"));
    let params = bodies(&section, SERVICE_PARAM, KIND_PARAM_V2, LEN_PARAM_V2);
    let machines = bodies(&section, SERVICE_MACHINE, KIND_MACHINE, LEN_MACHINE);
    let pages = bodies(&section, SERVICE_PAGE, KIND_PAGE, LEN_PAGE);
    let declared = knobs();
    assert_eq!(params.len(), declared.len(), "{what}: a row for each knob");

    assert_eq!(machines.len(), 1, "{what}: one machine");
    let machine = DECLARED.with_borrow(|d| d.machines[0]);
    assert_eq!(text(&machines[0][52..76]), text(&machine.label), "{what}");
    let mut ids = [0u8; 8];
    assert_eq!(types_of(&l.core, &reg().types, 1, &mut ids), 1, "{what}");

    let owners = reg().params.consumers::<_, { limits::PARAM_ROWS }>(&l.core);
    let rows: Vec<u32> = (0..owners.len())
        .filter(|&k| owners[k] as u8 == 1)
        .map(|k| info(w::P_TABLE) + (info(w::P_DYN0) + k as u32) * info(w::PF_SIZE))
        .collect();
    assert_eq!(rows.len(), declared.len(), "{what}: the parameter rows");

    for (i, ((record, knob), row)) in params.iter().zip(&declared).zip(&rows).enumerate() {
        let what = format!("{what}: knob {i}");
        let range = (knob.min as u32, knob.max as u32, knob.def as u32);
        assert_eq!(
            (be(record, 12), be(record, 16), be(record, 20)),
            range,
            "{what}: the record"
        );
        // SAFETY: the words of the knob's own row
        let word = |n: u32| unsafe { l.core.rd(row + 4 * n) };
        assert_eq!((word(0), word(1), word(2)), range, "{what}: the row");
        assert_eq!(text(&record[24..56]), text(&knob.label), "{what}");
        assert_eq!(text(&record[56..72]), text(&knob.short_label), "{what}");
        let no_lfo = u32::from(knob.flags) & layout::PARAMETER_FLAG_NO_LFO != 0;
        assert_eq!(
            word(9),
            if no_lfo { 0 } else { LFO_WORD },
            "{what}: the LFOs"
        );

        let position = info(w::P_SLOTS + i);
        assert_eq!(be(record, 8), info(w::SLOT_BASE) + position, "{what}");
        // a device with page rows keeps the knobs in the page record, another in the machine record
        let (body, first) = match pages.first() {
            Some(page) => (page, 4),
            None => (&machines[0], 20),
        };
        assert_eq!(
            be(body, first + 4 * position as usize),
            KNOB_PARAM | i as u32,
            "{what}: its place on the page"
        );
    }
}

/// Where a packed module's image is taken to lie: the base of the contract suite's modules.
const PLACED_AT: u32 = 0x4000;

/// The entries of the packed file of `found` for `device`, as the device decodes them; their ids are those of the committed list.
fn declared(found: &DeclaredModule, device: &str) -> DeclaredFake {
    let declared = PackedTables::read(found, device, PLACED_AT).declared(PLACED_AT);
    let ids: Vec<u32> = declared.machines.iter().map(|e| e.id).collect();
    let committed: Vec<u32> = found.ids.iter().map(|id| dkheader::name_hash(id)).collect();
    assert_eq!(
        ids, committed,
        "{} on {device}: the committed id list",
        found.leaf
    );
    declared
}

#[test]
fn every_module_with_a_machine_table_fulfils_the_contract_of_a_machine() {
    let modules = modules_declaring("machine");
    assert!(!modules.is_empty(), "test/machine-minimal has a table");
    for found in &modules {
        assert_eq!(
            found.ids.len(),
            1,
            "{}: a keys table of more machines is not written yet",
            found.leaf
        );
        for device in &found.devices {
            let what = format!("{} on {device}", found.leaf);
            let profile = ALL
                .iter()
                .find(|p| p.name.to_be_bytes().starts_with(device.as_bytes()))
                .unwrap_or_else(|| panic!("{what}: no profile"));
            DECLARED.set(declared(found, device));

            let _g = locked();
            each_knob_has_its_row(profile.id, &what);
            let mut f = fixture(profile.id);
            // the module in the place of the suite's example: `a2` is the same declaration with other content, `bad` has no row for its machine
            f.a = module_of(keys_declared, from_file, 1);
            f.a2 = module_of(keys_declared, from_file_changed, 2);
            f.bad = module_of(keys_none, from_file, 1);
            leaves_no_residue::<Provided<MachinesRecipe>>(&f);
            a_refused_commit_leaves_nothing::<Provided<MachinesRecipe>>(&f);
            reload_equivalence::<Provided<MachinesRecipe>>(&f);
            reload_ten_times::<Provided<MachinesRecipe>>(&f);
        }
    }
}
