use super::*;
use crate::build::module_files::MapFiles;
use crate::build::workbench::generators::param::Max;
use std::collections::BTreeMap;

const HEAD: &str = "name = \"g\"\nlabel = \"G\"\ndescription = \"A generator.\"\n";

fn value(name: &str) -> String {
    format!(
        "\n[[param]]\nname = \"{name}\"\nlabel = \"L\"\nkind = \"value\"\nmin = 0\nmax = 8\ndefault = 4\n"
    )
}

fn parse(extra: &str) -> Result<Generator> {
    Generator::parse(&format!("{HEAD}{extra}"), "g")
}

fn error(extra: &str) -> String {
    parse(extra).unwrap_err().to_string()
}

#[test]
fn a_value_and_a_choice_are_read_with_their_defaults() {
    let g = parse(
        "[[param]]\nname = \"density\"\nlabel = \"Density\"\nkind = \"value\"\nmin = 0\nmax = 128\ndefault = 4\n\
         [[param]]\nname = \"map\"\nlabel = \"Map\"\nkind = \"choice\"\nchoices = [\"A b\", \"C\"]\ndefault = \"C\"\n",
    )
    .unwrap();
    assert_eq!(g.params().len(), 2);
    assert_eq!(g.params()[0].range(), (0, 128));
    assert_eq!(g.params()[0].default(), 4);
    assert_eq!(g.params()[1].range(), (0, 1));
    assert_eq!(g.params()[1].default(), 1);
}

#[test]
fn a_generator_may_have_no_parameter_and_four_at_most() {
    assert!(parse("").unwrap().params().is_empty());
    let four: String = ["a", "b", "c", "d"].iter().map(|n| value(n)).collect();
    assert_eq!(parse(&four).unwrap().params().len(), 4);
    let five = format!("{four}{}", value("e"));
    assert!(error(&five).contains("5 params: a generator has at most 4"));
}

#[test]
fn a_name_that_is_not_a_c_name_or_not_the_folders_is_refused() {
    for bad in ["Gravity", "1g", "g-g", "", "has space"] {
        let text = format!("name = {bad:?}\nlabel = \"G\"\ndescription = \"d\"\n");
        let e = Generator::parse(&text, bad).unwrap_err().to_string();
        assert!(e.contains("name"), "{bad:?}: {e}");
    }
    let text = HEAD.to_string();
    let e = Generator::parse(&text, "other").unwrap_err().to_string();
    assert!(
        e.contains("must be the name of its folder \"other\""),
        "{e}"
    );
    assert!(error(&value("Bad")).contains("name \"Bad\""));
}

#[test]
fn a_duplicate_parameter_name_is_refused() {
    let both = format!("{}{}", value("x"), value("x"));
    assert!(error(&both).contains("duplicate param \"x\""));
}

#[test]
fn two_choices_that_meet_in_one_c_name_are_refused() {
    let choice = |name: &str, label: &str| {
        format!(
            "[[param]]\nname = \"{name}\"\nlabel = \"L\"\nkind = \"choice\"\nchoices = [\"{label}\"]\ndefault = \"{label}\"\n"
        )
    };
    // G_A_B_C from param a_b and label c, and from param a and label b c
    let both = format!("{}{}", choice("a_b", "c"), choice("a", "b c"));
    let e = error(&both);
    assert!(e.contains("both give the C name G_A_B_C"), "{e}");
    assert!(e.contains("choice \"b c\" of param \"a\""), "{e}");
    // two labels of one param that leave the same C name
    let same = choice("m", "x y").replace("choices = [\"x y\"]", "choices = [\"x y\", \"x-y\"]");
    let e = error(&same);
    assert!(e.contains("choice \"x-y\" of param \"m\""), "{e}");
}

#[test]
fn a_c_keyword_is_not_a_name() {
    let e = Generator::parse(
        "name = \"int\"\nlabel = \"G\"\ndescription = \"d\"\n",
        "int",
    )
    .unwrap_err()
    .to_string();
    assert!(e.contains("name \"int\" is a C keyword"), "{e}");
    let e = error(&value("for"));
    assert!(e.contains("name \"for\" is a C keyword"), "{e}");
}

#[test]
fn text_that_a_c_compiler_reads_as_a_trigraph_is_refused() {
    let e = Generator::parse(
        "name = \"g\"\nlabel = \"what??/\"\ndescription = \"d\"\n",
        "g",
    )
    .unwrap_err()
    .to_string();
    assert!(e.contains("label"), "{e}");
}

#[test]
fn a_choice_needs_labels_and_a_default_among_them() {
    let choice = |choices: &str, default: &str| {
        format!("[[param]]\nname = \"m\"\nlabel = \"L\"\nkind = \"choice\"\n{choices}{default}\n")
    };
    assert!(error(&choice("choices = []\n", "default = \"x\"")).contains("1 to 16 labels"));
    assert!(error(&choice("", "default = \"x\"")).contains("1 to 16 labels"));
    assert!(
        error(&choice("choices = [\"a\", \"a\"]\n", "default = \"a\""))
            .contains("duplicate choice")
    );
    assert!(
        error(&choice("choices = [\"a\"]\n", "default = \"b\"")).contains("not one of the choices")
    );
    assert!(error(&choice("choices = [\"a\"]\n", "")).contains("needs a default label"));
    assert!(
        error(&choice("choices = [\"!!\"]\n", "default = \"!!\""))
            .contains("needs a letter or a digit")
    );
}

#[test]
fn a_value_needs_a_range_and_a_default_inside_it() {
    let value = |fields: &str| {
        format!("[[param]]\nname = \"v\"\nlabel = \"L\"\nkind = \"value\"\n{fields}\n")
    };
    assert!(error(&value("max = 8\ndefault = 1")).contains("needs min and max"));
    assert!(error(&value("min = 9\nmax = 8\ndefault = 8")).contains("min 9 is above max 8"));
    assert!(error(&value("min = 0\nmax = 8\ndefault = 9")).contains("default 9 is outside 0 to 8"));
    assert!(error(&value("min = 0\nmax = 8")).contains("needs an integer default"));
    assert!(
        error(&value("min = 0\nmax = 8\ndefault = 1\nchoices = [\"a\"]"))
            .contains("choices does not apply to kind value")
    );
    assert!(parse(&value("min = -8\nmax = 8\ndefault = -8")).is_ok());
}

#[test]
fn texts_that_do_not_fit_a_c_string_are_refused() {
    for bad in [
        "name = \"g\"\nlabel = \"say \\\"hi\\\"\"\ndescription = \"d\"\n",
        "name = \"g\"\nlabel = \"G\"\ndescription = \"caf\u{e9}\"\n",
    ] {
        assert!(Generator::parse(bad, "g").is_err(), "{bad}");
    }
    let long = format!(
        "name = \"g\"\nlabel = \"{}\"\ndescription = \"d\"\n",
        "x".repeat(25)
    );
    assert!(
        Generator::parse(&long, "g")
            .unwrap_err()
            .to_string()
            .contains("1 to 24")
    );
}

#[test]
fn an_unknown_field_is_refused() {
    assert!(parse("colour = \"red\"\n").is_err());
}

fn folder(files: &[(&str, &str)]) -> BTreeMap<String, Vec<u8>> {
    files
        .iter()
        .map(|(p, t)| (p.to_string(), t.as_bytes().to_vec()))
        .collect()
}

#[test]
fn a_missing_file_is_named_in_the_error() {
    let no_generate = folder(&[("generators/g/generator.toml", HEAD)]);
    let e = Generator::read(&MapFiles(&no_generate), "g")
        .unwrap_err()
        .to_string();
    assert_eq!(e, "generators/g: missing generate.c or generate.gen");
    let no_toml = folder(&[("generators/g/generate.c", "")]);
    let e = Generator::read(&MapFiles(&no_toml), "g")
        .unwrap_err()
        .to_string();
    assert_eq!(e, "generators/g: missing generator.toml");
    let broken = folder(&[
        ("generators/g/generator.toml", "name = 1"),
        ("generators/g/generate.c", ""),
    ]);
    let e = Generator::read(&MapFiles(&broken), "g")
        .unwrap_err()
        .to_string();
    assert!(e.starts_with("generators/g/generator.toml: "), "{e}");
}

#[test]
fn a_number_may_follow_the_length_of_the_track() {
    let length = |fields: &str| {
        format!("[[param]]\nname = \"v\"\nlabel = \"L\"\nkind = \"value\"\n{fields}\n")
    };
    let g = parse(&length("min = 0\nmax = \"length\"\ndefault = 4")).unwrap();
    assert_eq!(
        g.params()[0].kind(),
        &ParamKind::Value {
            min: 0,
            max: Max::Length,
            default: 4
        }
    );
    // what the device stores a value within: up to the longest track
    assert_eq!(g.params()[0].range(), (0, 128));
    assert!(parse(&length("min = 1\nmax = \"length\"\ndefault = 128")).is_ok());
    let e = error(&length("min = 0\nmax = \"length\"\ndefault = 129"));
    assert!(
        e.contains("default 129 is outside 0 to 128, the longest track"),
        "{e}"
    );
    let e = error(&length("min = 2\nmax = \"length\"\ndefault = 4"));
    assert!(
        e.contains("min 2 must be 0 or 1 when max is \"length\""),
        "{e}"
    );
    let e = error(&length("min = 0\nmax = \"width\"\ndefault = 4"));
    assert!(e.contains("max must be a number or \"length\""), "{e}");
    let e = error(&length("min = 0\nmax = 1.5\ndefault = 0"));
    assert!(e.contains("max must be a number or \"length\""), "{e}");
}

#[test]
fn what_a_query_cannot_carry_is_refused_naming_the_entry() {
    let choices = |n: usize| {
        let labels: Vec<String> = (0..n).map(|i| format!("\"c{i}\"")).collect();
        format!(
            "[[param]]\nname = \"m\"\nlabel = \"L\"\nkind = \"choice\"\nchoices = [{}]\ndefault = \"c0\"\n",
            labels.join(", ")
        )
    };
    assert!(parse(&choices(16)).is_ok());
    let e = error(&choices(17));
    assert!(
        e.contains("param \"m\"") && e.contains("1 to 16 labels"),
        "{e}"
    );
    let long = format!(
        "[[param]]\nname = \"m\"\nlabel = \"L\"\nkind = \"choice\"\nchoices = [\"{}\"]\ndefault = \"{0}\"\n",
        "x".repeat(25)
    );
    let e = error(&long);
    assert!(e.contains("param \"m\"") && e.contains("1 to 24"), "{e}");
    let wide = |name: &str, label: &str| {
        format!(
            "[[param]]\nname = \"{name}\"\nlabel = \"{label}\"\nkind = \"value\"\nmin = 0\nmax = 8\ndefault = 4\n"
        )
    };
    assert!(parse(&wide(&"n".repeat(24), &"l".repeat(24))).is_ok());
    assert!(error(&wide(&"n".repeat(25), "L")).contains("name"));
    let e = error(&wide("n", &"l".repeat(25)));
    assert!(e.contains("param \"n\"") && e.contains("label"), "{e}");
    let text = |description: &str| {
        format!("name = \"g\"\nlabel = \"G\"\ndescription = \"{description}\"\n")
    };
    assert!(Generator::parse(&text(&"d".repeat(96)), "g").is_ok());
    let e = Generator::parse(&text(&"d".repeat(97)), "g")
        .unwrap_err()
        .to_string();
    assert!(e.contains("description") && e.contains("1 to 96"), "{e}");
}
