//! The behaviour of the module fx data in the project's `.dkp` (docs/design/digikit-project.md section 9), over fakes.
//!
//! Every test is ignored until the record-part interface of the project service exists (plan step 2b, part 1 of the design); the `Subject` below is the owner these tests will run against: its
//! methods are the verbs the design names, and the fakes (`Kits`, `Room`) are what the owner is given. A test never reads the owner's state, only the kits and the bytes it hands over.
#![allow(clippy::unimplemented)]

const NO_INTERFACE: &str = "the record-part interface of the project service does not exist yet (design section 9, plan 2b)";
const KITS: usize = 128;
const ROWS: usize = 3;
const WORDS: usize = 8;

/// The identity of an effect (the 16-bit `register::effect_id`) and the defaults of its 8 words.
#[derive(Clone, Copy)]
#[allow(dead_code)] // `identity` is read by the owner once it exists
struct Effect {
    identity: u16,
    defaults: [u16; WORDS],
}
const GAIN: Effect = Effect {
    identity: 0x1111,
    defaults: [0x3200, 0, 0, 0, 0, 0, 0, 0x7f00],
};
const WIDE: Effect = Effect {
    identity: 0x2222,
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
    /// What the stock does to a kit: copy the object (RAM copy: pattern copy, kit copy, undo).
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
