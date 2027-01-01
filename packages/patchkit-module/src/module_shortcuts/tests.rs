use super::*;

const TRK: u16 = 16;
const PAGE: u16 = 22;
const GROUP_TRACK: u16 = 0x101;
const ON_FN: u32 = 0;
const SET_FN: u32 = 2;

/// A module image built by hand: two `rts` functions at 0 and 2, then strings and tables, with the relocations a linker would record.
struct Fx {
    bytes: Vec<u8>,
    relocs: Vec<(u32, u32)>,
    symbols: Vec<(&'static str, u32)>,
    /// The symbol that starts at the next word written.
    pending: Option<&'static str>,
    /// The strings, appended behind the tables at `built` (a compiler keeps the tables of one kind together, and strings in `.rodata`).
    strings: Vec<String>,
    fixups: Vec<(u32, usize)>,
    /// The byte sizes of the object's symbol table that differ from what was written (`None`: the symbol has no size).
    sizes: Vec<(&'static str, Option<u32>)>,
}

impl Fx {
    fn new() -> Fx {
        Fx {
            bytes: vec![0x4e, 0x75, 0x4e, 0x75],
            relocs: vec![],
            symbols: vec![],
            pending: None,
            strings: vec![],
            fixups: vec![],
            sizes: vec![],
        }
    }
    fn align(&mut self) {
        while !self.bytes.len().is_multiple_of(4) {
            self.bytes.push(0);
        }
    }
    fn string(&mut self, s: &str) -> usize {
        self.strings.push(s.into());
        self.strings.len() - 1
    }
    fn word(&mut self, v: u32) -> u32 {
        self.align();
        let at = self.bytes.len() as u32;
        if let Some(name) = self.pending.take() {
            self.symbols.push((name, at));
        }
        self.bytes.extend_from_slice(&v.to_be_bytes());
        at
    }
    /// A pointer word to `target` with the base-relative relocation of a linked pointer.
    fn pointer(&mut self, target: u32) -> u32 {
        let at = self.word(target);
        self.relocs.push((at, 0));
        at
    }
    /// A pointer word to string `idx`, patched when the strings are placed.
    fn str_pointer(&mut self, idx: usize) {
        let at = self.pointer(0);
        self.fixups.push((at, idx));
    }
    fn import_pointer(&mut self) -> u32 {
        let at = self.word(0);
        self.relocs.push((at, 1 << 24));
        at
    }
    fn half_pair(&mut self, a: u16, b: u16) {
        self.word(u32::from(a) << 16 | u32::from(b));
    }
    /// Starts a table: its symbol is the first word written after the strings of the entry.
    fn table(&mut self, name: &'static str) {
        self.pending = Some(name);
    }
    fn count(&mut self, name: &'static str, n: u32) {
        let at = self.word(n);
        self.symbols.push((name, at));
    }
    fn action(
        &mut self,
        id: &str,
        label: &str,
        kind: u32,
        minmax: (i32, i32),
        fns: (u32, u32, u32),
    ) {
        self.action_sized(40, id, label, kind, minmax, fns);
    }
    /// An entry whose `size` is `size`: the fields of this version, then the zero words of a newer struct's later fields.
    fn action_sized(
        &mut self,
        size: u32,
        id: &str,
        label: &str,
        kind: u32,
        minmax: (i32, i32),
        fns: (u32, u32, u32),
    ) {
        let (id, label) = (self.string(id), self.string(label));
        self.word(size);
        self.str_pointer(id);
        self.str_pointer(label);
        self.word(kind);
        self.word(minmax.0 as u32);
        self.word(minmax.1 as u32);
        for f in [fns.0, fns.1, fns.2] {
            if f == u32::MAX {
                self.word(0);
            } else {
                self.pointer(f);
            }
        }
        self.word(0); // arg
        for _ in 40 / 4..size / 4 {
            self.word(0);
        }
    }
    /// A trigger of an entry of 44 bytes whose `scope` is the string `scope`.
    fn scoped(&mut self, id: &str, label: &str, scope: &str) {
        let (id, label, scope) = (self.string(id), self.string(label), self.string(scope));
        self.word(44);
        self.str_pointer(id);
        self.str_pointer(label);
        self.word(1);
        self.word(0);
        self.word(0);
        self.pointer(ON_FN);
        self.word(0);
        self.word(0);
        self.word(0); // arg
        self.str_pointer(scope);
    }
    fn trigger(&mut self, id: &str, label: &str) {
        self.action(id, label, 1, (0, 0), (ON_FN, u32::MAX, u32::MAX));
    }
    /// A binding entry (16 bytes): the target, the source kind byte and the four bytes of its code.
    fn entry(&mut self, target: &str, kind: u8, code: (u16, u16)) {
        let a = self.string(target);
        self.word(16);
        self.str_pointer(a);
        self.word(u32::from(kind) << 24);
        self.half_pair(code.0, code.1);
    }
    fn binding(&mut self, action: &str, hold: u16, press: u16) {
        self.entry(action, 1, (hold, press));
    }
    fn midi(&mut self, action: &str, kind: u8, number: u16) {
        self.entry(action, kind, (number, 0));
    }
    /// The image with its strings placed behind the tables.
    fn built(&self) -> Vec<u8> {
        let mut bytes = self.bytes.clone();
        for (at, idx) in &self.fixups {
            let off = bytes.len() as u32;
            bytes.extend_from_slice(self.strings[*idx].as_bytes());
            bytes.push(0);
            bytes[*at as usize..*at as usize + 4].copy_from_slice(&off.to_be_bytes());
        }
        bytes
    }
    fn extract(&self) -> Result<ModuleShortcuts> {
        let sym = |n: &str| Ok(self.symbols.iter().find(|s| s.0 == n).map(|s| s.1));
        let size = |n: &str| match self.sizes.iter().find(|s| s.0 == n) {
            Some(s) => s.1,
            None => self.extent(n),
        };
        ModuleShortcuts::extract(&self.built(), &self.relocs, &sym, TableSizes::Object(&size))
    }
    /// The bytes of the symbol `name` as a compiler would record them: up to the next symbol, or the end of the tables.
    fn extent(&self, name: &str) -> Option<u32> {
        let start = self.symbols.iter().find(|s| s.0 == name)?.1;
        let next = self.symbols.iter().map(|s| s.1).filter(|&at| at > start);
        Some(next.min().unwrap_or(self.bytes.len() as u32) - start)
    }
    fn refused(&self) -> String {
        self.extract().expect_err("refused").0
    }
}

/// `mantra` and `density` (two triggers) and one binding of `mantra`.
fn both() -> Fx {
    let mut f = Fx::new();
    f.table("dk_module_actions");
    f.trigger("mantra", "Mantra page");
    f.action("density", "Density", 1, (0, 0), (ON_FN, ON_FN, u32::MAX));
    f.count("dk_module_actions_count", 2);
    f.table("dk_module_bindings");
    f.binding("mantra", TRK, PAGE);
    f.count("dk_module_bindings_count", 1);
    f
}

#[test]
fn both_tables_are_read_with_their_strings_and_callbacks() {
    let t = both().extract().unwrap();
    let a = t.actions();
    assert_eq!((a[0].id(), a[0].label()), ("mantra", "Mantra page"));
    assert_eq!(
        a[0].trigger(),
        Trigger {
            on: ON_FN,
            off: None
        }
    );
    assert_eq!(
        a[1].trigger(),
        Trigger {
            on: ON_FN,
            off: Some(ON_FN)
        }
    );
    let b = &t.bindings()[0];
    assert_eq!((b.target(), b.keys()), ("mantra", Some((TRK, PAGE))));
}

#[test]
fn a_binding_may_press_a_key_group() {
    let mut f = Fx::new();
    f.table("dk_module_actions");
    f.trigger("solo", "Solo track");
    f.count("dk_module_actions_count", 1);
    f.table("dk_module_bindings");
    f.binding("solo", 12, GROUP_TRACK);
    f.count("dk_module_bindings_count", 1);
    assert_eq!(
        f.extract().unwrap().bindings()[0].keys(),
        Some((12, GROUP_TRACK))
    );
}

#[test]
fn a_module_with_no_tables_or_empty_ones_has_an_empty_result() {
    assert!(Fx::new().extract().unwrap().is_empty());
    let mut f = Fx::new();
    f.table("dk_module_actions");
    f.count("dk_module_actions_count", 0);
    assert!(f.extract().unwrap().is_empty());
}

#[test]
fn the_exports_are_the_hash_and_offset_of_each_table_and_count_with_no_flags() {
    let f = both();
    let at = |n: &str| f.symbols.iter().find(|s| s.0 == n).unwrap().1;
    let t = f.extract().unwrap();
    let mut want: Vec<(u32, u32)> = [
        "dk_module_actions",
        "dk_module_actions_count",
        "dk_module_bindings",
        "dk_module_bindings_count",
    ]
    .iter()
    .map(|n| (dkheader::name_hash(n), at(n)))
    .collect();
    let mut got = t.exports().to_vec();
    want.sort();
    got.sort();
    assert_eq!(got, want);
}

#[test]
fn a_table_that_is_absent_or_empty_has_no_exports() {
    let mut f = Fx::new();
    f.table("dk_module_actions");
    f.trigger("mantra", "Mantra page");
    f.count("dk_module_actions_count", 1);
    f.table("dk_module_bindings");
    f.count("dk_module_bindings_count", 0);
    let t = f.extract().unwrap();
    let names: Vec<u32> = t.exports().iter().map(|e| e.0).collect();
    assert_eq!(
        names,
        [
            dkheader::name_hash("dk_module_actions"),
            dkheader::name_hash("dk_module_actions_count")
        ]
    );
    assert!(Fx::new().extract().unwrap().exports().is_empty());
}

#[test]
fn a_binding_that_names_an_undeclared_action_is_refused() {
    let mut f = Fx::new();
    f.table("dk_module_actions");
    f.trigger("mantra", "Mantra page");
    f.count("dk_module_actions_count", 1);
    f.table("dk_module_bindings");
    f.binding("nope", TRK, PAGE);
    f.count("dk_module_bindings_count", 1);
    assert!(
        f.refused().contains("names action \"nope\""),
        "{}",
        f.refused()
    );
}

#[test]
fn a_string_pointer_must_be_a_base_relative_relocation_into_the_module() {
    // the action id word is a bare number, not a pointer
    let mut f = Fx::new();
    f.table("dk_module_actions");
    f.word(40);
    f.word(0x30); // id: no relocation
    f.pointer(0);
    f.bytes.extend_from_slice(&[0; 28]);
    f.count("dk_module_actions_count", 1);
    assert!(
        f.refused().contains("not a pointer of the module"),
        "{}",
        f.refused()
    );
    // the id is an import (a string the module does not hold)
    let mut f = Fx::new();
    f.table("dk_module_actions");
    f.word(40);
    f.import_pointer();
    f.bytes.extend_from_slice(&[0; 32]);
    f.count("dk_module_actions_count", 1);
    assert!(f.refused().contains("is an import"), "{}", f.refused());
    // a pointer past the image
    let mut f = Fx::new();
    f.table("dk_module_actions");
    f.word(40);
    f.pointer(0x9000);
    f.bytes.extend_from_slice(&[0; 32]);
    f.count("dk_module_actions_count", 1);
    assert!(
        f.refused().contains("outside the loaded image"),
        "{}",
        f.refused()
    );
}

#[test]
fn a_string_with_no_end_is_refused() {
    let mut f = Fx::new();
    f.bytes.extend(std::iter::repeat_n(b'a', 100));
    f.table("dk_module_actions");
    f.word(40);
    f.pointer(4);
    f.bytes.extend_from_slice(&[0; 32]);
    f.count("dk_module_actions_count", 1);
    assert!(f.refused().contains("no end"), "{}", f.refused());
}

#[test]
fn a_callback_must_be_a_relocated_function_of_the_module() {
    // `on` is a bare number
    let mut f = Fx::new();
    f.table("dk_module_actions");
    let (id, label) = (f.string("a"), f.string("A"));
    f.word(40);
    f.str_pointer(id);
    f.str_pointer(label);
    f.word(1);
    f.word(0);
    f.word(0);
    f.word(2); // on: no relocation
    f.bytes.extend_from_slice(&[0; 12]);
    f.count("dk_module_actions_count", 1);
    assert!(
        f.refused().contains("a pointer carries a relocation"),
        "{}",
        f.refused()
    );
    // `on` is an import
    let mut f = Fx::new();
    f.table("dk_module_actions");
    let (id, label) = (f.string("a"), f.string("A"));
    f.word(40);
    f.str_pointer(id);
    f.str_pointer(label);
    f.word(1);
    f.word(0);
    f.word(0);
    f.import_pointer();
    f.bytes.extend_from_slice(&[0; 12]);
    f.count("dk_module_actions_count", 1);
    assert!(f.refused().contains("is an import"), "{}", f.refused());
    // a function pointer past the image
    let mut f = Fx::new();
    f.table("dk_module_actions");
    let (id, label) = (f.string("a"), f.string("A"));
    f.word(40);
    f.str_pointer(id);
    f.str_pointer(label);
    f.word(1);
    f.word(0);
    f.word(0);
    f.pointer(0x7000);
    f.bytes.extend_from_slice(&[0; 12]);
    f.count("dk_module_actions_count", 1);
    assert!(
        f.refused().contains("outside the loaded image"),
        "{}",
        f.refused()
    );
}

#[test]
fn an_action_is_a_trigger_with_no_reserved_field_set() {
    type Case = (u32, (i32, i32), (u32, u32, u32), &'static str);
    let cases: [Case; 5] = [
        (1, (0, 0), (u32::MAX, u32::MAX, u32::MAX), "needs `on`"),
        (
            1,
            (0, 5),
            (ON_FN, u32::MAX, u32::MAX),
            "reserved_b is reserved",
        ),
        (
            1,
            (0, 0),
            (ON_FN, u32::MAX, SET_FN),
            "reserved_c is reserved",
        ),
        // the old value kind: refused with the way out
        (
            2,
            (0, 32),
            (u32::MAX, u32::MAX, SET_FN),
            "declare a parameter",
        ),
        (
            3,
            (0, 0),
            (ON_FN, u32::MAX, u32::MAX),
            "is not DK_ACTION_TRIGGER",
        ),
    ];
    for (kind, minmax, fns, expect) in cases {
        let mut f = Fx::new();
        f.table("dk_module_actions");
        f.action("a", "A", kind, minmax, fns);
        f.count("dk_module_actions_count", 1);
        assert!(f.refused().contains(expect), "{expect}: {}", f.refused());
    }
}

#[test]
fn the_count_of_a_numbered_action_is_read() {
    let mut f = Fx::new();
    f.table("dk_module_actions");
    f.action("a", "A", 1, (16, 0), (ON_FN, u32::MAX, u32::MAX));
    f.count("dk_module_actions_count", 1);
    assert_eq!(f.extract().unwrap().actions()[0].count(), 16);
}

#[test]
fn a_count_that_is_not_the_size_of_the_table_is_refused_with_the_sizeof_form() {
    let mut f = both();
    // two entries of 40 bytes in the symbol table, a count of 2: good
    f.sizes = vec![
        ("dk_module_actions", Some(80)),
        ("dk_module_bindings", Some(16)),
    ];
    assert!(f.extract().is_ok());
    // the table grew to three entries and the count is still 2
    f.sizes = vec![("dk_module_actions", Some(120))];
    let why = f.refused();
    assert!(
        why.contains("sizeof dk_module_actions / sizeof dk_module_actions[0]"),
        "{why}"
    );
    // a table that is shorter than its count
    f.sizes = vec![("dk_module_bindings", Some(8))];
    assert!(
        f.refused().contains("dk_module_bindings_count"),
        "{}",
        f.refused()
    );
}

#[test]
fn a_table_without_a_size_in_the_object_is_refused() {
    let mut f = both();
    f.sizes = vec![("dk_module_bindings", None)];
    let why = f.refused();
    assert!(
        why.contains("dk_module_bindings has no size") && why.contains("rebuild the object"),
        "{why}"
    );
}

#[test]
fn an_id_and_a_label_that_break_the_rules_are_refused_and_an_id_is_declared_once() {
    for (id, label) in [
        ("Bad", "A"),
        ("", "A"),
        ("a b", "A"),
        ("ok", ""),
        ("ok", "0123456789012345678901234"),
    ] {
        let mut f = Fx::new();
        f.table("dk_module_actions");
        f.trigger(id, label);
        f.count("dk_module_actions_count", 1);
        assert!(f.extract().is_err(), "{id:?} {label:?}");
    }
    let mut f = Fx::new();
    f.table("dk_module_actions");
    f.trigger("same", "One");
    f.trigger("same", "Two");
    f.count("dk_module_actions_count", 2);
    assert!(f.refused().contains("declared twice"), "{}", f.refused());
}

#[test]
fn the_table_frame_is_checked() {
    // one symbol without the other
    let mut f = Fx::new();
    f.table("dk_module_actions");
    f.trigger("a", "A");
    assert!(f.refused().contains("defined together"), "{}", f.refused());
    // a stride below the fields this version knows
    let mut f = Fx::new();
    f.table("dk_module_bindings");
    f.word(8);
    f.bytes.extend_from_slice(&[0; 8]);
    f.count("dk_module_bindings_count", 1);
    assert!(f.refused().contains("at least 16 bytes"), "{}", f.refused());
    // a second entry whose size differs from the first
    let mut f = Fx::new();
    f.table("dk_module_actions");
    f.trigger("a", "A");
    f.trigger("b", "B");
    let second = f.symbols[0].1 as usize + 40;
    assert_eq!(f.symbols[0].0, "dk_module_actions");
    f.bytes[second..second + 4].copy_from_slice(&44u32.to_be_bytes());
    f.count("dk_module_actions_count", 2);
    assert!(
        f.refused().contains("not the 40 of the first entry"),
        "{}",
        f.refused()
    );
    // a table that runs past the image
    let mut f = Fx::new();
    f.table("dk_module_actions");
    f.trigger("a", "A");
    f.count("dk_module_actions_count", 2);
    // the symbol says two entries, but the image holds one
    f.sizes = vec![("dk_module_actions", Some(80))];
    assert!(f.refused().contains("runs past"), "{}", f.refused());
    // too many entries
    let mut f = Fx::new();
    f.table("dk_module_bindings");
    f.count("dk_module_bindings_count", 9);
    assert!(f.refused().contains("8 at most"), "{}", f.refused());
    // a stride that is no multiple of 4, or past the largest read
    for stride in [42u32, 260] {
        let mut f = Fx::new();
        f.table("dk_module_actions");
        f.word(stride);
        f.bytes.extend_from_slice(&[0; 300]);
        f.count("dk_module_actions_count", 1);
        assert!(
            f.refused().contains("a multiple of 4, at most"),
            "{stride}: {}",
            f.refused()
        );
    }
}

#[test]
fn the_keys_of_a_binding_are_logical_keys_or_a_group() {
    for (hold, press, expect) in [
        (TRK, 0, "neither a logical key nor a key group"),
        (TRK, 0x200, "neither a logical key nor a key group"),
        (TRK, TRK, "also the press key"),
        (GROUP_TRACK, PAGE, "not a logical key"),
    ] {
        let mut f = Fx::new();
        f.table("dk_module_actions");
        f.trigger("a", "A");
        f.count("dk_module_actions_count", 1);
        f.table("dk_module_bindings");
        f.binding("a", hold, press);
        f.count("dk_module_bindings_count", 1);
        assert!(
            f.refused().contains(expect),
            "{hold} {press}: {}",
            f.refused()
        );
    }
}

#[test]
fn only_a_key_source_puts_a_hard_need_on_the_input_service() {
    let t = both().extract().unwrap();
    let need = t.input_need().unwrap();
    assert_eq!(
        (need.service, need.hard),
        (dkheader::name_hash("shortcuts"), true)
    );
    let mut f = Fx::new();
    f.table("dk_module_actions");
    f.trigger("a", "A");
    f.count("dk_module_actions_count", 1);
    let actions_only = f.extract().unwrap();
    assert_eq!(actions_only.actions().len(), 1);
    assert_eq!(actions_only.input_need(), None);
    // a MIDI source waits for a service that reads it and makes no need
    f.table("dk_module_bindings");
    f.midi("a", 2, 20);
    f.count("dk_module_bindings_count", 1);
    assert_eq!(f.extract().unwrap().input_need(), None);
}

fn with_one(f: impl FnOnce(&mut Fx)) -> Fx {
    let mut f2 = Fx::new();
    f2.table("dk_module_actions");
    f2.trigger("a", "A");
    f2.count("dk_module_actions_count", 1);
    f2.table("dk_module_bindings");
    f(&mut f2);
    f2.count("dk_module_bindings_count", 1);
    f2
}

#[test]
fn a_binding_has_a_source_of_each_kind_and_a_key_may_have_no_hold() {
    use super::Source;
    let kinds = [
        (2u8, Source::Cc(127)),
        (3, Source::Nrpn(0)),
        (4, Source::Note(60)),
    ];
    for (kind, want) in kinds {
        let n = match want {
            Source::Cc(n) | Source::Nrpn(n) | Source::Note(n) => n,
            Source::Key { .. } => unreachable!(),
        };
        let t = with_one(|f| f.midi("a", kind, n)).extract().unwrap();
        assert_eq!(t.bindings()[0].source(), want);
    }
    let t = with_one(|f| f.binding("a", 0, PAGE)).extract().unwrap();
    assert_eq!(t.bindings()[0].keys(), Some((0, PAGE)));
}

#[test]
fn a_source_that_is_no_kind_or_a_number_out_of_range_is_refused() {
    for (kind, number, expect) in [
        (0u8, 1u16, "no binding source"),
        (9, 1, "no binding source"),
        (2, 128, "not a CC number"),
        (4, 128, "not a note number"),
        (3, 16384, "not an NRPN number"),
    ] {
        let f = with_one(|f| f.midi("a", kind, number));
        assert!(
            f.refused().contains(expect),
            "{kind} {number}: {}",
            f.refused()
        );
    }
}

#[test]
fn the_old_key_binding_export_is_refused_naming_the_new_one() {
    let mut f = Fx::new();
    f.table("dk_module_key_bindings");
    f.count("dk_module_key_bindings_count", 0);
    let why = f.refused();
    assert!(
        why.contains("dk_module_key_bindings") && why.contains("dk_module_bindings"),
        "{why}"
    );
}

#[test]
fn an_entry_larger_than_this_version_is_read_by_its_size_and_the_later_fields_are_ignored() {
    // a newer struct appends two fields: `size` 48 is the stride, the fields this reader knows are where they were
    let mut f = Fx::new();
    f.table("dk_module_actions");
    for (id, label) in [("mantra", "Mantra page"), ("again", "Again")] {
        f.action_sized(48, id, label, 1, (0, 0), (ON_FN, u32::MAX, u32::MAX));
    }
    f.count("dk_module_actions_count", 2);
    let t = f.extract().unwrap();
    assert_eq!(
        t.actions().iter().map(ActionDecl::id).collect::<Vec<_>>(),
        ["mantra", "again"]
    );
    assert_eq!(t.actions()[1].at() - t.actions()[0].at(), 48);
}

#[test]
fn two_ids_with_one_hash_are_refused_as_two_equal_ids_are() {
    // FNV-1a of both is 0xa1bc9a4f: the header and the runtime name an action by that hash
    assert_eq!(dkheader::name_hash("glbvs"), dkheader::name_hash("yacxa"));
    let mut f = Fx::new();
    f.table("dk_module_actions");
    f.trigger("glbvs", "One");
    f.trigger("yacxa", "Two");
    f.count("dk_module_actions_count", 2);
    assert!(f.refused().contains("same id hash"), "{}", f.refused());
}

#[test]
fn the_limits_are_the_declared_ones() {
    // 16 actions and 8 bindings are taken, one more of either is not
    let build = |actions: u32, bindings: u32| {
        let mut f = Fx::new();
        f.table("dk_module_actions");
        for i in 0..actions {
            f.trigger(&format!("a{i}"), "A");
        }
        f.count("dk_module_actions_count", actions);
        f.table("dk_module_bindings");
        for _ in 0..bindings {
            f.binding("a0", TRK, PAGE);
        }
        f.count("dk_module_bindings_count", bindings);
        f
    };
    assert!(build(MAX_ACTIONS, MAX_BINDINGS).extract().is_ok());
    assert!(build(MAX_ACTIONS + 1, 1).refused().contains("16 at most"));
    assert!(build(1, MAX_BINDINGS + 1).refused().contains("8 at most"));
}

#[test]
fn an_action_names_the_page_it_is_for_and_an_entry_of_version_1_is_global() {
    let mut f = Fx::new();
    f.table("dk_module_actions");
    f.scoped("clear", "Clear page", "mantra-page");
    f.scoped("again", "Again", "other");
    f.count("dk_module_actions_count", 2);
    let t = f.extract().unwrap();
    assert_eq!(t.actions()[0].scope(), Some("mantra-page"));
    assert_eq!(t.actions()[1].scope(), Some("other"));
    // an entry of version 1 has no scope field, and a null scope is global too
    let mut f = Fx::new();
    f.table("dk_module_actions");
    f.trigger("open", "Open page");
    f.count("dk_module_actions_count", 1);
    assert_eq!(f.extract().unwrap().actions()[0].scope(), None);
    let mut f = Fx::new();
    f.table("dk_module_actions");
    f.action_sized(
        44,
        "open",
        "Open page",
        1,
        (0, 0),
        (ON_FN, u32::MAX, u32::MAX),
    );
    f.count("dk_module_actions_count", 1);
    assert_eq!(f.extract().unwrap().actions()[0].scope(), None);
}

#[test]
fn a_scope_that_is_not_a_string_inside_the_image_is_refused() {
    // a scope pointer past the end of the image
    let mut f = Fx::new();
    f.table("dk_module_actions");
    f.scoped("clear", "Clear page", "mantra-page");
    f.count("dk_module_actions_count", 1);
    let at = f.symbols[0].1 as usize + 40;
    f.fixups.retain(|(w, _)| *w as usize != at);
    f.bytes[at..at + 4].copy_from_slice(&0x0010_0000u32.to_be_bytes());
    assert!(f.refused().contains("scope"), "{}", f.refused());
    // a number with no relocation is not a pointer of the module
    let mut f = Fx::new();
    f.table("dk_module_actions");
    f.scoped("clear", "Clear page", "mantra-page");
    f.count("dk_module_actions_count", 1);
    let at = f.symbols[0].1 + 40;
    f.relocs.retain(|(w, _)| *w != at);
    f.fixups.retain(|(w, _)| *w != at);
    f.bytes[at as usize..at as usize + 4].copy_from_slice(&0x40u32.to_be_bytes());
    assert!(f.refused().contains("scope"), "{}", f.refused());
    // an empty page id names nothing
    let mut f = Fx::new();
    f.table("dk_module_actions");
    f.scoped("clear", "Clear page", "");
    f.count("dk_module_actions_count", 1);
    assert!(f.refused().contains("scope is empty"), "{}", f.refused());
}
