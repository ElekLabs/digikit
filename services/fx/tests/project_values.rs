//! The behaviour of the module fx data in the project's `.dkp` (docs/design/digikit-project.md section 9), over fakes.
//!
//! Every test is ignored until the record-part interface of the project service exists (plan step 2b, part 1 of the design); the `Subject` below is the owner these tests will run against: its
//! methods are the verbs the design names, and the fakes (`Kits`, `Room`) are what the owner is given. A test never reads the owner's state, only the kits and the bytes it hands over.
#![allow(clippy::unimplemented)]

const NO_INTERFACE: &str = "the record-part interface of the project service does not exist yet (design section 9, plan 2b)";
const KITS: usize = 128;
const ROWS: usize = 3;
const WORDS: usize = 8;

/// The key of an effect (the 32-bit FNV-1a of `<module id>:<effect id>`) and the defaults of its 8 words.
#[derive(Clone, Copy)]
#[allow(dead_code)] // `key` is read by the owner once it exists
struct Effect {
    key: u32,
    defaults: [u16; WORDS],
}
const GAIN: Effect = Effect {
    key: 0x1111_aaaa,
    defaults: [0x3200, 0, 0, 0, 0, 0, 0, 0x7f00],
};
const WIDE: Effect = Effect {
    key: 0x2222_bbbb,
    defaults: [0x1900, 0, 0, 0, 0, 0, 0, 0x4000],
};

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
    /// What the stock does to a kit: copy the object (a `memcpy` of the whole kit: pattern copy, kit copy, paste; measured).
    fn copy(&mut self, from: usize, to: usize) {
        self.0[to] = self.0[from];
    }
}

/// Why a part could not say what it holds.
#[derive(Debug, PartialEq)]
struct Full {
    wanted: usize,
    free: usize,
}

/// What the user was told: the log events and toasts of the fakes.
#[derive(Default)]
struct Told {
    events: Vec<&'static str>,
    toasts: Vec<&'static str>,
}

/// The owner under test: fx's side of the record part (`before_freeze`, `installed`) and the arrival and leaving of an effect in a row.
struct Subject;
impl Subject {
    fn new() -> Self {
        unimplemented!("{NO_INTERFACE}")
    }
    /// The project service installed an image: the part's bytes (empty: the image holds none).
    fn installed(&mut self, _kits: &mut Kits, _bytes: &[u8]) {
        unimplemented!("{NO_INTERFACE}")
    }
    /// An effect is placed in a row (load, reload, or the first pass after an install).
    fn arrive(&mut self, _kits: &mut Kits, _row: usize, _effect: Effect) {
        unimplemented!("{NO_INTERFACE}")
    }
    /// The effect of a row leaves.
    fn leave(&mut self, _kits: &mut Kits, _row: usize) {
        unimplemented!("{NO_INTERFACE}")
    }
    /// The stock loads the Fx array in place into project kit `kit`: Reload kit, pattern reload and the undo of a paste (all three read the kit record from the temporary slot
    /// file and run the stock loader on the kit, measured on DT2 and DN2, finding 236 section 8): the hook `fx_array.load` marks the kit, the next pass gives it the values of the saved image.
    fn loaded_in_place(&mut self, _kits: &mut Kits, _kit: usize) {
        unimplemented!("{NO_INTERFACE}")
    }
    /// The stock initialiser ran on `kit` (clear): the init hook gave every placed or parked row its defaults.
    fn initialised(&mut self, _kits: &mut Kits, _kit: usize) {
        unimplemented!("{NO_INTERFACE}")
    }
    /// Called before the project service freezes its image at a stock save.
    fn before_freeze(
        &mut self,
        _kits: &Kits,
        _room: usize,
        _told: &mut Told,
    ) -> Result<Vec<u8>, Full> {
        unimplemented!("{NO_INTERFACE}")
    }
}

const ROOM: usize = 16 * 1024;

/// A save: the bytes the project would hold.
fn save(s: &mut Subject, kits: &Kits) -> Vec<u8> {
    s.before_freeze(kits, ROOM, &mut Told::default())
        .expect("room")
}

/// A new session of the device with `bytes` as the project's part, and `effects` placed in rows 0, 1, ...
fn boot(bytes: &[u8], effects: &[Effect]) -> (Subject, Kits) {
    let mut s = Subject::new();
    let mut k = Kits::new();
    s.installed(&mut k, bytes);
    for (row, e) in effects.iter().enumerate() {
        s.arrive(&mut k, row, *e);
    }
    (s, k)
}

/// A project with GAIN turned in kits 0 and 77, saved.
fn saved_project() -> Vec<u8> {
    let (mut s, mut k) = boot(&[], &[GAIN]);
    k.turn(0, 0, 0, 0x6400);
    k.turn(77, 0, 7, 0x1200);
    save(&mut s, &k)
}

#[test]
#[ignore = "the record-part interface of the project service does not exist yet (design section 9, plan 2b)"]
fn effect_absent_during_the_load_then_arriving_gets_its_stored_values_in_every_kit() {
    let bytes = saved_project();
    let mut s = Subject::new();
    let mut k = Kits::new();
    s.installed(&mut k, &bytes);
    s.arrive(&mut k, 0, GAIN);
    assert_eq!(k.row(0, 0)[0], 0x6400);
    assert_eq!(k.row(77, 0)[7], 0x1200);
    assert_eq!(
        k.row(5, 0),
        GAIN.defaults,
        "a kit that was never turned holds the defaults"
    );
}

#[test]
#[ignore = "the record-part interface of the project service does not exist yet (design section 9, plan 2b)"]
fn a_restart_returns_the_values() {
    let bytes = saved_project();
    let (_s, k) = boot(&bytes, &[GAIN]);
    assert_eq!((k.row(0, 0)[0], k.row(77, 0)[7]), (0x6400, 0x1200));
}

#[test]
#[ignore = "the record-part interface of the project service does not exist yet (design section 9, plan 2b)"]
fn power_on_with_the_service_attaching_after_the_project_is_current() {
    // The stock decode ran first: every kit holds the defaults of the init hook. The service attaches, installs, and the effect is already placed.
    let bytes = saved_project();
    let mut s = Subject::new();
    let mut k = Kits::new();
    for kit in 0..KITS {
        k.0[kit][0] = GAIN.defaults;
    }
    s.arrive(&mut k, 0, GAIN);
    s.installed(&mut k, &bytes);
    assert_eq!((k.row(0, 0)[0], k.row(77, 0)[7]), (0x6400, 0x1200));
}

#[test]
#[ignore = "the record-part interface of the project service does not exist yet (design section 9, plan 2b)"]
fn a_save_with_the_effect_absent_keeps_its_values() {
    let bytes = saved_project();
    let (mut s, k) = boot(&bytes, &[]);
    let again = save(&mut s, &k);
    let (_s2, k2) = boot(&again, &[GAIN]);
    assert_eq!((k2.row(0, 0)[0], k2.row(77, 0)[7]), (0x6400, 0x1200));
}

#[test]
#[ignore = "the record-part interface of the project service does not exist yet (design section 9, plan 2b)"]
fn a_kit_copy_carries_the_values_and_both_kits_are_saved() {
    let (mut s, mut k) = boot(&[], &[GAIN]);
    k.turn(0, 0, 0, 0x6400);
    k.copy(0, 9);
    let (_s2, k2) = boot(&save(&mut s, &k), &[GAIN]);
    assert_eq!((k2.row(0, 0)[0], k2.row(9, 0)[0]), (0x6400, 0x6400));
}

#[test]
#[ignore = "the record-part interface of the project service does not exist yet (design section 9, plan 2b)"]
fn another_effect_in_the_row_gets_its_own_values_and_the_first_returns_with_its_own() {
    let (mut s, mut k) = boot(&[], &[GAIN]);
    k.turn(3, 0, 0, 0x5000);
    s.leave(&mut k, 0);
    s.arrive(&mut k, 0, WIDE);
    assert_eq!(
        k.row(3, 0),
        WIDE.defaults,
        "the arriving effect takes its defaults, not the outgoing one's values"
    );
    let bytes = save(&mut s, &k);
    let (_s2, k2) = boot(&bytes, &[GAIN]);
    assert_eq!(
        k2.row(3, 0)[0],
        0x5000,
        "swap, save, swap back: the first effect's values are in the project"
    );
}

#[test]
#[ignore = "the record-part interface of the project service does not exist yet (design section 9, plan 2b)"]
fn a_project_opened_with_a_different_effect_on_the_card_keeps_the_first_effects_values() {
    let bytes = saved_project();
    let (mut s, k) = boot(&bytes, &[WIDE]);
    assert_eq!(k.row(0, 0), WIDE.defaults);
    let saved = save(&mut s, &k);
    let (_s2, k2) = boot(&saved, &[GAIN]);
    assert_eq!(
        (k2.row(0, 0)[0], k2.row(77, 0)[7]),
        (0x6400, 0x1200),
        "open, save, put the first effect back"
    );
}

#[test]
#[ignore = "the record-part interface of the project service does not exist yet (design section 9, plan 2b)"]
fn a_full_image_is_refused_loudly_and_keeps_the_last_bytes() {
    let (mut s, mut k) = boot(&[], &[GAIN]);
    for kit in 0..KITS {
        k.turn(kit, 0, 0, 0x1000 + kit as u16);
    }
    let mut told = Told::default();
    let err = s.before_freeze(&k, 100, &mut told).unwrap_err();
    assert!(err.wanted > err.free);
    assert_eq!(told.events, ["PROJECT_PART_FULL"]);
    assert_eq!(told.toasts, ["FX DATA FULL"]);
    assert!(
        save(&mut s, &k).len() > 100,
        "with room the same state saves"
    );
}

#[test]
#[ignore = "the record-part interface of the project service does not exist yet (design section 9, plan 2b)"]
fn every_step_repeated_changes_nothing() {
    let bytes = saved_project();
    let (mut s, mut k) = boot(&bytes, &[GAIN]);
    let once = save(&mut s, &k);
    s.installed(&mut k, &bytes);
    s.installed(&mut k, &bytes);
    s.arrive(&mut k, 0, GAIN);
    assert_eq!(
        save(&mut s, &k),
        once,
        "install and arrival twice, then save: the same bytes"
    );
    assert_eq!(save(&mut s, &k), once, "save twice: the same bytes");
    s.leave(&mut k, 0);
    s.leave(&mut k, 0);
    s.arrive(&mut k, 0, GAIN);
    assert_eq!(save(&mut s, &k), once, "leave twice and arrive again");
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

#[test]
#[ignore = "the record-part interface of the project service does not exist yet (design section 9, plan 2b)"]
fn a_kit_cleared_while_its_effect_is_absent_stays_cleared_when_the_effect_returns() {
    let bytes = saved_project();
    let (mut s, mut k) = boot(&bytes, &[GAIN]);
    s.leave(&mut k, 0);
    k.0[0][0] = [0; WORDS];
    s.initialised(&mut k, 0);
    s.arrive(&mut k, 0, GAIN);
    assert_eq!(k.row(0, 0), GAIN.defaults, "the cleared kit keeps its defaults: the parked values are in the RAM row, not by kit index");
    assert_eq!(k.row(77, 0)[7], 0x1200);
}

#[test]
#[ignore = "the record-part interface of the project service does not exist yet (design section 9, plan 2b)"]
fn a_kit_copied_while_its_effect_is_absent_carries_the_parked_values() {
    let bytes = saved_project();
    let (mut s, mut k) = boot(&bytes, &[GAIN]);
    s.leave(&mut k, 0);
    k.copy(0, 9);
    s.arrive(&mut k, 0, GAIN);
    assert_eq!(k.row(9, 0)[0], 0x6400);
}

#[test]
#[ignore = "the record-part interface of the project service does not exist yet (design section 9, plan 2b)"]
fn reload_kit_restores_the_saved_values_and_not_the_edited_ones() {
    let bytes = saved_project();
    let (mut s, mut k) = boot(&bytes, &[GAIN]);
    k.turn(0, 0, 0, 0x0100);
    s.loaded_in_place(&mut k, 0);
    assert_eq!(
        k.row(0, 0)[0],
        0x6400,
        "stock reverts its own knobs; the module's follow"
    );
    s.loaded_in_place(&mut k, 5);
    assert_eq!(
        k.row(5, 0),
        GAIN.defaults,
        "a kit with no saved values gets the entry's defaults"
    );
}

#[test]
#[ignore = "the record-part interface of the project service does not exist yet (design section 9, plan 2b)"]
fn a_module_update_that_changes_the_defaults_does_not_change_a_saved_kit() {
    let bytes = saved_project();
    let updated = Effect {
        key: GAIN.key,
        defaults: [0x1000, 0, 0, 0, 0, 0, 0, 0x2000],
    };
    let (_s, k) = boot(&bytes, &[updated]);
    assert_eq!(
        k.row(5, 0),
        GAIN.defaults,
        "kits that were not listed keep the defaults the project was saved with"
    );
    assert_eq!(k.row(0, 0)[0], 0x6400);
}

#[test]
#[ignore = "the record-part interface of the project service does not exist yet (design section 9, plan 2b)"]
fn two_effects_with_the_same_key_are_not_placed_together() {
    let clash = Effect {
        key: GAIN.key,
        defaults: WIDE.defaults,
    };
    let (mut s, mut k) = boot(&[], &[GAIN]);
    // the effect loader refuses the second placement: the call must not share the first's values
    s.arrive(&mut k, 1, clash);
    assert_eq!(
        k.row(0, 1),
        [0; WORDS],
        "the refused effect gets no values of the first one's entry"
    );
}

#[test]
#[ignore = "the record-part interface of the project service does not exist yet (design section 9, plan 2b)"]
fn placed_effects_always_fit_and_a_save_refuses_instead_of_dropping() {
    // three placed effects edited in every kit take the reserved 6983 bytes; an absent effect that cannot fit is refused and the last bytes stay.
    let (mut s, mut k) = boot(
        &[],
        &[
            GAIN,
            WIDE,
            Effect {
                key: 0x3333_cccc,
                defaults: GAIN.defaults,
            },
        ],
    );
    for kit in 0..KITS {
        for row in 0..ROWS {
            k.turn(kit, row, 0, 0x1000 + kit as u16);
        }
    }
    let first = save(&mut s, &k);
    assert!(first.len() <= 6983, "the placed rows fit in their reserve");
    let mut told = Told::default();
    s.leave(&mut k, 2);
    s.arrive(
        &mut k,
        2,
        Effect {
            key: 0x4444_dddd,
            defaults: GAIN.defaults,
        },
    );
    let again = s.before_freeze(&k, ROOM, &mut told);
    assert!(
        again.is_ok() || told.events == ["PROJECT_PART_FULL"],
        "the absent effect either fits or is refused loudly, never dropped silently"
    );
}

#[test]
#[ignore = "the record-part interface of the project service does not exist yet (design section 9, plan 2b)"]
fn next_to_three_placed_effects_one_fully_edited_absent_effect_fits_and_a_second_does_not() {
    // entry: 23 bytes + 128 kits x (kit, mask, 8 values) = 2327; part header 2; three placed = 6983; the part has 11264: 4281 are left.
    let full = |key: u32| Effect {
        key,
        defaults: [0; WORDS],
    };
    let (mut s, mut k) = boot(&[], &[full(1), full(2), full(3)]);
    let edit_all = |k: &mut Kits, row: usize| {
        for kit in 0..KITS {
            for word in 0..WORDS {
                k.turn(kit, row, word, 0x100 + word as u16);
            }
        }
    };
    for row in 0..ROWS {
        edit_all(&mut k, row);
    }
    // one effect leaves its row to make room for an absent one: park it, edit another in the row
    s.leave(&mut k, 2);
    s.arrive(&mut k, 2, full(4));
    edit_all(&mut k, 2);
    let mut told = Told::default();
    let one = s.before_freeze(&k, 11264, &mut told);
    assert!(
        one.is_ok(),
        "one fully edited absent effect fits next to the placed ones"
    );
    assert!(told.events.is_empty());
    s.leave(&mut k, 1);
    s.arrive(&mut k, 1, full(5));
    edit_all(&mut k, 1);
    let two = s.before_freeze(&k, 11264, &mut told);
    assert_eq!(
        told.events,
        ["PROJECT_PART_FULL"],
        "the second does not fit: refused loudly"
    );
    assert!(two.is_err());
}

#[test]
#[ignore = "the record-part interface of the project service does not exist yet (design section 9, plan 2b)"]
fn only_the_values_that_differ_are_stored_a_turned_knob_costs_a_few_bytes() {
    let (mut s, mut k) = boot(&[], &[GAIN]);
    let none = save(&mut s, &k).len();
    k.turn(0, 0, 0, 0x6400);
    let one = save(&mut s, &k).len();
    assert_eq!(one - none, 4, "kit byte, mask byte and one value");
    k.turn(0, 0, 7, 0x1200);
    assert_eq!(
        save(&mut s, &k).len() - one,
        2,
        "a second value of the same kit is two bytes"
    );
}

#[test]
#[ignore = "the record-part interface of the project service does not exist yet (design section 9, plan 2b)"]
fn an_effect_that_does_not_fit_when_it_leaves_is_dropped_with_a_toast_that_names_it_and_the_last_saved_bytes_bring_it_back(
) {
    let saved = saved_project();
    let (mut s, mut k) = boot(&saved, &[GAIN]);
    for kit in 0..KITS {
        k.turn(kit, 0, 0, 0x1000 + kit as u16);
    }
    // fill the absent allowance with other effects first, then let GAIN leave
    for key in 0..3u32 {
        s.arrive(
            &mut k,
            1,
            Effect {
                key: 0x5000_0000 + key,
                defaults: WIDE.defaults,
            },
        );
        for kit in 0..KITS {
            k.turn(kit, 1, 0, 0x2000 + kit as u16);
        }
        s.leave(&mut k, 1);
    }
    s.leave(&mut k, 0);
    let mut told = Told::default();
    let _ = s.before_freeze(&k, ROOM, &mut told);
    assert!(
        told.toasts.is_empty() || told.toasts == ["FX DATA NOT KEPT: GAIN"],
        "a drop is shown when it happens and names the effect"
    );
    // the last saved bytes still hold the effect: loading that project again brings its values back
    let (_s2, k2) = boot(&saved, &[GAIN]);
    assert_eq!((k2.row(0, 0)[0], k2.row(77, 0)[7]), (0x6400, 0x1200));
}

#[test]
#[ignore = "the record-part interface of the project service does not exist yet (design section 9, plan 2b)"]
fn a_paste_then_undo_gives_the_kit_the_saved_values_and_the_next_save_stores_them() {
    let (mut s, mut k) = boot(&saved_project(), &[GAIN]);
    k.turn(77, 0, 7, 0x3333); // an edit since the load, not saved
    k.copy(0, 77); // paste: the stock copies the whole kit, our words included
    assert_eq!(k.row(77, 0)[0], 0x6400, "the kit follows the copy");
    s.loaded_in_place(&mut k, 77); // undo: the stock loader reads the kit record and runs in place
    assert_eq!(
        k.row(77, 0)[7],
        0x1200,
        "the saved image's value; the edit since the load is lost, as the stock's own knobs are"
    );
    assert_eq!(
        k.row(77, 0)[0],
        GAIN.defaults[0],
        "not the pasted kit's value"
    );
    let (_s2, k2) = boot(&save(&mut s, &k), &[GAIN]);
    assert_eq!(
        (k2.row(77, 0)[0], k2.row(77, 0)[7]),
        (GAIN.defaults[0], 0x1200)
    );
    assert_eq!(k2.row(0, 0)[0], 0x6400, "the source kit is unchanged");
}

#[test]
#[ignore = "the record-part interface of the project service does not exist yet (design section 9, plan 2b)"]
fn a_save_between_the_edit_and_the_undo_keeps_the_edit() {
    let (mut s, mut k) = boot(&saved_project(), &[GAIN]);
    k.turn(77, 0, 7, 0x3333);
    save(&mut s, &k); // the saved image now holds the edit
    k.copy(0, 77);
    s.loaded_in_place(&mut k, 77);
    assert_eq!(k.row(77, 0)[7], 0x3333);
}

#[test]
#[ignore = "the record-part interface of the project service does not exist yet (design section 9, plan 2b)"]
fn undo_after_another_effect_took_the_row_gives_that_effects_values() {
    let (mut s, mut k) = boot(&[], &[GAIN]);
    k.turn(3, 0, 0, 0x5000);
    s.leave(&mut k, 0);
    s.arrive(&mut k, 0, WIDE);
    s.loaded_in_place(&mut k, 3); // the stock loader ran on kit 3 (undo or Reload kit)
    assert_eq!(
        k.row(3, 0),
        WIDE.defaults,
        "the row's effect has no saved values in kit 3: its defaults, never GAIN's"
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
