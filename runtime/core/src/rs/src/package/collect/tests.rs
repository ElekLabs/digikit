use super::*;
use crate::test_lock::LOCK;
use dkrt_sdk::records::{KIND_PARAM, SERVICE_LFO_SHAPE, SERVICE_PARAM};

const KEY: u32 = 0x00ab_cd00;
const FXID: u32 = 0x1234;

fn keys(mk: &[u32], fk: &[u32], rows: (u32, u32, u32)) -> KeysCopy {
    let mut k = KeysCopy::empty();
    k.machine_rows = rows.0;
    k.param_rows = rows.1;
    k.page_rows = rows.2;
    for key in mk {
        k.add_key(dkheader::SERVICE_MACHINE, dkheader::KIND_MACHINE, *key)
            .unwrap();
    }
    for key in fk {
        k.add_key(dkheader::SERVICE_EFFECT, dkheader::KIND_EFFECT, *key)
            .unwrap();
    }
    k
}

fn dsp(k: &KeysCopy, nvoice: usize, voice_key: impl Fn(usize) -> u32, nfx: usize) -> i32 {
    use crate::package::fixture_provider::Nothing;
    // the machines row is the test table's own; the effect service is only declared here, with the kind pair the generated table gives it
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    let _ = crate::package::handlers::services();
    let rec = dkrt_abi::PROVIDER_BASE + 1;
    // SAFETY: the row, its tables and its instance are leaked; the test holds the lock of the package tests
    unsafe {
        crate::package::provider_rows::add(
            rec,
            Nothing::owning("fx", &dkheader::KINDS_FX).source(),
            Some(10),
        );
    }
    let r = check_dsp_keys(
        k.dsp_role_keys(&crate::package::handlers::services()),
        nvoice,
        voice_key,
        nfx,
    );
    unsafe { crate::package::provider_rows::remove(rec) };
    r
}

#[test]
fn a_dsp_section_must_match_the_keys_table() {
    let k = keys(&[KEY], &[FXID, 0x77], (1, 0, 0));
    assert_eq!(dsp(&k, 1, |_| KEY, 2), OK);
    assert_eq!(
        dsp(&k, 1, |_| KEY ^ 1, 2),
        E_DSP_TYPE,
        "a voice of a machine that is not in the table"
    );
    assert_eq!(
        dsp(&k, 1, |_| KEY, 1),
        E_DECL_ID,
        "an effect record fewer than the table's effects"
    );
    assert_eq!(
        dsp(&k, 0, |_| 0, 3),
        E_DECL_ID,
        "an effect record more than the table's effects"
    );
}

#[test]
fn a_generic_record_of_an_unknown_or_a_typed_kind_is_refused_and_the_error_is_kept() {
    // `add_record` reads the service table, a static that the tests of the service rows replace under this lock
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    let body = [0u8; 0x100];
    // no service owns kind 999
    let mut a = Collect::new();
    assert_eq!(
        a.add_record(SERVICE_LFO_SHAPE, 999, body.as_ptr(), 8),
        E_FORMAT
    );
    assert_eq!(a.err, E_FORMAT);
    assert_eq!(a.ng, 0);
    // a typed kind has its builders: even with the right length it is not taken as a generic record
    let mut b = Collect::new();
    assert_eq!(
        b.add_record(SERVICE_PARAM, KIND_PARAM, body.as_ptr(), 0x50 - 8),
        E_FORMAT
    );
    assert_eq!(b.ng, 0);
    // without an active collection the import refuses and changes nothing
    unsafe {
        end();
        assert_eq!(
            dk_record_add(
                core::ptr::null_mut(),
                SERVICE_PARAM,
                KIND_PARAM,
                body.as_ptr(),
                8
            ),
            E_CONTEXT
        );
    }
}

#[test]
fn a_header_table_of_runtime_0_7_or_none_is_a_contract_error_and_a_damaged_one_a_format_error() {
    // no table (the old "no machine, no effect" file), and the old table that begins with the row counts
    assert_eq!(KeysCopy::from_bytes(&[], 1).err(), Some(E_CONTRACT));
    let old = [0u8, 2, 0, 3, 0, 4, 0, 1, 0, 0, 0, 0, 0, 0, 0, 1];
    assert_eq!(KeysCopy::from_bytes(&old, 1).err(), Some(E_CONTRACT));
    // the current table: rows from USES, keys from KEYS
    let mut t = [0u8; 128];
    let n = dkheader::write_keys((2, 5, 1), 0, &[0x100, 0x200], &[7], &mut t).unwrap();
    let k = KeysCopy::from_bytes(&t[..n], 1).unwrap();
    assert_eq!((k.machine_rows, k.param_rows, k.page_rows), (2, 5, 1));
    assert_eq!(
        k.keys_of(dkheader::SERVICE_MACHINE, dkheader::KIND_MACHINE),
        &[0x100, 0x200]
    );
    assert_eq!(
        k.keys_of(dkheader::SERVICE_EFFECT, dkheader::KIND_EFFECT),
        &[7]
    );
    // a damaged table (cut) is a format error, not a contract error
    assert_eq!(KeysCopy::from_bytes(&t[..n - 4], 1).err(), Some(E_FORMAT));
}

#[test]
fn what_init_declared_must_be_what_the_header_table_carries() {
    use dkheader::{write_table, KindDecl, Pair, Slot, Table};
    // a header table with one kind (kind 90, 24 bytes, handler at image offset 0x40), one slot (entry 0x60) and one export
    let t = Table {
        kinds: &[KindDecl {
            kind: 90,
            len: 24,
            entry: 0x40,
        }],
        slots: &[Slot {
            id: 3,
            flags: 1,
            entry: 0x60,
        }],
        exports: &[Pair { a: 0xaabb, b: 0x50 }],
        // a slot with an entry needs a version 2 table, which PROVIDES makes
        provides: &[Pair { a: 0x5e, b: 0 }],
        ..Table::default()
    };
    let mut b = [0u8; 128];
    let n = write_table(&t, &mut b).unwrap();
    let keys = KeysCopy::from_bytes(&b[..n], 1).unwrap();
    let base = 0x1000;
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    // nothing declared: the table's entries are missing
    assert!(!decl_matches(&Collect::new(), &keys, base));
    // the same items, with the addresses of the loaded image
    let declared = || {
        let mut c = Collect::new();
        c.decl.add(Declare::KIND, 90, 24, base + 0x40);
        c.decl.add(Declare::SLOT, 3, 1, base + 0x60);
        c.decl.add(Declare::EXPORT, 0xaabb, base + 0x50, 0);
        c
    };
    assert!(decl_matches(&declared(), &keys, base));
    assert_eq!(decl_diff(&declared(), &keys, base), None);
    // the diff names the first item that is not in both: the export the table has and `init` did not declare (the 0x100 bit), or the hook `init` declared more
    let mut d = declared();
    d.decl.n -= 1;
    assert_eq!(
        decl_diff(&d, &keys, base),
        Some((Declare::EXPORT as u32 | 0x100, 0xaabb))
    );
    let mut d = declared();
    d.decl.add(Declare::HOOK, 1, base, 0);
    assert_eq!(decl_diff(&d, &keys, base), Some((Declare::HOOK as u32, 1)));
    // another handler, another length, an item more
    let mut d = declared();
    d.decl.items[0].c = base + 0x44;
    assert!(!decl_matches(&d, &keys, base));
    let mut d = declared();
    d.decl.items[0].b = 28;
    assert!(!decl_matches(&d, &keys, base));
    // the slot's entry is compared too
    let mut d = declared();
    d.decl.items[1].c = base + 0x64;
    assert!(!decl_matches(&d, &keys, base));
    let mut d = declared();
    d.decl.add(Declare::HOOK, 1, base, 0);
    assert!(!decl_matches(&d, &keys, base));
    // a module with no table entries and no declarations passes
    let none = KeysCopy::empty();
    assert!(decl_matches(&Collect::new(), &none, base));
    // the row and the instance of a service file are no entries of the table: they do not count against it
    let mut d = declared();
    d.decl.provider_row(
        crate::package::fixture_provider::Nothing::named("nothing").row(),
        0x10 as *mut u8,
    );
    assert!(decl_matches(&d, &keys, base));
    // outside init the imports refuse
    unsafe {
        end();
        assert_eq!(
            dk_service_declare_slot(core::ptr::null_mut(), 1, 0, core::ptr::null()),
            E_CONTEXT
        );
    }
}

#[test]
fn a_service_file_declares_one_row_in_init_and_only_there() {
    use crate::package::fixture_provider::Nothing;
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    let row = Nothing::named("nothing").row();
    let mut instance = 0u64;
    let instance = &mut instance as *mut u64 as *mut u8;
    unsafe {
        // outside init
        end();
        assert_eq!(
            dk_provider_declare_row(core::ptr::null_mut(), row, instance),
            E_CONTEXT
        );
        // inside init the context must be live; a null row and a second row are refused and kept as the load's error
        let mut b = Box::new(Collect::new());
        begin(&mut *b);
        let ctx = crate::package::entry::bind(0) as *mut u8;
        assert_eq!(
            dk_provider_declare_row(ctx, core::ptr::null(), instance),
            E_DECL_KIND
        );
        assert_eq!(b.err, E_DECL_KIND);
        b.err = 0;
        assert_eq!(
            dk_provider_declare_row(core::ptr::null_mut(), row, instance),
            E_CONTEXT
        );
        assert_eq!(dk_provider_declare_row(ctx, row, instance), OK);
        let (declared, kept) = b.decl.provider_row_ptr().unwrap();
        assert!(core::ptr::eq(declared, row) && kept == instance);
        assert_eq!(dk_provider_declare_row(ctx, row, instance), E_DECL_KIND);
        end();
        crate::package::entry::unbind(0);
        assert_eq!(b.decl.n, 2, "the row and its instance");
    }
}

/// A patch is declared in init with a length of 1, 2 or 4 and a value that fits it; the table has a `HOOKS` item with the patch entry for it (the value is no part of the file), so
/// the declarations match the table without the value and a patch the table does not name, or a hook where the table has a patch, is a difference.
#[test]
fn a_patch_is_declared_in_init_with_a_length_that_fits_its_value_and_matches_a_hooks_item_with_the_patch_entry(
) {
    use dkheader::HOOK_ENTRY_PATCH;
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    let base = 0x4100_0000;
    unsafe {
        let mut b = Box::new(Collect::new());
        begin(&mut *b);
        let ctx = crate::package::entry::bind(0) as *mut u8;
        assert_eq!(
            dk_service_declare_patch(core::ptr::null_mut(), 5, 1, 1),
            E_CONTEXT
        );
        for (value, len) in [(0xff, 1), (0xffff, 2), (0xffff_ffff, 4), (0, 4)] {
            assert_eq!(
                dk_service_declare_patch(ctx, 5, value, len),
                OK,
                "{value:#x} in {len}"
            );
        }
        assert_eq!(b.err, 0);
        for (value, len) in [(0x100, 1), (0x1_0000, 2), (1, 0), (1, 3), (1, 8)] {
            b.err = 0;
            assert_eq!(
                dk_service_declare_patch(ctx, 5, value, len),
                E_FORMAT,
                "{value:#x} in {len}"
            );
            assert_eq!(b.err, E_FORMAT, "the first error is kept");
        }
        end();
        crate::package::entry::unbind(0);
        assert_eq!(b.decl.n, 4, "a refused patch declares nothing");
    }
    let mut d = Collect::new();
    d.decl.patch(7, 0xdead, 2);
    d.decl.hook(9, base + 0x40);
    let table = |entries: &[(u32, u32)]| {
        let mut k = KeysCopy::empty();
        for (a, b) in entries {
            k.decl.add(Declare::HOOK, *a, *b, 0);
        }
        k
    };
    assert!(
        decl_matches(&d, &table(&[(7, HOOK_ENTRY_PATCH), (9, 0x40)]), base),
        "the table names the patch with the patch entry and not its value"
    );
    assert!(
        !decl_matches(&d, &table(&[(7, 0x40), (9, 0x40)]), base),
        "a hook where init declares a patch"
    );
    assert!(
        !decl_matches(&d, &table(&[(9, 0x40)]), base),
        "a patch the table does not name"
    );
    assert!(
        !decl_matches(&Collect::new(), &table(&[(7, HOOK_ENTRY_PATCH)]), base),
        "a patch the init did not declare"
    );
}

#[test]
fn a_kind_is_generic_because_its_service_declares_it_and_the_runtime_names_none() {
    use crate::package::fixture_provider::Nothing;
    use dkrt_sdk::records::KIND_GENERIC;
    // a service the runtime has never heard of: a generic kind (record of 12 bytes, 4 of body) and a typed one; the flag is the service's, in its kind pair
    static KINDS: [(u32, u32); 2] = [(1, 12 | KIND_GENERIC), (2, 12)];
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    let _ = crate::package::handlers::services(); // the first call adds the test row
    let rec = dkrt_abi::PROVIDER_BASE;
    // SAFETY: the row, its tables and its instance are leaked; the test holds the lock of the package tests
    unsafe {
        crate::package::provider_rows::add(
            rec,
            Nothing::owning("some-new-service", &KINDS).source(),
            Some(10),
        );
    }
    let service = dkheader::name_hash("some-new-service");
    let body = [0u8; 4];
    let mut c = Collect::new();
    assert_eq!(c.add_record(service, 1, body.as_ptr(), 4), OK);
    assert_eq!(c.ng, 1);
    // the typed kind of the same service has its builders, a wrong length is refused for the generic one
    assert_eq!(c.add_record(service, 2, body.as_ptr(), 4), E_FORMAT);
    let mut d = Collect::new();
    assert_eq!(d.add_record(service, 1, body.as_ptr(), 8), E_FORMAT);
    unsafe { crate::package::provider_rows::remove(rec) };
}

#[test]
fn a_dsp_section_binds_to_the_kinds_its_service_declares_and_the_runtime_names_none() {
    use crate::package::fixture_provider::Nothing;
    use dkrt_sdk::records::{KIND_DSP_FX, KIND_DSP_VOICE};
    // a service the runtime has never heard of: kind 1 carries the DSP voices, kind 2 the effects, kind 3 neither
    static KINDS: [(u32, u32); 3] = [(1, 12 | KIND_DSP_VOICE), (2, 12 | KIND_DSP_FX), (3, 12)];
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    let _ = crate::package::handlers::services(); // the first call adds the test row
    let rec = dkrt_abi::PROVIDER_BASE;
    // SAFETY: the row, its tables and its instance are leaked; the test holds the lock of the package tests
    unsafe {
        crate::package::provider_rows::add(
            rec,
            Nothing::owning("some-dsp-service", &KINDS).source(),
            Some(10),
        );
    }
    let service = dkheader::name_hash("some-dsp-service");
    let mut k = KeysCopy::empty();
    k.add_key(service, 1, 0xaa).unwrap();
    k.add_key(service, 2, 0xb1).unwrap();
    k.add_key(service, 2, 0xb2).unwrap();
    k.add_key(service, 3, 0xcc).unwrap();
    let services = crate::package::handlers::services();
    let (voice, fx) = k.dsp_role_keys(&services);
    assert_eq!((voice, fx), (&[0xaa][..], &[0xb1, 0xb2][..]));
    assert_eq!(check_dsp_keys((voice, fx), 1, |_| 0xaa, 2), OK);
    assert_eq!(check_dsp_keys((voice, fx), 1, |_| 0xcc, 2), E_DSP_TYPE);
    assert_eq!(check_dsp_keys((voice, fx), 1, |_| 0xaa, 1), E_DECL_ID);
    // a table with only an undeclared kind binds to nothing
    let mut other = KeysCopy::empty();
    other.add_key(service, 3, 1).unwrap();
    assert_eq!(other.dsp_role_keys(&services), (&[][..], &[][..]));
    unsafe { crate::package::provider_rows::remove(rec) };
}

#[test]
fn the_generic_records_are_appended_to_the_block_the_services_write_in_the_order_they_were_added() {
    use dkrt_abi::service::RecordSink;
    use dkrt_sdk::records::{KIND_LFO_SHAPE, LEN_LFO_SHAPE};
    // the record length comes from the lfo service, a loaded file: its row must be in the table, and no other test may change the table meanwhile
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    let _l = crate::package::handlers::lfo_tests::Loaded::new();
    let mut c = Collect::new();
    let mut shape = std::vec![0u8; LEN_LFO_SHAPE as usize - 8];
    shape[3] = 7;
    assert_eq!(
        c.add_record(
            SERVICE_LFO_SHAPE,
            KIND_LFO_SHAPE,
            shape.as_ptr(),
            shape.len() as u32
        ),
        OK
    );
    shape[3] = 9;
    assert_eq!(
        c.add_record(
            SERVICE_LFO_SHAPE,
            KIND_LFO_SHAPE,
            shape.as_ptr(),
            shape.len() as u32
        ),
        OK
    );
    let mut measured = RecordSink::measure();
    c.write_generic(&mut measured);
    assert_eq!(
        (measured.at, measured.count),
        (RecordSink::HEADER + 2 * LEN_LFO_SHAPE as usize, 2)
    );
    let mut buf = std::vec![0u8; measured.at];
    let mut out = RecordSink::over(buf.as_mut_ptr(), buf.len());
    c.write_generic(&mut out);
    assert_eq!(
        (out.at, out.count),
        (measured.at, 2),
        "the pass that writes sizes what the pass that measures counted"
    );
    let at = RecordSink::HEADER;
    // the head of version 2: the service that owns the kind, then the local kind and the length of the record
    assert_eq!(
        &buf[at..at + 4],
        &dkrt_sdk::records::SERVICE_LFO_SHAPE.to_be_bytes()
    );
    assert_eq!(
        &buf[at + 4..at + 8],
        &(KIND_LFO_SHAPE << 16 | LEN_LFO_SHAPE).to_be_bytes()
    );
    assert_eq!(buf[at + 8 + 3], 7);
    assert_eq!(buf[at + LEN_LFO_SHAPE as usize + 8 + 3], 9);
}

/// A service declares every hook it has under one plain name; the table lists a name for each of disjoint devices, and the commit takes the declaration that matches the entry of
/// the device it runs on.
#[test]
fn a_plain_hook_declaration_matches_the_entry_of_the_table_for_its_own_device() {
    use dkheader::HOOK_DEVICES_SHIFT;
    let base = 0x1000;
    // the table: one name with an entry for each of two devices (ids 1 and 2), a hook of the first only, a hook for every device
    let table = |device: u32| {
        let mut k = KeysCopy::empty();
        k.decl
            .add(Declare::HOOK, 7, 0x40 | 1 << HOOK_DEVICES_SHIFT, 0);
        k.decl
            .add(Declare::HOOK, 7, 0x44 | 2 << HOOK_DEVICES_SHIFT, 0);
        k.decl
            .add(Declare::HOOK, 8, 0x50 | 1 << HOOK_DEVICES_SHIFT, 0);
        k.decl.add(Declare::HOOK, 9, 0x60, 0);
        k.set_aside_foreign_hooks(device).unwrap();
        k
    };
    let plain = || {
        let mut c = Collect::new();
        c.decl.add(Declare::HOOK, 7, base + 0x40, 0);
        c.decl.add(Declare::HOOK, 7, base + 0x44, 0);
        c.decl.add(Declare::HOOK, 8, base + 0x50, 0);
        c.decl.add(Declare::HOOK, 9, base + 0x60, 0);
        c
    };
    for device in [1, 2] {
        let keys = table(device);
        assert!(
            decl_matches(&plain(), &keys, base),
            "device {device}: every hook declared, the other device's dropped"
        );
        assert_eq!(decl_diff(&plain(), &keys, base), None);
    }
    // the table of device 2 has no entry for hook 8: its declaration is dropped, and a wrong entry for an own hook is a mismatch
    let keys = table(2);
    assert_eq!(keys.decl.n, 2);
    let mut wrong = plain();
    wrong.decl.items[1].b = base + 0x48;
    assert!(
        !decl_matches(&wrong, &keys, base),
        "an entry that no item of the table has"
    );
    assert_eq!(
        decl_diff(&wrong, &keys, base),
        Some((Declare::HOOK as u32, 7))
    );
    // a hook that no device's item lists is refused, also when only another device lists a different one
    let mut extra = plain();
    extra.decl.add(Declare::HOOK, 10, base + 0x70, 0);
    assert!(!decl_matches(&extra, &keys, base));
    // an own hook that the file forgot is a mismatch, a foreign one it forgot is not
    let mut missing = plain();
    missing.decl.items[3] = missing.decl.items[2];
    missing.decl.n = 3;
    assert!(
        !decl_matches(&missing, &keys, base),
        "hook 9 (every device) is not declared"
    );
    let mut no_foreign = Collect::new();
    no_foreign.decl.add(Declare::HOOK, 7, base + 0x44, 0);
    no_foreign.decl.add(Declare::HOOK, 9, base + 0x60, 0);
    assert!(
        decl_matches(&no_foreign, &keys, base),
        "a file may leave out the hooks of other devices"
    );
}

/// More items set aside than `KeysCopy::FOREIGN_MAX` are refused with `E_PLAN_FIT`: the comparison is never made with the part that did not fit dropped.
#[test]
fn overflowing_the_set_aside_items_is_refused() {
    use dkheader::HOOK_DEVICES_SHIFT;
    let make = |hooks: u32| {
        let mut k = KeysCopy::empty();
        for h in 0..hooks {
            k.decl.add(
                Declare::HOOK,
                h,
                (0x40 + 4 * h) | 1 << HOOK_DEVICES_SHIFT,
                0,
            );
        }
        k
    };
    let max = KeysCopy::FOREIGN_MAX as u32;
    let mut k = make(max);
    assert_eq!(
        k.set_aside_foreign_hooks(2),
        Ok(()),
        "present: as many as fit"
    );
    assert_eq!(k.nforeign, KeysCopy::FOREIGN_MAX);
    let mut k = make(max + 1);
    assert_eq!(
        k.set_aside_foreign_hooks(2),
        Err(dkrt_sdk::E_PLAN_FIT),
        "absent: the one past the limit"
    );
    // the other ways to set an item aside share the limit
    let mut k = make(max);
    k.set_aside_foreign_hooks(2).unwrap();
    assert_eq!(k.set_aside_slot(5), Err(dkrt_sdk::E_PLAN_FIT));
    assert_eq!(k.set_aside_hook(5, 0x40), Err(dkrt_sdk::E_PLAN_FIT));
}

/// An item set aside answers only for its own kind: a slot id is no hook, and a hook entry is no slot.
#[test]
fn a_slot_set_aside_is_no_hook_and_a_hook_no_slot() {
    let mut k = KeysCopy::empty();
    k.set_aside_slot(7).unwrap();
    k.set_aside_hook(8, 0x40).unwrap();
    assert!(
        k.lists_slot_for_other_device(7) && !k.lists_for_other_device(7, u32::MAX),
        "a slot is not a hook entry (the old sentinel)"
    );
    assert!(k.lists_for_other_device(8, 0x40) && !k.lists_slot_for_other_device(8));
    assert!(
        !k.lists_for_other_device(8, 0x44),
        "another entry of the hook"
    );
}
