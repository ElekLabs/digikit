//! The behaviour of the module fx data in the project's `.dkp` (docs/design/digikit-project.md section 9), over fakes.
//!
//! What the record part does when the project service and the card come in (docs/design/digikit-project.md sections 7 and 9), over fakes.
//!
//! Every test here is ignored until its owner exists: the save order and the files belong to the project service (`ProjectSide` below is the owner these tests will run against) and
//! sends and routes in project scope wait for plan 2b-2. The rules of the values themselves (arrival, leaving, install, collect, reload) are unit tests beside the code, in
//! `src/knobs/row_values/tests.rs` and `src/knobs/part_bytes/tests.rs`.
#![allow(clippy::unimplemented)]

const NO_INTERFACE: &str = "the record-part interface of the project service does not exist yet (design section 9, plan 2b)";
const KITS: usize = 128;
const ROWS: usize = 3;
const WORDS: usize = 8;

/// The RAM effect arrays of the 128 project kits: for each kit the words of the three effect rows.
struct Kits(Vec<[[u16; WORDS]; ROWS]>);
impl Kits {
    fn new() -> Self {
        Kits(vec![[[0; WORDS]; ROWS]; KITS])
    }
    fn turn(&mut self, kit: usize, row: usize, word: usize, value: u16) {
        self.0[kit][row][word] = value;
    }
    fn row(&self, kit: usize, row: usize) -> [u16; WORDS] {
        self.0[kit][row]
    }
}

/// Part 2: sends and routes in project scope. The fake settings give a project value or the device value (`get`), and `put` writes the project only.
#[derive(Default)]
struct Settings {
    device: std::collections::BTreeMap<String, Vec<u8>>,
    project: std::collections::BTreeMap<String, Vec<u8>>,
}
impl Settings {
    fn get(&self, key: &str) -> Option<&Vec<u8>> {
        self.project.get(key).or_else(|| self.device.get(key))
    }
}

/// fx's side of sends and routes: reads and writes `~fx/send/<module id>` and `~fx/route/<module id>` through the settings.
struct SendsRoutes;
impl SendsRoutes {
    fn turn_send(&mut self, _settings: &mut Settings, _module: &str, _send: usize, _amount: u8) {
        unimplemented!("{NO_INTERFACE}")
    }
    fn set_route(&mut self, _settings: &mut Settings, _module: &str, _route: u8) {
        unimplemented!("{NO_INTERFACE}")
    }
}

#[test]
#[ignore = "sends and routes in project scope wait for plan 2b-2 (the `~fx` owner and Scope::Project for services)"]
fn two_projects_keep_different_sends_and_routes_and_a_project_without_values_starts_from_the_device(
) {
    let mut device = Settings::default();
    device.device.insert("fx/send/mod/a".into(), vec![40; 16]);
    let mut a = Settings {
        device: device.device.clone(),
        project: Default::default(),
    };
    let mut b = Settings {
        device: device.device.clone(),
        project: Default::default(),
    };
    let mut fx = SendsRoutes;
    fx.turn_send(&mut a, "mod/a", 0, 90);
    fx.set_route(&mut a, "mod/a", 2);
    assert_eq!(a.get("~fx/send/mod/a").map(|v| v[0]), Some(90));
    assert_eq!(
        b.get("fx/send/mod/a").map(|v| v[0]),
        Some(40),
        "project B has no values of its own: the device value is its start"
    );
    assert!(b.get("~fx/route/mod/a").is_none());
    fx.turn_send(&mut b, "mod/a", 0, 10);
    assert_eq!(
        a.get("~fx/send/mod/a").map(|v| v[0]),
        Some(90),
        "B's change did not reach A"
    );
    assert_eq!(
        a.device.get("fx/send/mod/a").map(|v| v[0]),
        Some(40),
        "the device value is no longer written"
    );
}

/// The project service's side of the design (section 9 "Save order"): the save hook, the tick, the files on the card and the stock's record of each slot. A file is named by its
/// slot and the stamp in its header; `files` lists `(stamp, kit 0's first GAIN word)` of every `.dkp` the card holds for a slot, so a test sees which saved content a file carries.
struct ProjectSide;
impl ProjectSide {
    fn new() -> Self {
        unimplemented!("{NO_INTERFACE}")
    }
    /// The stock's listing record of `slot`: its stamp, as the last successful stock save of that slot left it.
    fn record(&self, _slot: u8) -> u32 {
        unimplemented!("{NO_INTERFACE}")
    }
    /// A load of `slot` (the live stamp becomes `live_stamp`): the stamp of the file the service used, or `None`. A file is used only when its slot and its stamp both equal the record's.
    fn load(&mut self, _slot: u8, _live_stamp: u32, _kits: &mut Kits) -> Option<u32> {
        unimplemented!("{NO_INTERFACE}")
    }
    /// The entry of the stock save of `slot`: the hook writes `Pending` and nothing else.
    fn stock_save_enters(&mut self, _slot: u8) {
        unimplemented!("{NO_INTERFACE}")
    }
    /// The exit of the stock save: `true` when it succeeded (the record of the slot now holds the live stamp).
    fn stock_save_exits(&mut self, _succeeded: bool) {
        unimplemented!("{NO_INTERFACE}")
    }
    /// One UI pass. After a successful exit the first pass freezes the kits and starts the write of the file; after a load the first idle pass writes the bridge file.
    fn tick(&mut self, _kits: &Kits) {
        unimplemented!("{NO_INTERFACE}")
    }
    /// A power cut: RAM state gone; the card keeps what a finished write or commit left (a replace leaves the old file or the new one, never a mix).
    fn cut(&mut self) {
        unimplemented!("{NO_INTERFACE}")
    }
    /// A power cut in the middle of the running write (before its commit).
    fn cut_during_the_write(&mut self) {
        unimplemented!("{NO_INTERFACE}")
    }
    fn files(&self, _slot: u8) -> Vec<(u32, u16)> {
        unimplemented!("{NO_INTERFACE}")
    }
    fn file_writes(&self) -> usize {
        unimplemented!("{NO_INTERFACE}")
    }
    fn edit_idle_seconds(&mut self, _seconds: u32) {
        unimplemented!("{NO_INTERFACE}")
    }
    fn working_file_writes(&self) -> usize {
        unimplemented!("{NO_INTERFACE}")
    }
}

const OLD: u32 = 0x5665_0daa; // the stamp the slot holds after the last save
const NEW: u32 = 0x4d1d_2f5a; // a load gives the project a new live stamp

/// Slot 1 holds a saved project (stamp `OLD`, kit 0's word 0x6400), loaded: the live stamp is `NEW`, the kits hold the file's values, the first idle pass has run.
fn loaded() -> (ProjectSide, Kits) {
    let mut p = ProjectSide::new();
    let mut k = Kits::new();
    assert_eq!(p.load(1, NEW, &mut k), Some(OLD));
    p.tick(&k);
    (p, k)
}

#[test]
#[ignore = "the record-part interface of the project service does not exist yet (design section 9, plan 2b)"]
fn a_file_never_holds_unsaved_edits_not_in_any_pass_and_not_at_the_entry_of_a_stock_save() {
    let (mut p, mut k) = loaded();
    k.turn(0, 0, 0, 0x1111); // an edit, not saved
    for _ in 0..20 {
        p.tick(&k);
    }
    p.stock_save_enters(1);
    p.tick(&k);
    let before = p.file_writes();
    p.cut();
    assert!(
        p.files(1).iter().all(|(_, v)| *v == 0x6400),
        "every file still holds the saved value; the edit is in RAM only"
    );
    assert_eq!(p.file_writes(), before);
}

#[test]
#[ignore = "the record-part interface of the project service does not exist yet (design section 9, plan 2b)"]
fn a_failed_or_refused_stock_save_writes_nothing_and_needs_no_clean_up() {
    let (mut p, mut k) = loaded();
    k.turn(0, 0, 0, 0x1111);
    let (files, writes) = (p.files(1), p.file_writes());
    p.stock_save_enters(1);
    p.stock_save_exits(false);
    p.tick(&k);
    assert_eq!((p.files(1), p.file_writes()), (files, writes));
    assert_eq!(p.record(1), OLD);
}

#[test]
#[ignore = "the record-part interface of the project service does not exist yet (design section 9, plan 2b)"]
fn the_first_pass_after_a_successful_exit_freezes_and_writes_with_no_wait_for_the_listing() {
    let (mut p, mut k) = loaded();
    k.turn(0, 0, 0, 0x1111);
    p.stock_save_enters(1);
    p.stock_save_exits(true);
    p.tick(&k); // the first pass: the freeze and the write
    k.turn(0, 0, 0, 0x2222); // an edit after that pass is not in the file
    p.tick(&k);
    assert_eq!(
        p.files(1),
        [(NEW, 0x1111)],
        "one file: the new stamp, the frozen value; the superseded one is removed"
    );
}

#[test]
#[ignore = "the record-part interface of the project service does not exist yet (design section 9, plan 2b)"]
fn after_a_load_the_saved_content_is_written_once_more_under_the_new_stamp_in_the_first_idle_pass()
{
    let mut p = ProjectSide::new();
    let mut k = Kits::new();
    p.load(1, NEW, &mut k);
    assert_eq!(
        p.files(1),
        [(OLD, 0x6400)],
        "the load itself writes nothing"
    );
    p.tick(&k);
    assert_eq!(
        p.files(1),
        [(OLD, 0x6400), (NEW, 0x6400)],
        "the saved content again, next to the current file"
    );
    p.tick(&k);
    assert_eq!(p.file_writes(), 1, "once: a second pass writes nothing");
    assert_eq!(
        p.load(1, 0x1111_2222, &mut k),
        Some(OLD),
        "the new stamp matches nothing until the stock saves the slot"
    );
}

#[test]
#[ignore = "the record-part interface of the project service does not exist yet (design section 9, plan 2b)"]
fn a_cut_after_the_stock_save_and_before_our_write_leaves_the_previous_saved_values_not_none() {
    let (mut p, mut k) = loaded();
    k.turn(0, 0, 0, 0x1111);
    p.stock_save_enters(1);
    p.stock_save_exits(true); // the record now holds NEW
    p.cut(); // before the first pass: nothing of ours was written
    let mut k2 = Kits::new();
    assert_eq!(
        p.load(1, 0x3333_4444, &mut k2),
        Some(NEW),
        "the file written after the load matches the new record"
    );
    assert_eq!(
        k2.row(0, 0)[0],
        0x6400,
        "the previous saved values, not the defaults"
    );
}

#[test]
#[ignore = "the record-part interface of the project service does not exist yet (design section 9, plan 2b)"]
fn a_second_save_keeps_the_stamp_so_the_existing_file_matches_until_it_is_replaced_whole() {
    let (mut p, mut k) = loaded();
    for (n, edit) in [(1, 0x1111u16), (2, 0x2222)] {
        k.turn(0, 0, 0, edit);
        p.stock_save_enters(1);
        p.stock_save_exits(true);
        if n == 2 {
            p.tick(&k);
            p.cut_during_the_write();
            let files = p.files(1);
            assert_eq!(
                files,
                [(NEW, 0x1111)],
                "the old content whole: a replace is the old file or the new one"
            );
        }
        p.tick(&k);
    }
    assert_eq!(p.files(1), [(NEW, 0x2222)]);
}

#[test]
#[ignore = "the record-part interface of the project service does not exist yet (design section 9, plan 2b)"]
fn the_first_save_after_new_and_a_save_as_have_no_earlier_file_so_only_the_time_after_the_save_is_open(
) {
    let mut p = ProjectSide::new();
    let k = Kits::new();
    p.stock_save_enters(7);
    p.stock_save_exits(true);
    p.cut();
    assert_eq!(
        p.files(7),
        [],
        "a cut before our write: the slot has no file of its own and loads the device values"
    );
    p.stock_save_enters(7);
    p.stock_save_exits(true);
    p.tick(&k);
    assert_eq!(p.files(7).len(), 1);
}

#[test]
#[ignore = "the record-part interface of the project service does not exist yet (design section 9, plan 2b)"]
fn a_file_is_used_only_when_slot_and_stamp_both_equal_the_record_with_no_toast_and_no_exception_for_a_name(
) {
    let (mut p, _k) = loaded();
    let mut k = Kits::new();
    // slot 1 and slot 2 hold the same stamp after a save-as (measured): the stamp alone names no project
    assert_eq!(p.load(1, 0x1, &mut k), Some(OLD));
    assert_eq!(
        p.load(5, 0x2, &mut k),
        None,
        "the stamp of another slot's file does not make it this slot's"
    );
}

#[test]
#[ignore = "the record-part interface of the project service does not exist yet (design section 9, plan 2b)"]
fn the_working_file_is_written_debounced_and_never_into_a_slot_file() {
    let mut p = ProjectSide::new();
    let k = Kits::new();
    for _ in 0..10 {
        p.edit_idle_seconds(1);
        p.tick(&k);
    }
    assert_eq!(
        p.working_file_writes(),
        0,
        "no write while edits go on within the 5 s"
    );
    p.edit_idle_seconds(6);
    p.tick(&k);
    assert_eq!(p.working_file_writes(), 1);
    p.edit_idle_seconds(6);
    p.tick(&k);
    assert_eq!(
        p.working_file_writes(),
        1,
        "nothing changed: no second write; and at most one write in 30 s"
    );
}
