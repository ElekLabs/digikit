//! A producer built against a later layout (an entry appended to a group, several groups grown, a table that grew): the package accepts it, reads its own entries
//! at their own offsets and copies exactly the bytes of its own layout. A group that is too small or missing is refused, group by group.
use super::{open, real, TABLE};
use dkrt_abi::resident::{Group, Reason, Resident, ResidentTable, RESIDENT_MINOR};

/// A group as a producer with `E` appended to its `T` builds it: the same words, a larger size and the extra entry after the last known one.
#[repr(C)]
struct Grown<T, E> {
    size: u32,
    entries: T,
    extra: E,
}

/// The bytes the producer's extra entry holds: no entry of the package has this value, so a copy that reaches it shows.
const EXTRA: u8 = 0xa5;

/// The real group `g` grown by `E` filled with `EXTRA` (leaked: a table keeps `'static` groups).
fn grown<T, E: Copy>(g: *const Group<T>, extra: E) -> *const Group<T> {
    let mut out = core::mem::MaybeUninit::<Grown<T, E>>::zeroed();
    // SAFETY: `Group<T>` is the prefix of `Grown<T, E>` (both `repr(C)`: the size word, then the entries); the extra entry is written after it.
    unsafe {
        let p = out.as_mut_ptr();
        core::ptr::copy_nonoverlapping(
            g as *const u8,
            p as *mut u8,
            core::mem::size_of::<Group<T>>(),
        );
        (*p).size = (core::mem::size_of::<T>() + core::mem::size_of::<E>()) as u32;
        core::ptr::addr_of_mut!((*p).extra).write(extra);
        std::boxed::Box::leak(std::boxed::Box::new(out.assume_init())) as *const Grown<T, E>
            as *const Group<T>
    }
}

/// The real group `g` with a size word of `size_of::<T>() - 1`: one byte short of the package's layout.
fn short<T>(g: *const Group<T>) -> (*const Group<T>, u32) {
    let need = core::mem::size_of::<T>();
    let mut out = core::mem::MaybeUninit::<Group<T>>::zeroed();
    // SAFETY: a bitwise copy of a group of function pointers is a group; the size word is its first four bytes.
    unsafe {
        core::ptr::copy_nonoverlapping(
            g as *const u8,
            out.as_mut_ptr() as *mut u8,
            core::mem::size_of::<Group<T>>(),
        );
        (out.as_mut_ptr() as *mut u32).write(need as u32 - 1);
        (
            std::boxed::Box::leak(std::boxed::Box::new(out.assume_init())) as *const Group<T>,
            need as u32 - 1,
        )
    }
}

/// A copy of the real table's words, to change.
fn copy() -> ResidentTable {
    // SAFETY: the table holds integers and pointers to statics; a bitwise copy is a table.
    unsafe { core::ptr::read(&TABLE) }
}

/// A `Resident` and the zeroed bytes after it: a copy that is too long writes into them.
#[repr(C)]
struct Guarded {
    resident: core::mem::MaybeUninit<Resident>,
    guard: [u8; 64],
}

/// The bytes of the groups `table` gives for the package, and whether the guard after them is untouched.
fn opened(table: &ResidentTable) -> (std::vec::Vec<u8>, bool) {
    let mut g: Guarded = unsafe { core::mem::zeroed() };
    unsafe { dkrt_abi::resident::check(table, RESIDENT_MINOR, g.resident.as_mut_ptr()) }
        .expect("the grown table is accepted");
    let bytes = unsafe {
        core::slice::from_raw_parts(
            g.resident.as_ptr() as *const u8,
            core::mem::size_of::<Resident>(),
        )
    }
    .to_vec();
    (bytes, g.guard.iter().all(|b| *b == 0))
}

/// The bytes of the real groups.
fn expected() -> std::vec::Vec<u8> {
    let r = real();
    unsafe {
        core::slice::from_raw_parts(
            &r as *const Resident as *const u8,
            core::mem::size_of::<Resident>(),
        )
    }
    .to_vec()
}

/// The fields of the table, in one list for the tests that go through every group.
macro_rules! each_group {
    ($m:ident) => {
        $m!(
            views,
            platform,
            boot,
            dlog,
            store,
            store_writer,
            card,
            settings,
            arena,
            selection,
            worker,
            io,
            intro,
            sdk_files,
            api,
            fault,
            transport,
            state,
            imports,
            links,
            host_dir
        );
    };
}

/// The package reads its own entries from a producer that has one more entry in a group: the same `Resident` as from the real table, and no byte after it written.
/// Each group takes the appended entry in turn (the last group's copy would run past the `Resident` when its length were the producer's).
#[test]
fn a_group_with_an_appended_entry_is_read_at_the_package_layout() {
    let want = expected();
    macro_rules! one {
        ($($f:ident),*) => {$({
            let mut t = copy();
            t.$f = grown(t.$f, [EXTRA; 12]);
            let (got, guard_ok) = opened(&t);
            assert_eq!(got, want, "{} grown", stringify!($f));
            assert!(guard_ok, "{} grown: bytes after the groups written", stringify!($f));
        })*};
    }
    each_group!(one);
}

/// Several groups grown, by different amounts, and a table that grew a group pointer: still accepted and read at the package's offsets.
#[test]
fn a_table_with_several_grown_groups_is_read_at_the_package_layout() {
    let mut t = copy();
    t.header.minor = RESIDENT_MINOR + 2;
    t.header.size += 8;
    t.views = grown(t.views, [EXTRA; 4]);
    t.boot = grown(t.boot, [EXTRA; 8]);
    t.store = grown(t.store, [EXTRA; 16]);
    t.api = grown(t.api, [EXTRA; 4]);
    t.imports = grown(t.imports, [EXTRA; 40]);
    let (got, guard_ok) = opened(&t);
    assert_eq!(got, expected());
    assert!(guard_ok);
    // a package built against the minor before the growth reads the same
    assert!(open(&t, RESIDENT_MINOR + 1).is_ok());
    assert_eq!(
        open(&t, RESIDENT_MINOR + 3).err().map(|r| r.reason),
        Some(Reason::Minor)
    );
}

/// The heap row came with 2.6: a package built for it is refused by a 2.5 resident (no index past the older imports table), and a 2.5 package runs on a 2.6 one.
#[test]
fn a_package_needing_the_heap_row_is_refused_by_a_2_5_resident() {
    assert!(RESIDENT_MINOR >= 6);
    let mut resident_2_5 = copy();
    resident_2_5.header.minor = 5;
    assert_eq!(
        open(&resident_2_5, 6).err().map(|r| r.reason),
        Some(Reason::Minor)
    );
    assert!(open(&copy(), 5).is_ok());
}

/// The package block length came with 2.7 (`DkrtBootInfo.package_block_bytes`): a package built for it is refused by a 2.6 resident, and a 2.6 package runs on a 2.7 one.
#[test]
fn a_package_reading_the_package_block_length_is_refused_by_a_2_6_resident() {
    assert!(RESIDENT_MINOR >= 7);
    let mut resident_2_6 = copy();
    resident_2_6.header.minor = 6;
    assert_eq!(
        open(&resident_2_6, 7).err().map(|r| r.reason),
        Some(Reason::Minor)
    );
    assert!(open(&copy(), 6).is_ok());
}

/// The memory source flag and the heap sample words came with 2.7 too (`DkrtBootInfo.memory_on_heap`, `heap_total`, `heap_free`, `heap_largest`, the HEAP row's inputs): the
/// boot group of the 2.7 resident is the layout that holds them, so a package reading them is refused by a 2.6 resident and a 2.6 package still runs on a 2.7 one.
#[test]
fn a_package_reading_the_heap_row_words_is_refused_by_a_2_6_resident() {
    assert!(RESIDENT_MINOR >= 7);
    // 64 bytes of scalars and 25 per row (result 4, needs 12, state 1, detail 8): 264 with 8 rows
    let before_heap_words = 64 + 25 * dkrt_sdk::BOOT_ROWS;
    assert_eq!(
        core::mem::offset_of!(dkrt_sdk::DkrtBootInfo, memory_on_heap),
        before_heap_words
    );
    assert_eq!(
        core::mem::size_of::<dkrt_sdk::DkrtBootInfo>(),
        before_heap_words + 4 * 4
    );
    let mut resident_2_6 = copy();
    resident_2_6.header.minor = 6;
    assert_eq!(
        open(&resident_2_6, 7).err().map(|r| r.reason),
        Some(Reason::Minor)
    );
    assert!(open(&copy(), 6).is_ok());
}

/// A group one byte short of the package's layout is refused with its name and both sizes, for every group (the first and the last of the table included), and nothing
/// is copied.
#[test]
fn a_short_group_is_refused_by_name() {
    macro_rules! one {
        ($($f:ident),*) => {$({
            let mut t = copy();
            let (g, found) = short(t.$f);
            t.$f = g;
            let mut guarded: Guarded = unsafe { core::mem::zeroed() };
            let r = unsafe { dkrt_abi::resident::check(&t, RESIDENT_MINOR, guarded.resident.as_mut_ptr()) }.err().expect("a short group is refused");
            assert_eq!((r.reason, r.group, r.found), (Reason::GroupSize, stringify!($f), found), "{}", stringify!($f));
            assert_eq!(r.need, found + 1);
            let untouched = unsafe { core::slice::from_raw_parts(&guarded as *const Guarded as *const u8, core::mem::size_of::<Guarded>()) };
            assert!(untouched.iter().all(|b| *b == 0), "{}: refused, yet copied", stringify!($f));
        })*};
    }
    each_group!(one);
}

/// A null group pointer is refused with the group's name, for every group.
#[test]
fn a_missing_group_is_refused_by_name() {
    macro_rules! one {
        ($($f:ident),*) => {$({
            let mut t = copy();
            t.$f = core::ptr::null();
            let r = open(&t, RESIDENT_MINOR).err().expect("a missing group is refused");
            assert_eq!((r.reason, r.group, r.found, r.need), (Reason::GroupMissing, stringify!($f), 0, 0), "{}", stringify!($f));
        })*};
    }
    each_group!(one);
}

/// `PackageHooks` is the table the package gives the core, not the resident table, and its appends follow the same rule: the group of table minor 11 (`provider_command`) is the last one, right after
/// the group of minor 3 (`ui`), which follows the group before it (`provider`), so a package built before is a prefix of the table the core reads, and the core reads a group only when the package's minor
/// has it (`UI_HOOKS_SINCE`, `PROVIDER_COMMAND_SINCE`, `hooks::has_group`).
#[test]
fn the_provider_command_hooks_are_the_last_group_of_the_package_hooks() {
    use core::mem::{offset_of, size_of};
    use dkrt_abi::hooks::{
        PackageHooks, ProviderCommandHooks, ProviderHooks, UiHooks, UI_HOOKS_SINCE,
        UI_RECORD_NAME_SINCE,
    };
    assert_eq!(
        offset_of!(PackageHooks, provider) + size_of::<ProviderHooks>(),
        offset_of!(PackageHooks, ui)
    );
    assert_eq!(
        offset_of!(PackageHooks, ui) + size_of::<UiHooks>(),
        offset_of!(PackageHooks, provider_command)
    );
    assert_eq!(
        offset_of!(PackageHooks, provider_command) + size_of::<ProviderCommandHooks>(),
        size_of::<PackageHooks>()
    );
    assert_eq!(
        UI_HOOKS_SINCE, 3,
        "the group came with table minor 3 (RC2s-3)"
    );
    // minor 4 appended `record_name` after `settings_rows` inside that group, so a minor-3 package's `ui` group is a prefix of the one the core reads
    assert_eq!(
        UI_RECORD_NAME_SINCE, 4,
        "the entry came with table minor 4 (E1 step 1)"
    );
    assert_eq!(
        offset_of!(UiHooks, settings_rows) + size_of::<Option<unsafe extern "C" fn(*mut u8)>>(),
        offset_of!(UiHooks, record_name)
    );
    assert_eq!(
        offset_of!(UiHooks, record_name)
            + size_of::<Option<unsafe extern "C" fn(u32, *mut u8) -> i32>>(),
        offset_of!(UiHooks, text_page)
    );
    // minor 10 appended `text_page` at the end, so a package of minor 3 to 9 has the group as a prefix and the core reads the new one only for a package that has it
    assert_eq!(
        dkrt_abi::hooks::UI_TEXT_PAGE_SINCE,
        10,
        "the entries came with table minor 10 (text page in the package)"
    );
    assert_eq!(
        offset_of!(UiHooks, text_page) + size_of::<dkrt_abi::hooks::TextPageHooks>(),
        size_of::<UiHooks>()
    );
}

/// `parameters` is the group of 5.13 (the firmware functions of a parameter call): it is the last one, and a package that reads it is refused by name on an older core,
/// so it calls none of them there.
#[test]
fn a_core_without_the_parameter_functions_refuses_the_package_by_its_minor() {
    use core::mem::{offset_of, size_of};
    assert_eq!(
        offset_of!(ResidentTable, parameters) + size_of::<*const ()>(),
        size_of::<ResidentTable>()
    );
    let mut older = copy();
    older.header.minor = 12;
    older.header.size = offset_of!(ResidentTable, parameters) as u32;
    older.parameters = core::ptr::null();
    let refused = open(&older, 13)
        .err()
        .expect("a 5.13 package on a 5.12 core is refused");
    assert_eq!(
        (refused.reason, refused.found, refused.need),
        (Reason::Minor, 12, 13)
    );
    assert!(
        open(&older, 12).is_err(),
        "its table lacks a group this build reads"
    );
}

/// `links` is the group that version 1.1 appended (RC2s-2 step c), `host_dir` the one of 1.2 (the host directory) and `exports` the one of 1.3 (the menu's calls, RC2s-3): the
/// layout of an older package is the prefix of a newer table and of the checked `Resident`, so a 1.0, 1.1 or 1.2 package reads a 1.3 table at the offsets it always had, and a
/// newer package finds an older core out by its minor (and by the pointer the table is too short for).
#[test]
fn the_appended_groups_are_the_last_ones_so_an_older_package_is_a_prefix() {
    use core::mem::{offset_of, size_of};
    let pointer = size_of::<*const ()>();
    assert_eq!(
        offset_of!(ResidentTable, links) + pointer,
        offset_of!(ResidentTable, host_dir)
    );
    assert_eq!(
        offset_of!(ResidentTable, host_dir) + pointer,
        offset_of!(ResidentTable, exports)
    );
    assert_eq!(
        offset_of!(ResidentTable, exports) + pointer,
        offset_of!(ResidentTable, parameters)
    );
    assert_eq!(
        offset_of!(Resident, links) + size_of::<dkrt_abi::resident::LinkRows>(),
        offset_of!(Resident, host_dir)
    );
    assert_eq!(
        offset_of!(Resident, host_dir) + size_of::<dkrt_abi::resident::HostDirFns>(),
        offset_of!(Resident, exports)
    );
    assert_eq!(
        offset_of!(Resident, exports) + size_of::<dkrt_abi::resident::ExportFns>(),
        offset_of!(Resident, parameters)
    );
    // the 1.2 table, as the 1.2 core built it: no `exports` pointer, minor 2
    let mut core_1_2 = copy();
    core_1_2.header.minor = 2;
    core_1_2.header.size = offset_of!(ResidentTable, exports) as u32;
    core_1_2.exports = core::ptr::null();
    let refused = open(&core_1_2, 3)
        .err()
        .expect("a 1.3 package on a 1.2 core is refused");
    assert_eq!(
        (refused.reason, refused.found, refused.need),
        (Reason::Minor, 2, 3)
    );
    // the 1.1 table, as the 1.1 core built it: no `host_dir` pointer, minor 1
    let mut core_1_1 = copy();
    core_1_1.header.minor = 1;
    core_1_1.header.size = offset_of!(ResidentTable, host_dir) as u32;
    core_1_1.host_dir = core::ptr::null();
    core_1_1.exports = core::ptr::null();
    let refused = open(&core_1_1, 2)
        .err()
        .expect("a 1.2 package on a 1.1 core is refused");
    assert_eq!(
        (refused.reason, refused.found, refused.need),
        (Reason::Minor, 1, 2)
    );
    // the 1.0 table, as the 1.0 core built it: no `links` and no `host_dir`, minor 0
    let mut core_1_0 = copy();
    core_1_0.header.minor = 0;
    core_1_0.header.size = offset_of!(ResidentTable, links) as u32;
    core_1_0.links = core::ptr::null();
    core_1_0.host_dir = core::ptr::null();
    core_1_0.exports = core::ptr::null();
    let refused = open(&core_1_0, 1)
        .err()
        .expect("a 1.1 package on a 1.0 core is refused");
    assert_eq!(
        (refused.reason, refused.found, refused.need),
        (Reason::Minor, 0, 1)
    );
    // an older package on the newest table: accepted (the version rule); it reads the groups it knows as they were
    assert!(open(&copy(), 1).is_ok());
    assert!(open(&copy(), 0).is_ok());
    assert_eq!(copy().header.minor, RESIDENT_MINOR);
}

#[test]
fn observer_imports_extend_the_resident_2_4_prefix() {
    use core::mem::{offset_of, size_of};
    use dkrt_abi::resident::ImportRows;

    let pointer = size_of::<*const ()>();
    // These are the slots in the 2.4 group, not offsets derived from the new fields.
    assert_eq!(offset_of!(ImportRows, dk_debug_setup), 32 * pointer);
    assert_eq!(offset_of!(ImportRows, dk_device_track_count), 33 * pointer);
    assert_eq!(offset_of!(ImportRows, dk_selected_track), 34 * pointer);
    assert_eq!(offset_of!(ImportRows, dk_debug_log_sink_set), 35 * pointer);
    assert_eq!(offset_of!(ImportRows, dk_debug_speed_flags), 36 * pointer);
    assert_eq!(offset_of!(ImportRows, dk_debug_top_view), 37 * pointer);
    assert_eq!(
        offset_of!(ImportRows, dk_debug_read_parameter),
        38 * pointer
    );
    assert_eq!(offset_of!(ImportRows, dk_debug_heap), 39 * pointer);

    assert!(open(&copy(), 5).is_ok());
    let mut old = copy();
    old.header.minor = 4;
    let refused = open(&old, 5)
        .err()
        .expect("observer imports require a 2.5 resident");
    assert_eq!(
        (refused.reason, refused.found, refused.need),
        (Reason::Minor, 4, 5)
    );
}

/// The module records left `PackageState` for `ModuleEntry` (reached through `DKRT_INDEX`) and `DkrtBootInfo` lost its rows for `BootSummary`: a view layout change is a major bump
/// (`resident.rs`, "Shared views"), so the major was 3; the 64-record layout (`DKRT_INDEX` and `BootSummary` rows sized by `REC_CEIL`/`BOOT_ROWS`, the paged selection and loads calls)
/// made it 4; the 2 MiB arena made it 5 (`resident.rs`: a released package holds the 512 KiB it was compiled with). A package built for major 5 is refused by a core of major 4 and by a core of a later major, with the version reason: no package reads a view
/// laid out for another major.
#[test]
fn a_change_of_a_shared_view_layout_is_a_major_version() {
    assert_eq!(
        dkrt_abi::resident::RESIDENT_MAJOR,
        5,
        "the views are sized for 64 module records and the package asks for the arena's size: the major is 5"
    );
    let mut previous_core = copy();
    previous_core.header.major = 4;
    let refused = open(&previous_core, RESIDENT_MINOR)
        .err()
        .expect("a major-5 package on a major-4 core is refused");
    assert_eq!(
        (refused.reason, refused.found, refused.need),
        (Reason::Major, 4, 5)
    );
    let mut newer_core = copy();
    newer_core.header.major = 6;
    assert_eq!(
        open(&newer_core, RESIDENT_MINOR).err().map(|r| r.reason),
        Some(Reason::Major)
    );
}
