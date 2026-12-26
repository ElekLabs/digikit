//! Old against new (docs/design/parameter-table.md section 5): the same machine declared by builder calls and by tables gives the same rows on all three devices. What the
//! rows are made of is compared, word by word: the records of the `register` section, the arguments `apply` gets beside them and the words of the voice row.
//! It goes with the builder calls.
mod made_module;
mod owner;

use dkrt_abi::keys::KeysCopy;
use dkrt_abi::service::RecordSink;
use dkrt_sdk::records::{KIND_MACHINE, SERVICE_MACHINE};
use dkrt_svc_machines::build::*;
use dkrt_svc_rows::Carver;
use dkrt_test_support::{load_scratch, FakeCore};
use made_module::{at, knob, Machine, MadeModule, Page, Parameter, BASE};

const DT2: Profile = Profile {
    device: 1,
    pages: false,
    slot_base: 0,
    clone_of: 0,
    level: 10,
    own_dsp: false,
    tune_code: 0xca,
    tune_slot: 0,
    level_code: 0xd1,
    level_knob: 7,
    nslots: 6,
    slots: [1, 2, 4, 5, 6, 7, 0, 0],
    tpl: [0xcc, 0xd1, 0x47, 0x32, 0xca, 0xcb],
};
const DN2: Profile = Profile {
    device: 2,
    pages: true,
    slot_base: 25,
    clone_of: 0,
    level: 10,
    own_dsp: true,
    tune_code: 0,
    tune_slot: 0,
    level_code: 0,
    level_knob: 0,
    nslots: 8,
    slots: [1, 2, 4, 5, 6, 0, 3, 7],
    tpl: [0xd5, 0xd7, 0x47, 0xdd, 0xee, 0xd5],
};
/// devices/syntakt.toml `[modules]`.
const ST: Profile = Profile {
    device: 3,
    pages: false,
    slot_base: 0,
    clone_of: 0,
    level: 10,
    own_dsp: false,
    tune_code: 0x9e,
    tune_slot: 0,
    level_code: 0,
    level_knob: 0,
    nslots: 7,
    slots: [1, 2, 3, 4, 5, 6, 7, 0],
    tpl: [0xd5, 0xd5, 0xd5, 0xd5, 0x9e, 0xd5],
};
const DEVICES: [(&str, Profile); 3] = [("dt2", DT2), ("dn2", DN2), ("st", ST)];

fn collection() -> Box<Build> {
    let size = CollectionSize::pools();
    // SAFETY: the block is leaked and `size.bytes()` long
    Box::new(unsafe {
        size.lay(&mut Carver::over_raw(
            load_scratch(size.bytes()).as_mut_ptr(),
            size.bytes(),
        ))
    })
}

/// `b` filled from the entries the core gives for `module`, as the commit fills it.
fn declare(b: &mut Build, module: &MadeModule) -> Result<(), i32> {
    let core = FakeCore::new();
    let entries = module.entries();
    let counts = entries.counts();
    core.declared.borrow_mut().insert(1, entries);
    b.declare(&core, 1, counts)
}

fn declared(module: &MadeModule) -> Box<Build> {
    let mut b = collection();
    declare(&mut b, module).expect("collected");
    b
}

/// The words of a machine's voice row: the ranges by knob position, the latch mask and the ranges by word.
type VoiceWords = ([u32; 8], u32, [(i32, i32); 8]);

/// Everything the lowering hands on.
#[derive(PartialEq, Debug)]
struct Rows {
    records: Vec<u32>,
    click: Vec<u32>,
    native: Vec<u32>,
    glyph: Vec<u32>,
    tune: Vec<u8>,
    bound: Vec<(u8, u8)>,
    no_lfo: Vec<bool>,
    /// per machine
    voices: Vec<VoiceWords>,
}

fn rows(b: &Build, p: &Profile) -> Rows {
    let mut keys = KeysCopy::empty();
    for i in 0..b.nm as u32 {
        keys.add_key(SERVICE_MACHINE, KIND_MACHINE, 0x00ab_cd00 + i)
            .expect("a key");
    }
    let mut plan = Plan::new();
    let voice = [true; MAX_M];
    let mut size = RecordSink::measure();
    lower(b, p, &keys, &voice, BASE, &mut size, &mut plan).expect("lowers");
    let mut bytes = vec![0u8; size.at];
    let mut out = RecordSink::over(bytes.as_mut_ptr(), bytes.len());
    lower(b, p, &keys, &voice, BASE, &mut out, &mut plan).expect("lowers");
    let args = apply_args(b, p, &plan);
    Rows {
        records: bytes
            .chunks(4)
            .map(|w| u32::from_be_bytes([w[0], w[1], w[2], w[3]]))
            .collect(),
        click: args.click.to_vec(),
        native: args.native.to_vec(),
        glyph: args.glyph.to_vec(),
        tune: args.tune.to_vec(),
        bound: args.bound.to_vec(),
        no_lfo: args.no_lfo.to_vec(),
        voices: (0..b.nm)
            .map(|m| {
                let (ranges, latched) = voice_declared(b, p, &plan, m);
                (ranges, latched, voice_word_ranges(b, p, &plan, m))
            })
            .collect(),
    }
}

/// The builder calls of a test: C texts from string literals.
fn c(s: &str) -> *const u8 {
    Box::leak(format!("{s}\0").into_boxed_str()).as_ptr()
}

fn page(b: &mut Build, m: *mut u8, name: &str, short: &str) -> *mut u8 {
    unsafe { b.machine_add_page(m, c(name), c(short)) }
}

fn param(b: &mut Build, p: *mut u8, name: &str, short: &str, def: u32) -> *mut u8 {
    unsafe { b.page_add_param(p, c(name), c(short), def) }
}

fn machine(b: &mut Build, index: u32, name: &str, short: &str) -> *mut u8 {
    unsafe { b.add_machine(index, c(name), c(short)) }
}

// ---- a machine that uses everything --------------------------------------------------------------------------------------------

const MADE: [Machine; 2] = [
    Machine {
        id: "full",
        label: "Full",
        short: "FUL",
    },
    Machine {
        id: "plain",
        label: "Plain",
        short: "PLN",
    },
];

fn made_parameters() -> [Parameter; 7] {
    let mut p = [
        knob("full", "pick", "Pick", "SMP", 2),
        knob("full", "start", "Start", "START", 0),
        knob("full", "end", "End", "END", 127),
        // the second machine's knob lies between the first machine's: each machine takes its own in order
        knob("plain", "level", "Level", "LEV", 100),
        knob("full", "play", "Play", "PLAY", 3),
        knob("full", "pitch", "Pitch", "TUNE", 64),
        knob("full", "width", "Width", "WIDTH", 5),
    ];
    p[0].max = 15 << 8;
    p[0].feel = 6;
    p[0].flags = 1;
    p[0].glyph = at(1);
    p[0].on_click = at(2);
    p[0].arg = at(3);
    p[2].above = Some("start");
    p[2].min_gap = 16;
    p[4].max = 3 << 8;
    p[4].feel = 5;
    p[5].role = 1;
    p[6].min = 4 << 8;
    p[6].max = 124 << 8;
    p[6].def = 64 << 8;
    p[6].feel = 4;
    p
}

fn made_pages() -> [Page; 2] {
    [
        Page {
            unit: "full",
            label: "Full",
            short: "FUL",
            flags: 1,
            draw: at(10),
            input: at(11),
            arg: 7,
            // by place in the parameter table
            binds: [
                (1, 5),
                (1, 4),
                (0, 0),
                (1, 0),
                (1, 1),
                (0, 0),
                (0, 0),
                (1, 2),
            ],
        },
        Page {
            unit: "full",
            label: "Full wave",
            short: "FUL",
            flags: 6,
            draw: at(12),
            input: 0,
            arg: 0,
            binds: [
                (0, 0),
                (0, 0),
                (0, 0),
                (0, 0),
                (1, 1),
                (0, 0),
                (2, 3),
                (1, 2),
            ],
        },
    ]
}

fn made_calls() -> Box<Build> {
    let mut b = collection();
    let full = machine(&mut b, 0, "Full", "FUL");
    let knobs = page(&mut b, full, "Full", "FUL");
    let pick = param(&mut b, knobs, "Pick", "SMP", 2);
    b.param_range(pick, 0, 15);
    b.param_row(pick, 6);
    b.param_latched(pick);
    b.param_glyph(pick, at(1));
    b.param_on_click(pick, at(2), at(3));
    let start = param(&mut b, knobs, "Start", "START", 0);
    let end = param(&mut b, knobs, "End", "END", 127);
    b.param_bound(start, end, 16);
    let play = param(&mut b, knobs, "Play", "PLAY", 3);
    b.param_range(play, 0, 3);
    b.param_row(play, 5);
    let pitch = param(&mut b, knobs, "Pitch", "TUNE", 64);
    b.param_role(pitch, 1);
    let width = param(&mut b, knobs, "Width", "WIDTH", 64);
    b.param_range(width, 4, 124);
    b.param_row(width, 4);
    let controls = page(&mut b, full, "Full", "FUL");
    b.page_canvas(controls, 1, at(10), at(11), 7);
    for (prm, slot) in [(pitch, 0), (play, 1), (pick, 3), (start, 4), (end, 7)] {
        b.page_bind(controls, prm, slot);
    }
    let wave = page(&mut b, full, "Full wave", "FUL");
    b.page_canvas(wave, 6, at(12), 0, 0);
    b.page_bind(wave, start, 4);
    b.page_bind_local(wave, 3, 6);
    b.page_bind(wave, end, 7);
    let plain = machine(&mut b, 1, "Plain", "PLN");
    let knobs = page(&mut b, plain, "Plain", "PLN");
    param(&mut b, knobs, "Level", "LEV", 100);
    assert_eq!(b.err, 0);
    b
}

// ---- finding 226: pluck and shot -----------------------------------------------------------------------------------------------

/// The calls of the four-knob machine of finding 226.
fn pluck_calls() -> Box<Build> {
    let mut b = collection();
    let m = machine(&mut b, 0, "Pluck", "PLK");
    let p = page(&mut b, m, "Pluck", "PLUCK");
    for (name, short, def, glyph) in [
        ("Decay", "DECAY", 64, at(1)),
        ("Pick position", "PICK", 32, at(2)),
        ("Brightness", "BRIGHT", 80, at(3)),
        ("Excitation colour", "COLOR", 40, at(4)),
    ] {
        let prm = param(&mut b, p, name, short, def);
        b.param_glyph(prm, glyph);
    }
    b
}

fn pluck_tables() -> MadeModule {
    let mut p = [
        knob("pluck", "decay", "Decay", "DECAY", 64),
        knob("pluck", "pick", "Pick position", "PICK", 32),
        knob("pluck", "bright", "Brightness", "BRIGHT", 80),
        knob("pluck", "color", "Excitation colour", "COLOR", 40),
    ];
    for (i, p) in p.iter_mut().enumerate() {
        p.glyph = at(1 + i as u32);
    }
    let pluck = Machine {
        id: "pluck",
        label: "Pluck",
        short: "PLK",
    };
    MadeModule::new(&[pluck], &p, &[])
}

const SMP_CLICK: u32 = at(20);
const CONTROLS_DRAW: u32 = at(21);
const RANGE_DRAW: u32 = at(22);
const RANGE_INPUT: u32 = at(23);

/// The calls of the sample machine of finding 226: every kind of declaration a shipped machine uses.
fn shot_calls() -> Box<Build> {
    let mut b = collection();
    let m = machine(&mut b, 0, "SHOT", "SHT");
    let knobs = page(&mut b, m, "SHOT", "SHT");
    let smp = param(&mut b, knobs, "Sample", "SMP", 0);
    b.param_range(smp, 0, 15);
    b.param_row(smp, 6);
    b.param_glyph(smp, at(1));
    b.param_latched(smp);
    b.param_on_click(smp, SMP_CLICK, 0);
    let start = param(&mut b, knobs, "Start", "START", 0);
    b.param_glyph(start, at(2));
    let end = param(&mut b, knobs, "End", "END", 127);
    b.param_glyph(end, at(3));
    b.param_bound(start, end, 16);
    let play = param(&mut b, knobs, "Play", "PLAY", 3);
    b.param_glyph(play, at(4));
    b.param_range(play, 0, 3);
    b.param_row(play, 5);
    let pitch = param(&mut b, knobs, "Pitch", "TUNE", 64);
    b.param_glyph(pitch, at(5));
    b.param_role(pitch, 1);
    let controls = page(&mut b, m, "SHOT", "SHT");
    b.page_canvas(controls, 1, CONTROLS_DRAW, RANGE_INPUT, 0);
    for (prm, slot) in [(pitch, 0), (play, 1), (smp, 3), (start, 4), (end, 7)] {
        b.page_bind(controls, prm, slot);
    }
    let wave = page(&mut b, m, "SHOT WAVE", "SHT");
    b.page_canvas(wave, 2 | 4, RANGE_DRAW, RANGE_INPUT, 0);
    b.page_bind(wave, start, 4);
    b.page_bind_local(wave, 0, 6);
    b.page_bind(wave, end, 7);
    assert_eq!(b.err, 0);
    b
}

fn shot_tables() -> MadeModule {
    let mut p = [
        knob("shot", "smp", "Sample", "SMP", 0),
        knob("shot", "start", "Start", "START", 0),
        knob("shot", "end", "End", "END", 127),
        knob("shot", "play", "Play", "PLAY", 3),
        knob("shot", "pitch", "Pitch", "TUNE", 64),
    ];
    for (i, p) in p.iter_mut().enumerate() {
        p.glyph = at(1 + i as u32);
    }
    p[0].max = 15 << 8;
    p[0].feel = 6;
    p[0].flags = 1;
    p[0].on_click = SMP_CLICK;
    p[2].above = Some("start");
    p[2].min_gap = 16;
    p[3].max = 3 << 8;
    p[3].feel = 5;
    p[4].role = 1;
    let shot = Machine {
        id: "shot",
        label: "SHOT",
        short: "SHT",
    };
    let controls = Page {
        unit: "shot",
        label: "SHOT",
        short: "SHT",
        flags: 1,
        draw: CONTROLS_DRAW,
        input: RANGE_INPUT,
        arg: 0,
        binds: [
            (1, 4),
            (1, 3),
            (0, 0),
            (1, 0),
            (1, 1),
            (0, 0),
            (0, 0),
            (1, 2),
        ],
    };
    let wave = Page {
        label: "SHOT WAVE",
        flags: 2 | 4,
        draw: RANGE_DRAW,
        binds: [
            (0, 0),
            (0, 0),
            (0, 0),
            (0, 0),
            (1, 1),
            (0, 0),
            (2, 0),
            (1, 2),
        ],
        ..controls
    };
    MadeModule::new(&[shot], &p, &[controls, wave])
}

// ---- tb303 --------------------------------------------------------------------------------------------------------------------

fn tb303_calls() -> Box<Build> {
    let mut b = collection();
    let m = machine(&mut b, 0, "TB303", "303");
    let p = page(&mut b, m, "TB303", "303");
    let wave = param(&mut b, p, "Wave", "WAVE", 0);
    b.param_glyph(wave, at(1));
    b.param_range(wave, 0, 1);
    param(&mut b, p, "Accent", "ACC", 127);
    let cut = param(&mut b, p, "Cutoff", "CUT", 64);
    b.param_glyph(cut, at(2));
    let res = param(&mut b, p, "Resonance", "RES", 64);
    b.param_glyph(res, at(3));
    param(&mut b, p, "Env Mod", "ENV", 64);
    let dec = param(&mut b, p, "Decay", "DEC", 64);
    b.param_glyph(dec, at(4));
    assert_eq!(b.err, 0);
    b
}

fn tb303_tables() -> MadeModule {
    let mut p = [
        knob("tb303", "wave", "Wave", "WAVE", 0),
        knob("tb303", "accent", "Accent", "ACC", 127),
        knob("tb303", "cutoff", "Cutoff", "CUT", 64),
        knob("tb303", "resonance", "Resonance", "RES", 64),
        knob("tb303", "env-mod", "Env Mod", "ENV", 64),
        knob("tb303", "decay", "Decay", "DEC", 64),
    ];
    for (i, glyph) in [(0, 1), (2, 2), (3, 3), (5, 4)] {
        p[i].glyph = at(glyph);
    }
    p[0].max = 1 << 8;
    let tb303 = Machine {
        id: "tb303",
        label: "TB303",
        short: "303",
    };
    MadeModule::new(&[tb303], &p, &[])
}

// ---- test/sine -----------------------------------------------------------------------------------------------------------------

fn sine_calls() -> Box<Build> {
    let mut b = collection();
    let m = machine(&mut b, 0, "Sine", "SIN");
    let p = page(&mut b, m, "Sine", "SINE");
    param(&mut b, p, "Level", "LEVEL", 127);
    b
}

fn sine_tables() -> MadeModule {
    let sine = Machine {
        id: "sine",
        label: "Sine",
        short: "SIN",
    };
    MadeModule::new(
        &[sine],
        &[knob("sine", "level", "Level", "LEVEL", 127)],
        &[],
    )
}

// ---- the comparisons ----------------------------------------------------------------------------------------------------------

#[test]
fn a_machine_that_uses_everything_has_the_rows_of_its_builder_calls_on_every_device() {
    let tables = MadeModule::new(&MADE, &made_parameters(), &made_pages());
    let (new, old) = (declared(&tables), made_calls());
    for (name, p) in &DEVICES {
        assert_eq!(rows(&new, p), rows(&old, p), "{name}");
    }
}

#[test]
fn shot_has_the_rows_of_its_builder_calls_on_every_device() {
    let tables = shot_tables();
    let (new, old) = (declared(&tables), shot_calls());
    for (name, p) in &DEVICES {
        assert_eq!(rows(&new, p), rows(&old, p), "{name}");
    }
}

#[test]
fn tb303_has_the_rows_of_its_builder_calls_on_every_device() {
    let tables = tb303_tables();
    let (new, old) = (declared(&tables), tb303_calls());
    for (name, p) in &DEVICES {
        assert_eq!(rows(&new, p), rows(&old, p), "{name}");
    }
}

/// The one accepted difference (Em): the tab of the knob page on the Digitone II reads the machine's short name, where the calls wrote a tab of their own.
fn same_but_for_the_tab(tables: &MadeModule, calls: &Build, tab: &[(&[u8; 4], &[u8; 4])]) {
    let new = declared(tables);
    for (name, p) in &DEVICES {
        let (new, mut old) = (rows(&new, p), rows(calls, p));
        if p.pages {
            let differ: Vec<(u32, u32)> = old
                .records
                .iter()
                .zip(&new.records)
                .filter(|(a, b)| a != b)
                .map(|(a, b)| (*a, *b))
                .collect();
            let word = |t: &[u8; 4]| u32::from_be_bytes(*t);
            let expected: Vec<(u32, u32)> = tab.iter().map(|(a, b)| (word(a), word(b))).collect();
            assert_eq!(differ, expected, "{name}");
            old.records = new.records.clone();
        }
        assert_eq!(new, old, "{name}");
    }
}

/// `pluck`: "PLK" for "PLUCK".
#[test]
fn pluck_has_the_rows_of_its_builder_calls_but_for_the_tab_on_the_digitone_ii() {
    let tab = [(b"PLUC", b"PLK\0"), (b"K\0\0\0", b"\0\0\0\0")];
    same_but_for_the_tab(&pluck_tables(), &pluck_calls(), &tab);
}

/// The fixture `test/sine`: "SIN" for "SINE".
#[test]
fn sine_has_the_rows_of_its_builder_calls_but_for_the_tab_on_the_digitone_ii() {
    let tab = [(b"SINE", b"SIN\0")];
    same_but_for_the_tab(&sine_tables(), &sine_calls(), &tab);
}

#[test]
fn a_parameter_that_says_no_lfo_is_marked_for_apply_in_file_order() {
    let mut p = made_parameters();
    // the second machine's knob, the last of the file
    p[3].flags = 2;
    let tables = MadeModule::new(&MADE, &p, &[]);
    let rows = rows(&declared(&tables), &DT2);
    let marked: Vec<usize> = (0..rows.no_lfo.len()).filter(|&i| rows.no_lfo[i]).collect();
    assert_eq!(marked, [6]);
}

#[test]
fn a_declaration_larger_than_the_room_of_the_header_is_refused() {
    let mut b = collection();
    let size = CollectionSize {
        machines: 1,
        pages: 8,
        params: 2,
    };
    // SAFETY: the block is leaked and `size.bytes()` long
    *b = unsafe {
        size.lay(&mut Carver::over_raw(
            load_scratch(size.bytes()).as_mut_ptr(),
            size.bytes(),
        ))
    };
    let tables = pluck_tables();
    assert_eq!(declare(&mut b, &tables), Err(dkrt_sdk::E_DECL_USES));
}

#[test]
fn a_declared_range_outside_the_knob_word_is_refused() {
    // a knob on the tune slot takes the stock row's range, so the lowering alone would not see this
    for (min, max) in [(-1, 127 << 8), (0, (127 << 8) + 1)] {
        let mut p = made_parameters();
        p[5].min = min;
        p[5].max = max;
        let tables = MadeModule::new(&MADE, &p, &[]);
        assert_eq!(
            declare(&mut collection(), &tables),
            Err(dkrt_sdk::E_FORMAT),
            "{min} .. {max}"
        );
    }
}
