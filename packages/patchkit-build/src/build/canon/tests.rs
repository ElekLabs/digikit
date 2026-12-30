use super::*;

fn section(name: &str, kind: &'static str, data: &[u8]) -> PSection {
    PSection {
        name: name.into(),
        kind,
        align: 2,
        size: data.len() as u32,
        data: if kind == "bss" { vec![] } else { data.to_vec() },
    }
}

fn local(name: &str, section: &str, value: u64) -> PSymbol {
    PSymbol {
        name: name.into(),
        section: Some(section.into()),
        value,
        global: false,
        size: 0,
    }
}

fn call(from: &str, offset: u64, to: RelocTo) -> PReloc {
    PReloc {
        section: from.into(),
        offset,
        rtype: "32",
        to,
        addend: 0,
    }
}

fn sym(name: &str) -> RelocTo {
    RelocTo::Symbol(name.into())
}

/// A small object whose names carry a module path (`path`) and whose input order is `order`.
fn object(path: &str, order: &[usize]) -> Proto {
    let n = |item: &str| format!("_RNvNtCs1_5crate{}{}{}", path.len(), path, item);
    let all = [
        (n("4main"), "text", vec![1u8, 2, 3, 4]),
        (n("4leaf"), "text", vec![9, 9]),
        (n("5table"), "rodata", vec![7, 7, 7, 7]),
        (n("5state"), "bss", vec![0; 8]),
    ];
    let mut proto = Proto::default();
    for &i in order {
        let (name, kind, data) = &all[i];
        let prefix = if *kind == "text" {
            ".text."
        } else if *kind == "bss" {
            ".bss."
        } else {
            ".rodata."
        };
        proto
            .sections
            .push(section(&format!("{prefix}{name}"), kind, data));
        proto
            .symbols
            .push(local(name, &format!("{prefix}{name}"), 0));
    }
    let at = |item: &str| format!(".text.{}", n(item));
    proto.relocs = vec![
        call(&at("4main"), 0, sym(&n("4leaf"))),
        call(
            &at("4main"),
            2,
            RelocTo::Section(format!(".rodata.{}", n("5table"))),
        ),
        PReloc {
            section: at("4main"),
            offset: 0,
            rtype: "32",
            to: sym("dk_alloc"),
            addend: 4,
        },
    ];
    proto.relocs.remove(2);
    proto.relocs.push(call(&at("4leaf"), 0, sym(&n("5state"))));
    proto.symbols.push(PSymbol {
        name: "dk_alloc".into(),
        section: None,
        value: 0,
        global: true,
        size: 0,
    });
    proto
}

fn shape(c: &Canonical) -> String {
    format!(
        "{:?} {:?} {:?}",
        c.proto.sections, c.proto.symbols, c.proto.relocs
    )
}

#[test]
fn a_move_a_rename_and_another_input_order_give_the_same_object() {
    let a = Canonical::of(object("rows", &[0, 1, 2, 3]), "c").unwrap();
    let b = Canonical::of(object("other::deeper", &[3, 2, 1, 0]), "c").unwrap();
    assert_eq!(shape(&a), shape(&b));
    // the compiler's names are kept, apart from the object
    assert_ne!(a.names, b.names);
    assert_eq!(a.names.sections.len(), 4);
}

#[test]
fn a_one_byte_change_gives_another_object() {
    let mut changed = object("rows", &[0, 1, 2, 3]);
    changed.sections[1].data[0] ^= 1;
    let a = Canonical::of(object("rows", &[0, 1, 2, 3]), "c").unwrap();
    let b = Canonical::of(changed, "c").unwrap();
    assert_ne!(shape(&a), shape(&b));
    // the callers of the changed section change with it
    let names = |c: &Canonical| {
        c.proto
            .sections
            .iter()
            .map(|s| s.name.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        names(&a).iter().filter(|n| names(&b).contains(n)).count(),
        2
    );
}

#[test]
fn a_changed_reloc_target_or_addend_gives_another_object() {
    let a = Canonical::of(object("rows", &[0, 1, 2, 3]), "c").unwrap();
    let mut end = object("rows", &[0, 1, 2, 3]);
    end.relocs[1].addend = 4; // a pointer to the end of the table
    assert_ne!(shape(&a), shape(&Canonical::of(end, "c").unwrap()));
}

#[test]
fn sections_are_placed_by_kind_with_bss_last() {
    let c = Canonical::of(object("rows", &[3, 2, 1, 0]), "c").unwrap();
    let kinds: Vec<_> = c.proto.sections.iter().map(|s| s.kind).collect();
    assert_eq!(kinds, ["text", "text", "rodata", "bss"]);
}

#[test]
fn exports_and_symbol_sections_keep_their_names() {
    let mut p = object("rows", &[0, 1, 2, 3]);
    p.sections
        .push(section(".text.dk_machine_add", "text", &[5, 5]));
    p.sections.push(section(".bss.DKRT_ASSIGN", "bss", &[0; 4]));
    p.symbols.push(PSymbol {
        name: "dk_machine_add".into(),
        section: Some(".text.dk_machine_add".into()),
        value: 0,
        global: true,
        size: 0,
    });
    p.relocs.push(call(
        ".text.dk_machine_add",
        0,
        RelocTo::Section(".bss.DKRT_ASSIGN".into()),
    ));
    let c = Canonical::of(p, "c").unwrap();
    let names: Vec<_> = c.proto.sections.iter().map(|s| s.name.as_str()).collect();
    assert!(names.contains(&".text.dk_machine_add") && names.contains(&".bss.DKRT_ASSIGN"));
    assert_eq!(c.names.sections.len(), 4);
    assert!(
        c.proto
            .symbols
            .iter()
            .any(|s| s.name == "dk_machine_add" && s.global)
    );
    assert!(
        c.proto
            .symbols
            .iter()
            .any(|s| s.name == "dk_alloc" && s.section.is_none())
    );
    // the one that is named after an export differs from one that is not: the name is part of what a section is
    assert!(
        c.proto
            .relocs
            .iter()
            .any(|r| r.section == ".text.dk_machine_add")
    );
}

#[test]
fn two_equal_sections_get_two_names_whatever_their_order() {
    let build = |order: &[usize], path: &str| {
        let n = |i: usize| format!("_RNvCs1_5crate{}{path}{i}", path.len());
        let mut p = Proto::default();
        for &i in order {
            let name = format!(".text.{}", n(i));
            p.sections.push(section(&name, "text", &[4, 4, 4, 4]));
            p.symbols.push(local(&n(i), &name, 0));
        }
        // both are called from a third section, in the same way
        p.sections
            .push(section(".text.dk_entry", "text", &[1, 1, 1, 1, 1, 1, 1, 1]));
        p.relocs.push(call(".text.dk_entry", 0, sym(&n(0))));
        p.relocs.push(call(".text.dk_entry", 4, sym(&n(1))));
        p
    };
    let a = Canonical::of(build(&[0, 1], "aa"), "c").unwrap();
    let b = Canonical::of(build(&[1, 0], "bbbb"), "c").unwrap();
    assert_eq!(shape(&a), shape(&b));
    // two equal tables are interchangeable: no warning
    assert_eq!(a.warning, None);
    let compiled: Vec<_> = a
        .proto
        .sections
        .iter()
        .filter(|s| s.name.contains('@'))
        .collect();
    assert_eq!(compiled.len(), 2);
    assert_ne!(compiled[0].name, compiled[1].name);
}

#[test]
fn a_cycle_of_equal_functions_is_the_same_whatever_the_order() {
    let build = |order: &[usize], tag: &str| {
        let n = |i: usize| format!("_RNvCs1_1c{}{}{}", tag.len(), tag, i);
        let mut p = Proto::default();
        for &i in order {
            let name = format!(".text.{}", n(i));
            p.sections.push(section(&name, "text", &[0, 0, 0, 0]));
            p.symbols.push(local(&n(i), &name, 0));
            p.relocs.push(call(&name, 0, sym(&n((i + 1) % 3))));
        }
        p
    };
    let a = Canonical::of(build(&[0, 1, 2], "x"), "c").unwrap();
    let b = Canonical::of(build(&[2, 0, 1], "yy"), "c").unwrap();
    let c = Canonical::of(build(&[1, 2, 0], "zzz"), "c").unwrap();
    assert_eq!(shape(&a), shape(&b));
    assert_eq!(shape(&a), shape(&c));
    assert_eq!(a.warning, None);
    // every function in the ring has its own name, and each points at the next one
    let named: Vec<_> = a.proto.sections.iter().map(|s| s.name.clone()).collect();
    assert_eq!(
        named
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        3
    );
    for r in &a.proto.relocs {
        assert!(matches!(&r.to, RelocTo::Section(n) if n.starts_with(".text.@")));
    }
}

#[test]
fn a_cycle_with_a_different_member_is_another_object() {
    let ring = |bytes: [u8; 3]| {
        let mut p = Proto::default();
        for (i, byte) in bytes.iter().enumerate() {
            let name = format!(".text._RNvCs1_1c{i}");
            p.sections.push(section(&name, "text", &[*byte; 4]));
            p.symbols.push(local(&format!("_RNvCs1_1c{i}"), &name, 0));
            p.relocs
                .push(call(&name, 0, sym(&format!("_RNvCs1_1c{}", (i + 1) % 3))));
        }
        p
    };
    assert_ne!(
        shape(&Canonical::of(ring([0, 0, 0]), "c").unwrap()),
        shape(&Canonical::of(ring([0, 0, 1]), "c").unwrap())
    );
}

#[test]
fn the_names_give_the_compiler_names_back() {
    let p = object("rows", &[0, 1, 2, 3]);
    let c = Canonical::of(p.clone(), "c").unwrap();
    let mut back: Vec<_> = c
        .proto
        .sections
        .iter()
        .map(|s| {
            c.names
                .sections
                .get(&s.name)
                .cloned()
                .unwrap_or_else(|| s.name.clone())
        })
        .collect();
    back.sort();
    let mut want: Vec<_> = p.sections.iter().map(|s| s.name.clone()).collect();
    want.sort();
    assert_eq!(back, want);
}

#[test]
fn a_call_through_a_symbol_and_through_its_section_is_one_object() {
    // the compiler writes a call to a function of another crate through its symbol and a call within a crate through its section
    let through_symbol = object("rows", &[0, 1, 2, 3]);
    let mut through_section = object("rows", &[0, 1, 2, 3]);
    let leaf = through_section.sections[1].name.clone();
    through_section.relocs[0].to = RelocTo::Section(leaf);
    let a = Canonical::of(through_symbol, "c").unwrap();
    let b = Canonical::of(through_section, "c").unwrap();
    assert_eq!(shape(&a), shape(&b));
    // no symbol of the compiler is left, and no relocation names one
    assert!(a.proto.symbols.iter().all(|s| !s.name.starts_with("_R")));
    assert!(
        a.proto
            .relocs
            .iter()
            .all(|r| !matches!(&r.to, RelocTo::Symbol(n) if n.starts_with("_R")))
    );
}

#[test]
fn a_symbol_inside_a_section_moves_its_offset_into_the_addend() {
    let mut p = object("rows", &[0, 1, 2, 3]);
    let table = p
        .sections
        .iter()
        .find(|s| s.kind == "rodata")
        .unwrap()
        .name
        .clone();
    p.symbols.push(local("_RNvCs1_5inner", &table, 2));
    p.relocs
        .push(call(&p.sections[0].name.clone(), 4, sym("_RNvCs1_5inner")));
    let c = Canonical::of(p, "c").unwrap();
    let r = c.proto.relocs.iter().find(|r| r.offset == 4).unwrap();
    assert_eq!(r.addend, 2);
    assert!(matches!(&r.to, RelocTo::Section(n) if n.starts_with(".rodata.@")));
}

/// Statics are equal (zeroed, same size); `f` uses one of them twice, `g` two different ones. Out-links alone cannot tell the statics apart.
fn twice_and_once(order: &[usize], path: &str) -> Proto {
    let n = |i: usize| format!("_RNvCs1_5crate{}{path}{i}", path.len());
    let mut p = Proto::default();
    for &i in order {
        let name = format!(".bss.{}", n(i));
        p.sections.push(section(&name, "bss", &[0; 4]));
        p.symbols.push(local(&n(i), &name, 0));
    }
    for (i, targets) in [(3, [0, 0]), (4, [1, 2])] {
        let name = format!(".text.{}", n(i));
        p.sections.push(section(&name, "text", &[0; 8]));
        p.symbols.push(local(&n(i), &name, 0));
        for (k, t) in targets.iter().enumerate() {
            p.relocs.push(call(&name, 4 * k as u64, sym(&n(*t))));
        }
    }
    p
}

#[test]
fn equal_statics_used_twice_by_one_and_once_by_two_are_told_apart() {
    let a = Canonical::of(twice_and_once(&[0, 1, 2], "aa"), "c").unwrap();
    let b = Canonical::of(twice_and_once(&[2, 1, 0], "bbbb"), "c").unwrap();
    let c = Canonical::of(twice_and_once(&[1, 0, 2], "z"), "c").unwrap();
    assert_eq!(shape(&a), shape(&b));
    assert_eq!(shape(&a), shape(&c));
}

fn rings(sizes: &[usize]) -> Proto {
    let mut p = Proto::default();
    let mut k = 0;
    for &size in sizes {
        let first = k;
        for i in 0..size {
            let name = format!(".text._RNvCs1_1c{k}");
            p.sections.push(section(&name, "text", &[0; 4]));
            p.symbols.push(local(&format!("_RNvCs1_1c{k}"), &name, 0));
            let next = first + (i + 1) % size;
            p.relocs
                .push(call(&name, 0, sym(&format!("_RNvCs1_1c{next}"))));
            k += 1;
        }
    }
    p
}

#[test]
fn two_rings_of_the_same_size_are_interchangeable_and_give_no_warning() {
    assert_eq!(Canonical::of(rings(&[3, 3]), "c").unwrap().warning, None);
}

#[test]
fn a_tie_that_is_not_interchangeable_is_ordered_by_the_leaf_name_and_warns_once() {
    // a ring of three and a ring of six: every section looks alike from both sides, but a section of one cannot take the place of one of the other
    let c = Canonical::of(rings(&[3, 6]), "mycrate").unwrap();
    let w = c.warning.clone().expect("a warning");
    assert!(
        w.contains("mycrate") && w.contains("not interchangeable"),
        "{w}"
    );
    assert!(w.contains("another file"), "{w}");
    assert!(w.contains(".text.") && w.contains("4 bytes"), "{w}");
    assert_eq!(w.lines().count(), 1, "{w}");
    // every section has its own name, in an order that does not depend on the order the compiler listed them
    let mut reversed = rings(&[3, 6]);
    reversed.sections.reverse();
    let d = Canonical::of(reversed, "mycrate").unwrap();
    let names = |c: &Canonical| -> Vec<String> {
        c.proto.sections.iter().map(|s| s.name.clone()).collect()
    };
    assert_eq!(names(&c).len(), 9);
    let unique: std::collections::BTreeSet<_> = names(&c).into_iter().collect();
    assert_eq!(unique.len(), 9);
    assert_eq!(names(&c), names(&d));
}

/// `n` equal functions in rings of three and of four, tied and not interchangeable (a made-up worst case).
fn many_rings(n: usize) -> Proto {
    let mut sizes = vec![];
    let mut left = n;
    while left > 0 {
        let size = if sizes.len() % 2 == 0 { 3 } else { 4 }.min(left);
        sizes.push(size);
        left -= size;
    }
    rings(&sizes)
}

#[test]
fn a_few_hundred_tied_sections_take_bounded_time() {
    let start = std::time::Instant::now();
    let c = Canonical::of(many_rings(300), "c").unwrap();
    let took = start.elapsed();
    eprintln!("300 tied sections: {took:?}");
    assert!(c.warning.is_some());
    assert!(took.as_secs() < 60, "{took:?}");
}

#[test]
fn a_relocation_in_a_section_the_object_does_not_have_is_an_error() {
    let mut p = object("rows", &[0, 1, 2, 3]);
    p.relocs
        .push(call(".text.no_such_section", 0, sym("dk_alloc")));
    let e = Canonical::of(p, "c").unwrap_err().to_string();
    assert!(e.contains(".text.no_such_section"), "{e}");
}

#[test]
fn a_relocation_to_a_section_the_object_does_not_have_is_an_error() {
    let mut p = object("rows", &[0, 1, 2, 3]);
    let from = p.sections[0].name.clone();
    p.relocs
        .push(call(&from, 8, RelocTo::Section(".rodata.gone".into())));
    let e = Canonical::of(p, "c").unwrap_err().to_string();
    assert!(e.contains(".rodata.gone") && e.contains(&from), "{e}");
}

#[test]
fn a_section_of_an_unknown_kind_is_an_error() {
    let mut p = object("rows", &[0, 1, 2, 3]);
    p.sections.push(section(".other.x", "tls", &[1]));
    let e = Canonical::of(p, "c").unwrap_err().to_string();
    assert!(e.contains(".other.x") && e.contains("tls"), "{e}");
}
