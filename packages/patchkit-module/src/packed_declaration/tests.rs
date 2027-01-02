//! What a declaration must agree with outside its image: the rows of `[uses]`, the ids of module.toml and the committed list. The rules of the tables are `module_tables::check`'s.

use super::{ID_LIST, PackedDeclaration, Unit};
use crate::declaration_feature::{DeclarationFeature, DeclarationFeatures};
use crate::dkm::{self, Dkm};
use crate::dkmsynth::{Tables, Word};
use crate::module::Module;
use dkrt_sdk::declaration as layout;

const HEAD: &str = "[module]\nid = \"test/m\"\nversion = \"0.1.0\"\nname = \"M\"\ncategory = \"test\"\ntype = \"machine\"\nauthor = \"digikit\"\nstatus = \"experimental\"\nsummary = \"s\"\n[[machine]]\nid = \"pluck\"\n[[fx]]\nid = \"ascend\"\n";
const LIST: &str = "machine pluck\neffect ascend\nparameter pluck decay\nparameter ascend rate\n";

fn declared() -> PackedDeclaration {
    let unit = |id: &str, routes| Unit {
        id: id.into(),
        routes,
    };
    PackedDeclaration {
        machines: vec![unit("pluck", 0)],
        effects: vec![unit("ascend", 2)],
        parameters: vec![
            ("pluck".into(), "decay".into(), false),
            ("ascend".into(), "rate".into(), false),
        ],
        pages: 0,
        features: Default::default(),
        exports: vec![],
        gliding: vec![],
    }
}

fn module(uses: &str, list: Option<&str>) -> Module {
    let mut module = Module::from_parts(&format!("{HEAD}{uses}"), &|path| {
        Err(crate::error::Error(format!("no {path}")))
    })
    .unwrap();
    module.id_list = list.map(str::to_string);
    module
}

fn refusal(uses: &str, list: Option<&str>, device: &str) -> Option<String> {
    declared()
        .agrees_with(&module(uses, list), Some(device), false)
        .err()
        .map(|e| e.0)
}

const DN2: &str = "[uses.dn2]\n\"machines.param_rows\" = 1\n\"machines.page_rows\" = 1\n\"fx.param_rows\" = 2\n\"fx.send_rows\" = 1\n";

#[test]
fn a_module_that_states_what_its_tables_take_passes() {
    assert_eq!(refusal(DN2, Some(LIST), "dn2"), None);
    // a device with no page rows takes none
    let dt2 = DN2
        .replace("dn2", "dt2")
        .replace("page_rows\" = 1", "page_rows\" = 0");
    assert_eq!(refusal(&dt2, Some(LIST), "dt2"), None);
}

#[test]
fn rows_that_disagree_with_the_tables_are_refused() {
    let wrong = DN2.replace("\"fx.param_rows\" = 2", "\"fx.param_rows\" = 1");
    let why = refusal(&wrong, Some(LIST), "dn2").unwrap();
    assert!(
        why.contains("fx.param_rows") && why.contains("write 2"),
        "{why}"
    );
}

#[test]
fn the_tables_name_what_module_toml_names() {
    let mut other = declared();
    other.machines[0].id = "other".into();
    other.parameters[0].0 = "other".into();
    let list = LIST.replace("pluck", "other");
    let why = other
        .agrees_with(&module(DN2, Some(&list)), Some("dn2"), false)
        .unwrap_err()
        .0;
    assert!(why.contains("module.toml lists"), "{why}");
}

#[test]
fn a_missing_list_an_unlisted_id_and_a_removed_one_are_refused() {
    let why = refusal(DN2, None, "dn2").unwrap();
    assert!(
        why.contains("module:pack -- test/m --device dn2 --write-ids"),
        "{why}"
    );
    // a renamed id says what is lost and how to do it on purpose
    let why = refusal(DN2, Some(&LIST.replace("decay", "attack")), "dn2").unwrap();
    assert!(
        why.contains("is renamed") && why.contains("lose the value") && why.contains("--write-ids"),
        "{why}"
    );
    let why = refusal(DN2, Some("machine pluck\neffect ascend\n"), "dn2").unwrap();
    assert!(
        why.contains("add the line `parameter pluck decay`"),
        "{why}"
    );
    // a module that lost its tables keeps its list
    let why = PackedDeclaration::default()
        .agrees_with(&module("", Some(LIST)), Some("dn2"), false)
        .unwrap_err()
        .0;
    assert!(why.contains("`machine pluck` is removed"), "{why}");
}

#[test]
fn a_module_that_lists_a_machine_and_declares_no_table_for_it_is_refused_as_built_for_an_older_sdk()
{
    let why = PackedDeclaration::default()
        .agrees_with(&module(DN2, None), Some("dn2"), false)
        .unwrap_err()
        .0;
    assert!(
        why.contains("built for an older SDK") && why.contains("pluck"),
        "{why}"
    );
    // a module that lists no machine or effect needs no table of them
    let settings = PackedDeclaration {
        parameters: vec![("-".into(), "mode".into(), false)],
        ..Default::default()
    };
    let head = HEAD.split("[[machine]]").next().unwrap();
    let mut plain =
        Module::from_parts(head, &|path| Err(crate::error::Error(format!("no {path}")))).unwrap();
    plain.id_list = Some("parameter - mode\n".into());
    settings.agrees_with(&plain, Some("dn2"), false).unwrap();
}

#[test]
fn a_machine_with_more_parameters_than_the_device_has_knobs_is_refused() {
    // the Digitakt: six knobs and two words of the sound with no knob
    let mut nine = declared();
    nine.parameters = (0..9).map(|n| ("pluck".into(), format!("p{n}"), false)).collect();
    let why = nine
        .agrees_with(&module(DN2, None), Some("dt2"), true)
        .unwrap_err()
        .0;
    assert!(why.contains("\"p8\" has no free place on dt2"), "{why}");
}

#[test]
fn the_written_list_is_the_one_that_the_next_pack_accepts() {
    let dir = std::env::temp_dir().join(format!("pk-ids-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    declared().write_ids(&dir).unwrap();
    let list = std::fs::read_to_string(dir.join(ID_LIST)).unwrap();
    assert_eq!(refusal(DN2, Some(&list), "dn2"), None);
    PackedDeclaration::default().write_ids(&dir).unwrap();
    assert!(!dir.join(ID_LIST).exists());
    std::fs::remove_dir(&dir).unwrap();
}

type Fields = Vec<(u32, Word)>;

fn text(at: u32, text: &str) -> (u32, Word) {
    (at, Word::Text(text.into()))
}

/// A knob of the machine `m` on the row PLAY, 0 to 1, with `more` fields over it.
fn knob(id: &str, more: Fields) -> Fields {
    let mut fields = vec![
        text(layout::PARAMETER_DEF_ID, id),
        text(layout::PARAMETER_DEF_UNIT, "m"),
        text(layout::PARAMETER_DEF_LABEL, "K"),
        text(layout::PARAMETER_DEF_SHORT_LABEL, "K"),
        (layout::PARAMETER_DEF_MAX, Word::Number(1 << 8)),
        (layout::PARAMETER_DEF_FEEL, Word::Number(layout::ROW_PLAY << 16)),
    ];
    fields.extend(more);
    fields
}

/// A list that offers 0, with 1 retired for it when `retired`.
fn list(retired: bool) -> Fields {
    let mut fields = vec![(layout::PARAMETER_DEF_OFFERED, Word::Number(0x1))];
    if retired {
        fields.push((layout::PARAMETER_DEF_RETIRED, Word::Number(0x10)));
    }
    knob("list", fields)
}

/// A module of the machine `m` with these parameters, packed.
fn packed(parameters: Vec<Fields>) -> Dkm {
    let mut object = Tables::default();
    object.section(".rodata.dk_module", "dk_module", vec![0; 16]);
    object.table(
        "dk_module_machines",
        layout::MACHINE_DEF_BYTES,
        vec![vec![
            text(layout::IDENTITY_DEF_ID, "m"),
            text(layout::IDENTITY_DEF_LABEL, "M"),
            text(layout::IDENTITY_DEF_SHORT_LABEL, "M"),
        ]],
    );
    object.table("dk_module_parameters", layout::PARAMETER_DEF_BYTES, parameters);
    pack(object)
}

fn pack(object: Tables) -> Dkm {
    let mut object = object.finish();
    object.stamp_isa();
    let options = dkm::Options {
        payloads: vec![],
        identity: None,
        display_name: None,
        interrupt: None,
        name: "test/m".into(),
        version: 0x00_01_00,
        trace: false,
        stereo: false,
        gate: false,
        service: None,
    };
    Dkm::parse(&dkm::pack_keys(Some(&object), &[], &[], &options).unwrap()).unwrap()
}

/// What the packed file says it needs: (the runtime, the machines service).
fn needs(file: &Dkm) -> (u32, u32) {
    let header = dkheader::PackageHeader::parse(&file.register).unwrap();
    let machines = dkheader::name_hash("machines");
    let need = header.needs().find(|n| n.service == machines).unwrap();
    (file.runtime_min, need.min_version)
}

#[test]
fn a_packed_file_names_the_features_its_parameters_use() {
    use DeclarationFeature::*;
    let level = || {
        knob(
            "k",
            vec![(
                layout::PARAMETER_DEF_FLAGS,
                Word::Number(layout::PARAMETER_FLAG_KEEPS_LEVEL << 16),
            )],
        )
    };
    let dependent = || knob("d", vec![text(layout::PARAMETER_DEF_DEPENDS, "list")]);
    for (parameters, used) in [
        (vec![knob("k", vec![])], vec![]),
        (vec![list(false)], vec![Offered]),
        (vec![list(true)], vec![Offered, Retired]),
        (vec![list(true), dependent()], vec![Offered, Retired, Depends]),
        (vec![level()], vec![KeepsLevel]),
        (vec![list(false), level()], vec![Offered, KeepsLevel]),
    ] {
        let file = packed(parameters);
        let declaration = PackedDeclaration::of_packed(&file).unwrap();
        let used: DeclarationFeatures = used.into_iter().collect();
        assert_eq!(declaration.features(), used);
    }
}

#[test]
fn a_file_with_a_newer_feature_asks_for_the_runtime_and_the_service_that_take_it() {
    let plain = needs(&packed(vec![knob("k", vec![])]));
    let listed: DeclarationFeatures = [DeclarationFeature::Offered].into_iter().collect();
    let newer = needs(&packed(vec![list(false)]));
    assert_eq!(newer, (listed.runtime(), listed.machines()));
    assert!(newer.0 >= plain.0 && newer.1 > plain.1, "{plain:?} {newer:?}");
}

#[test]
fn a_stepped_knob_of_an_effect_is_a_feature_of_the_file() {
    let mut object = Tables::default();
    object.section(".rodata.dk_module", "dk_module", vec![0; 16]);
    object.table(
        "dk_module_effects",
        layout::EFFECT_DEF_BYTES,
        vec![vec![
            text(layout::IDENTITY_DEF_ID, "e"),
            text(layout::IDENTITY_DEF_LABEL, "E"),
            text(layout::IDENTITY_DEF_SHORT_LABEL, "E"),
        ]],
    );
    let stepped = vec![
        text(layout::PARAMETER_DEF_ID, "s"),
        text(layout::PARAMETER_DEF_UNIT, "e"),
        text(layout::PARAMETER_DEF_LABEL, "K"),
        text(layout::PARAMETER_DEF_SHORT_LABEL, "K"),
        (layout::PARAMETER_DEF_FEEL, Word::Number(layout::PERCENT)),
        (layout::PARAMETER_DEF_DSP_MAX, Word::Number(1.0f32.to_bits())),
        (
            layout::PARAMETER_DEF_FLAGS,
            Word::Number(layout::PARAMETER_FLAG_STEPPED << 16),
        ),
    ];
    object.table(
        "dk_module_parameters",
        layout::PARAMETER_DEF_BYTES,
        vec![stepped],
    );
    let declaration = PackedDeclaration::of_packed(&pack(object)).unwrap();
    let used: DeclarationFeatures = [DeclarationFeature::Stepped].into_iter().collect();
    assert_eq!(declaration.features(), used);
}
