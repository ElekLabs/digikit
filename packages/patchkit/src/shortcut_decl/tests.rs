use super::*;

const KEYS_16: &str = r#"
[[group]]
name = "track"
keys = ["TRIG 1", "TRIG 2", "TRIG 3", "TRIG 4", "TRIG 5", "TRIG 6", "TRIG 7", "TRIG 8", "TRIG 9", "TRIG 10", "TRIG 11", "TRIG 12", "TRIG 13", "TRIG 14", "TRIG 15", "TRIG 16"]
[[group]]
name = "bank"
keys = ["TRIG 9", "TRIG 10", "TRIG 11", "TRIG 12"]
[[group]]
name = "mixed"
keys = ["TRIG 1", "PLAY"]
[[group]]
name = "gap"
keys = ["TRIG 1", "TRIG 3"]
"#;
const KEYS_12: &str = r#"
[[group]]
name = "track"
keys = ["TRIG 1", "TRIG 2", "TRIG 3", "TRIG 4", "TRIG 5", "TRIG 6", "TRIG 7", "TRIG 8", "TRIG 9", "TRIG 10", "TRIG 11", "TRIG 12"]
"#;

fn stock() -> StockKeys {
    StockKeys::from_texts(&[("dt2", 1, KEYS_16), ("dn2", 2, KEYS_16), ("st", 3, KEYS_12)]).unwrap()
}

fn decl(action: &str, hold: &str, press: &str) -> ShortcutDecl {
    ShortcutDecl {
        action: action.into(),
        label: "A label".into(),
        default: ShortcutKeys {
            hold: hold.into(),
            press: press.into(),
        },
    }
}

fn devices(names: &[&str]) -> Vec<String> {
    names.iter().map(|s| s.to_string()).collect()
}

fn resolve(decls: &[ShortcutDecl], on: &[&str]) -> Result<Vec<Resolved>> {
    ShortcutDecls::parse("t/m", decls)?.resolve(&stock(), &devices(on))
}

fn refused(decls: &[ShortcutDecl], on: &[&str]) -> String {
    resolve(decls, on).map(|_| ()).expect_err("refused").0
}

/// `(device id, hold, first, count)` of each target of the first action.
fn entries(r: &[Resolved]) -> Vec<(u32, u8, u8, u8)> {
    r[0].targets()
        .iter()
        .map(|t| {
            let k = t.keys();
            (t.id(), k.hold(), k.press().first(), k.press().count())
        })
        .collect()
}

#[test]
fn a_group_resolves_to_its_first_key_and_count_on_each_device() {
    let (no, trig1) = (logical_key("NO").unwrap(), logical_key("TRIG1").unwrap());
    let r = resolve(&[decl("solo", "NO", "group:track")], &["dt2", "dn2"]).unwrap();
    assert_eq!(entries(&r), [(1, no, trig1, 16), (2, no, trig1, 16)]);
    let r = resolve(&[decl("bank", "NO", "group:bank")], &["dt2"]).unwrap();
    assert_eq!(entries(&r), [(1, no, logical_key("TRIG9").unwrap(), 4)]);
    let r = resolve(&[decl("one", "NO", "YES")], &["dt2", "st"]).unwrap();
    let yes = logical_key("YES").unwrap();
    assert_eq!(entries(&r), [(1, no, yes, 1), (3, no, yes, 1)]);
}

#[test]
fn the_generated_constant_names_the_action_and_its_keys() {
    let r = resolve(&[decl("solo-track", "NO", "group:track")], &["dt2", "st"]).unwrap();
    let h = ShortcutDecls::header(&r);
    let hash = dkheader::name_hash("solo-track");
    assert!(h.contains("#include <dk/platform/shortcuts.h>"));
    assert!(h.contains(&format!(
        "static const dk_shortcut_def DK_SHORTCUT_SOLO_TRACK = {{0x{hash:08x}u, \"A label\", {{{{1u, DK_KEY_NO, DK_KEY_TRIG1, 16u}}, {{3u, DK_KEY_NO, DK_KEY_TRIG1, 12u}}}}}};"
    )));
}

#[test]
fn a_declaration_that_breaks_a_rule_is_refused_with_its_module_and_action() {
    let bad = |d: ShortcutDecl| {
        ShortcutDecls::parse("t/m", &[d])
            .map(|_| ())
            .expect_err("refused")
            .0
    };
    assert!(bad(decl("Solo", "NO", "YES")).contains("t/m: [[shortcut]] \"Solo\": action"));
    assert!(bad(decl("", "NO", "YES")).contains("action"));
    assert!(bad(decl("a", "NOPE", "YES")).contains("hold \"NOPE\""));
    assert!(bad(decl("a", "group:track", "YES")).contains("hold"));
    assert!(bad(decl("a", "NO", "NOPE")).contains("press \"NOPE\""));
    let mut long = decl("a", "NO", "YES");
    long.label = "x".repeat(24);
    assert!(bad(long).contains("label"));
    let mut quote = decl("a", "NO", "YES");
    quote.label = "a\"b".into();
    assert!(bad(quote).contains("label"));
    let five: Vec<ShortcutDecl> = (0..5)
        .map(|i| decl(&format!("a{i}"), "NO", "YES"))
        .collect();
    assert!(ShortcutDecls::parse("t/m", &five).is_err());
    assert!(
        ShortcutDecls::parse("t/m", &[decl("a", "NO", "YES"), decl("a", "NO", "UP")])
            .err()
            .unwrap()
            .0
            .contains("declared twice")
    );
}

#[test]
fn the_hold_key_may_not_be_in_the_press_range_and_actions_may_not_share_keys() {
    assert!(
        refused(&[decl("a", "TRIG3", "group:track")], &["dt2"]).contains("inside the press range")
    );
    assert!(
        refused(&[decl("a", "NO", "YES"), decl("b", "NO", "YES")], &["dt2"])
            .contains("same hold key")
    );
    assert!(
        refused(
            &[decl("a", "NO", "group:track"), decl("b", "NO", "TRIG4")],
            &["dt2"]
        )
        .contains("same hold key")
    );
    // another hold key is fine
    assert!(
        resolve(
            &[decl("a", "NO", "group:track"), decl("b", "YES", "TRIG4")],
            &["dt2"]
        )
        .is_ok()
    );
}

#[test]
fn a_group_must_be_known_and_consecutive_on_each_target_device_and_may_differ_in_size() {
    assert!(refused(&[decl("a", "NO", "group:nope")], &["dt2"]).contains("no such group"));
    assert!(refused(&[decl("a", "NO", "group:mixed")], &["dt2"]).contains("not consecutive"));
    assert!(refused(&[decl("a", "NO", "group:gap")], &["dt2"]).contains("not consecutive"));
    assert!(refused(&[decl("a", "NO", "group:track")], &["xx"]).contains("no devices/*-keys.toml"));
    // 16 track keys on DT2 and 12 on Syntakt: one entry each
    let r = resolve(&[decl("a", "NO", "group:track")], &["dt2", "st"]).unwrap();
    let counts: Vec<u8> = r[0]
        .targets()
        .iter()
        .map(|t| t.keys().press().count())
        .collect();
    assert_eq!(counts, [16, 12]);
    // each device is still validated: a group that a device lacks is refused
    assert!(
        refused(&[decl("a", "NO", "group:bank")], &["dt2", "st"])
            .contains("st's keys file has no such group")
    );
    // TRIG 13 is a track key on DT2 and not on Syntakt: a hold key there is fine on `st` alone and refused with `dt2`
    assert!(resolve(&[decl("a", "TRIG13", "group:track")], &["st"]).is_ok());
    assert!(
        refused(&[decl("a", "TRIG13", "group:track")], &["st", "dt2"])
            .contains("on dt2 the hold key TRIG13 is inside the press range")
    );
    assert!(resolve(&[decl("a", "NO", "group:track")], &["st"]).is_ok());
    assert!(refused(&[decl("a", "NO", "group:track")], &[]).contains("targets no device"));
}

#[test]
fn the_devices_of_a_module_are_the_short_names_of_its_ports() {
    assert_eq!(
        target_devices(&["dt2-1.17".into(), "dn2-1.12".into(), "dt2-1.16".into()]),
        ["dt2", "dn2"]
    );
}

#[test]
fn a_default_that_takes_a_stock_combination_gives_a_warning_per_device() {
    let with_stock = StockKeys::from_texts(&[
        (
            "dt2",
            1,
            r#"
[[group]]
name = "track"
keys = ["TRIG 1", "TRIG 2"]
[[combo]]
hold = ["NO"]
press = "TRIG 2"
action = "does a thing"
context = "global"
"#,
        ),
        (
            "dn2",
            2,
            r#"
[[group]]
name = "track"
keys = ["TRIG 1", "TRIG 2"]
"#,
        ),
    ])
    .unwrap();
    let decls = [decl("solo", "NO", "group:track")];
    let d = ShortcutDecls::parse("t/m", &decls).unwrap();
    let w = d
        .stock_warnings(&with_stock, &devices(&["dt2", "dn2"]))
        .unwrap();
    assert_eq!(w.len(), 1, "only DT2 uses the combination: {w:?}");
    assert!(w[0].contains("global stock combination on dt2"));
    assert!(w[0].contains("hold NO, press group:track"));
    let free = [decl("solo", "TRK", "group:track")];
    let d = ShortcutDecls::parse("t/m", &free).unwrap();
    assert!(
        d.stock_warnings(&with_stock, &devices(&["dt2"]))
            .unwrap()
            .is_empty()
    );
}
