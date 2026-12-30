//! One case per rule, over made-up bytes. `made_up` lays a declaration out as a packed image.

mod made_up;

use crate::{Rule, TableKind};
use dkrt_sdk::declaration as layout;
use made_up::{effect_knob, knob, knob_page, page, problem, Declared, Page, Param};

const MACHINE: (&str, &str, &str) = ("pluck", "Pluck", "PLK");
const EFFECT: (&str, &str, &str) = ("ascend", "Ascend", "ASC");

fn with(parameters: Vec<Param>) -> Declared {
    Declared {
        machines: vec![MACHINE],
        effects: vec![(EFFECT, 2, 2, 0, 0)],
        parameters,
        pages: vec![],
        longer: 0,
    }
}

fn refused(parameters: Vec<Param>) -> (u32, Rule) {
    let p = problem(&with(parameters)).expect("refused");
    assert_eq!(p.table, TableKind::Parameters);
    (p.entry, p.rule)
}

#[test]
fn a_declaration_of_every_kind_passes() {
    let mut declared = with(vec![
        knob("pluck", "start"),
        Param {
            above: Some("start"),
            min_gap: 1,
            ..knob("pluck", "end")
        },
        effect_knob("ascend", "rate"),
        Param {
            unit: None,
            scope: layout::SCOPE_KIT as u8,
            ..knob("pluck", "mode")
        },
    ]);
    declared.pages = vec![Page {
        arg: 7,
        ..page("pluck", (1, 0), (2, 7))
    }];
    declared.parameters[0].arg = 3;
    assert_eq!(problem(&declared), None);
    // a later, longer layout reads as this one
    declared.longer = 8;
    assert_eq!(problem(&declared), None);
}

#[test]
fn ids_are_well_formed_and_unique_and_units_exist() {
    for bad in ["", "Decay", "a b", "abcdefghijabcdefghijabcdefghijab"] {
        assert_eq!(refused(vec![knob("pluck", bad)]), (0, Rule::BadId));
    }
    let twice = vec![knob("pluck", "decay"), knob("pluck", "decay")];
    assert_eq!(refused(twice), (1, Rule::ParameterIdTaken(0)));
    // another unit does not make it another knob
    let units = vec![knob("pluck", "rate"), effect_knob("ascend", "rate")];
    assert_eq!(refused(units), (1, Rule::ParameterIdTaken(0)));
    assert_eq!(refused(vec![knob("nope", "a")]), (0, Rule::UnknownUnit));
    let mut both = with(vec![]);
    both.effects[0].0 = ("pluck", "Again", "AGN");
    assert_eq!(problem(&both).unwrap().rule, Rule::DuplicateId);
}

#[test]
fn texts_fit_their_fields() {
    let mut long = with(vec![]);
    long.effects[0].0 = ("ascend", "Ascend", "ASCE");
    assert_eq!(problem(&long).unwrap().rule, Rule::BadText);
    let unnamed = Param {
        label: "",
        ..knob("pluck", "a")
    };
    assert_eq!(refused(vec![unnamed]), (0, Rule::BadText));
}

#[test]
fn a_field_that_means_nothing_for_the_kind_is_refused() {
    let machine = |p: Param| refused(vec![p]).1;
    let k = || knob("pluck", "a");
    let e = || effect_knob("ascend", "a");
    let none = Rule::FieldOfNoKind;
    assert_eq!(machine(Param { display: 1, ..k() }), none("display"));
    assert_eq!(
        machine(Param {
            dsp: [0.0, 1.0, 0.0],
            ..k()
        }),
        none("dsp_min, dsp_max, dsp_def")
    );
    assert_eq!(machine(Param { scope: 1, ..k() }), none("scope"));
    assert_eq!(machine(Param { max: 256, ..e() }), none("min, max, def"));
    assert_eq!(machine(Param { role: 1, ..e() }), none("role"));
    assert_eq!(machine(Param { feel: 1, ..e() }), none("feel"));
    assert_eq!(machine(Param { flags: 1, ..e() }), none("DK_PARAM_LATCHED"));
    // an effect knob may carry a click handler and its argument (the fx service reads both)
    assert!(problem(&with(vec![Param {
        on_click: true,
        arg: 7,
        ..e()
    }]))
    .is_none());
    // a setting is not a knob: it has no click handler or argument
    assert_eq!(
        machine(Param {
            unit: None,
            on_click: true,
            ..k()
        }),
        none("on_click")
    );
    assert_eq!(machine(Param { min_gap: 1, ..k() }), none("min_gap"));
    // a setting has a scope and no knob fields
    let setting = Param { unit: None, ..k() };
    assert_eq!(machine(setting), Rule::BadValue("scope"));
}

#[test]
fn values_and_ranges_are_ones_the_fields_hold() {
    let rule = |p: Param| refused(vec![p]).1;
    let k = || knob("pluck", "a");
    let e = || effect_knob("ascend", "a");
    assert_eq!(rule(Param { feel: 7, ..k() }), Rule::BadValue("feel"));
    assert_eq!(rule(Param { role: 2, ..k() }), Rule::BadValue("role"));
    assert_eq!(rule(Param { flags: 4, ..k() }), Rule::BadValue("flags"));
    assert_eq!(rule(Param { display: 3, ..e() }), Rule::BadValue("display"));
    // one value only, as the builder calls allow
    let fixed = Param {
        min: 256,
        max: 256,
        def: 256,
        ..k()
    };
    assert_eq!(problem(&with(vec![fixed])), None);
    for bad in [
        Param {
            max: -256,
            def: 0,
            ..k()
        },
        // an on/off switch (feel 3) holds 0 and 1, a tune knob (feel 4) 4 to 124
        Param { feel: 3, ..k() },
        Param { feel: 4, ..k() },
        Param {
            dsp: [1.0, 1.0, 1.0],
            ..e()
        },
        Param {
            dsp: [f32::MIN, f32::MAX, 0.0],
            ..e()
        },
        Param { def: -1, ..k() },
        Param { max: 0x8000, ..k() },
        Param {
            dsp: [1.0, 0.0, 0.5],
            ..e()
        },
        Param {
            dsp: [0.0, 1.0, 2.0],
            ..e()
        },
    ] {
        assert_eq!(rule(bad), Rule::BadRange);
    }
}

#[test]
fn a_pair_names_an_earlier_knob_that_has_none() {
    let above = |id, lower| Param {
        above: Some(lower),
        min_gap: 1,
        ..knob("pluck", id)
    };
    let a = || knob("pluck", "a");
    assert_eq!(refused(vec![above("b", "a"), a()]), (0, Rule::BadPair));
    let taken = vec![a(), above("b", "a"), above("c", "a")];
    assert_eq!(refused(taken), (2, Rule::BadPair));
    let chain = vec![a(), above("b", "a"), above("c", "b")];
    assert_eq!(refused(chain), (2, Rule::BadPair));
    let wide = Param {
        min_gap: 256,
        ..above("b", "a")
    };
    assert_eq!(refused(vec![a(), wide]), (1, Rule::BadValue("min_gap")));
}

#[test]
fn a_function_or_glyph_at_an_odd_address_is_refused() {
    let odd = Param {
        odd_click: true,
        ..knob("pluck", "a")
    };
    assert_eq!(refused(vec![odd]), (0, Rule::BadPointer("on_click")));
    let odd = Param {
        odd_glyph: true,
        ..knob("pluck", "a")
    };
    assert_eq!(refused(vec![odd]), (0, Rule::BadPointer("glyph")));
}

#[test]
fn an_effect_has_routes_it_allows_and_seven_knobs_at_most() {
    let rule = |routes, def, mix, flags| {
        let mut d = with(vec![]);
        d.effects[0] = (EFFECT, routes, def, mix, flags);
        problem(&d).map(|p| p.rule)
    };
    assert_eq!(rule(0, 1, 0, 0), None);
    assert_eq!(rule(4, 0, 0, 0), Some(Rule::BadValue("routes")));
    assert_eq!(rule(2, 1, 0, 0), Some(Rule::BadValue("route_def")));
    // 0 stands for the master, which a send-only effect cannot run on
    assert_eq!(rule(2, 0, 0, 0), Some(Rule::BadValue("route_def")));
    assert_eq!(rule(0, 0, 5, 0), Some(Rule::BadValue("mix_def")));
    assert_eq!(rule(0, 0, 128, 1), Some(Rule::BadValue("mix_def")));
    assert_eq!(rule(0, 0, 0, 2), Some(Rule::BadValue("flags")));
    let ids = ["a", "b", "c", "d", "e", "f", "g", "h"];
    let knobs = ids.map(|id| effect_knob("ascend", id)).to_vec();
    assert_eq!(refused(knobs), (7, Rule::TooManyKnobs));
}

#[test]
fn a_page_is_a_machines_and_binds_its_own_knobs() {
    let rule = |unit, bind| {
        let mut d = with(vec![knob("pluck", "a"), effect_knob("ascend", "b")]);
        d.pages = vec![page(unit, bind, (0, 0))];
        problem(&d).map(|p| (p.table, p.rule))
    };
    let pages = |rule| Some((TableKind::Pages, rule));
    assert_eq!(rule("pluck", (1, 0)), None);
    assert_eq!(rule("ascend", (0, 0)), pages(Rule::UnknownUnit));
    assert_eq!(rule("pluck", (0, 0)), pages(Rule::NoBinds));
    for bind in [(1, 1), (1, 2), (3, 0), (0, 1)] {
        assert_eq!(rule("pluck", bind), pages(Rule::BadBind));
    }
}

#[test]
fn a_reserved_byte_is_zero() {
    let reserved = Param {
        reserved: 1,
        ..knob("pluck", "a")
    };
    assert_eq!(refused(vec![reserved]), (0, Rule::Reserved));
    let mut declared = with(vec![knob("pluck", "a")]);
    declared.pages = vec![page("pluck", (1, 0), (0, 0))];
    declared.pages[0].binds[1].2 = 1;
    assert_eq!(problem(&declared).unwrap().rule, Rule::Reserved);
}

#[test]
fn a_machine_has_eight_knobs_at_most() {
    let ids = ["a", "b", "c", "d", "e", "f", "g", "h", "i"];
    let knobs = ids.map(|id| knob("pluck", id)).to_vec();
    assert_eq!(problem(&with(knobs[..8].to_vec())), None);
    assert_eq!(refused(knobs), (8, Rule::TooManyKnobs));
}

#[test]
fn a_canvas_page_has_an_input_and_a_place_of_its_own() {
    let rule = |flags: &[u32]| {
        let mut d = with(vec![knob("pluck", "a")]);
        d.pages = flags
            .iter()
            .map(|&flags| Page {
                flags,
                ..page("pluck", (1, 0), (0, 0))
            })
            .collect();
        problem(&d).map(|p| (p.entry, p.rule))
    };
    let (overlay, wide) = (1, 2);
    assert_eq!(rule(&[overlay, wide]), None);
    assert_eq!(rule(&[0, 0]), None);
    assert_eq!(rule(&[overlay | wide]), Some((0, Rule::BadValue("flags"))));
    assert_eq!(rule(&[0, overlay]), Some((1, Rule::PageTaken)));
    assert_eq!(rule(&[wide, wide]), Some((1, Rule::PageTaken)));
    assert_eq!(rule(&[0, 0, 0]), Some((2, Rule::PageTaken)));
    let mut silent = with(vec![knob("pluck", "a")]);
    silent.pages = vec![Page {
        input: false,
        ..page("pluck", (1, 0), (0, 0))
    }];
    assert_eq!(problem(&silent).unwrap().rule, Rule::BadPointer("input"));
}

#[test]
fn a_page_with_no_draw_and_no_input_names_the_knob_page() {
    let rule = |pages: Vec<Page>| {
        let mut d = with(vec![knob("pluck", "a")]);
        d.pages = pages;
        problem(&d).map(|p| (p.entry, p.rule))
    };
    let named = || knob_page("pluck");
    let canvas = |flags| Page {
        flags,
        ..page("pluck", (1, 0), (0, 0))
    };
    assert_eq!(rule(vec![named()]), None);
    // it takes no canvas place: both places stay free
    assert_eq!(rule(vec![named(), canvas(0), canvas(0)]), None);
    assert_eq!(rule(vec![canvas(1), named(), canvas(2)]), None);
    assert_eq!(rule(vec![named(), named()]), Some((1, Rule::PageTaken)));
    for (change, field) in [
        (
            Page {
                binds: [(1, 0, 0), (0, 0, 0)],
                ..named()
            },
            "binds",
        ),
        (
            Page {
                binds: [(0, 0, 1), (0, 0, 0)],
                ..named()
            },
            "binds",
        ),
        (
            Page {
                flags: 1,
                ..named()
            },
            "flags",
        ),
        (Page { arg: 3, ..named() }, "arg"),
    ] {
        assert_eq!(rule(vec![change]), Some((0, Rule::FieldOfNoKind(field))));
    }
    let only_input = Page {
        input: true,
        ..named()
    };
    assert_eq!(rule(vec![only_input]), Some((0, Rule::BadPointer("draw"))));
    let mut bare = with(vec![]);
    bare.pages = vec![named()];
    assert_eq!(problem(&bare).unwrap().rule, Rule::NoKnobPage);
    let mut effect = with(vec![effect_knob("ascend", "b")]);
    effect.pages = vec![knob_page("ascend")];
    assert_eq!(problem(&effect).unwrap().rule, Rule::UnknownUnit);
}
