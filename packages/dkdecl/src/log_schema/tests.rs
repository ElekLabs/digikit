use super::*;

const OPTIONS_TEXT: &str = r#"syntax = "proto3";
package dk;
import "google/protobuf/descriptor.proto";
extend google.protobuf.MessageOptions { uint32 log_id = 52001; }
extend google.protobuf.FieldOptions { uint32 bits = 51003; }
"#;

fn read(body: &str) -> Result<LogSchema> {
    let head = "syntax = \"proto3\";\npackage dk.log;\nimport \"dk/options.proto\";\n";
    let files = BTreeMap::from([
        (OPTIONS.to_string(), OPTIONS_TEXT.to_string()),
        ("dk/log/t.proto".to_string(), format!("{head}{body}")),
    ]);
    LogSchema::read(&files).map(|s| s.expect("a file in dk/log"))
}

#[test]
fn shared_words_join_their_names_low_to_high_and_pad_to_five() {
    let s = read(
        "message MachineFault { option (dk.log_id) = 1;
           uint32 type = 1 [(dk.bits) = 16]; uint32 voice = 2 [(dk.bits) = 16];
           uint32 kind = 3 [(dk.bits) = 8]; uint32 faults = 4 [(dk.bits) = 24];
           uint32 p01 = 5; }",
    )
    .unwrap();
    assert_eq!(s.kinds()[0].name, "MACHINE_FAULT");
    assert_eq!(s.kinds()[0].args, ["type_voice", "kind_faults", "p01", "-", "-"]);
}

#[test]
fn a_field_that_does_not_fit_starts_a_word_and_one_without_bits_takes_one() {
    let s = read(
        "message A { option (dk.log_id) = 1;
           uint32 a = 1 [(dk.bits) = 24]; uint32 b = 2 [(dk.bits) = 16]; uint32 c = 3; uint32 d = 4 [(dk.bits) = 8]; }",
    )
    .unwrap();
    assert_eq!(s.kinds()[0].args, ["a", "b", "c", "d", "-"]);
}

#[test]
fn more_than_five_words_is_refused() {
    let e = read("message A { option (dk.log_id) = 1; uint32 a = 1; uint32 b = 2; uint32 c = 3; uint32 d = 4; uint32 e = 5; uint32 f = 6; }")
        .unwrap_err();
    assert!(e.contains("6 words"), "{e}");
}

#[test]
fn ids_are_unique_and_never_skipped_unless_reserved() {
    let two = "message A { option (dk.log_id) = 1; } message B { option (dk.log_id) = 1; }";
    assert!(read(two).unwrap_err().contains("used by"));
    let gap = "message A { option (dk.log_id) = 1; } message B { option (dk.log_id) = 3; }";
    assert!(read(gap).unwrap_err().contains("log id 2"));
    let ok = format!("{gap} message Reserved {{ reserved 2; }}");
    assert_eq!(read(&ok).unwrap().kinds().len(), 2);
    let clash = "message A { option (dk.log_id) = 1; } message Reserved { reserved 1; }";
    assert!(read(clash).unwrap_err().contains("is a kind and is reserved"));
}

#[test]
fn enums_become_constants_and_the_guard_table() {
    let s = read(
        "enum Act { ACT_UNSPECIFIED = 0; ACT_B = 2; ACT_A = 1; }
         enum GuardKind { GUARD_KIND_UNSPECIFIED = 0; NONFINITE = 1; }
         message A { option (dk.log_id) = 1; Act act = 1; uint32 x = 2; }",
    )
    .unwrap();
    assert_eq!(s.consts, [("ACT_A".to_string(), 1), ("ACT_B".to_string(), 2)]);
    assert_eq!(s.guard_kinds, [(1, "nonfinite".to_string())]);
}

#[test]
fn an_enum_value_must_fit_its_bits() {
    let e = read(
        "enum E { E_UNSPECIFIED = 0; E_BIG = 300; }
         message A { option (dk.log_id) = 1; E e = 1 [(dk.bits) = 8]; }",
    )
    .unwrap_err();
    assert!(e.contains("does not fit 8 bits"), "{e}");
}
