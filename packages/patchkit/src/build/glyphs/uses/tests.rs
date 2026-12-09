use super::*;

#[test]
fn only_a_real_include_directive_names_the_header() {
    for yes in [
        "#include <dk_glyphs.h>",
        "  #  include \"dk_glyphs.h\"",
        "#include <dk_glyphs.h> /* knobs */",
    ] {
        assert!(includes_header(yes), "{yes}");
    }
    for no in [
        "// #include <dk_glyphs.h>",
        "/* see dk_glyphs.h */",
        "#include <dk_glyphs.hpp>",
        "#include <other_dk_glyphs.h>",
        "#define X \"dk_glyphs.h\"",
    ] {
        assert!(!includes_header(no), "{no}");
    }
}

#[test]
fn files_of_build_output_and_the_modules_own_tests_are_not_sources() {
    let file = |p: &str| {
        (
            p.to_string(),
            "#include <dk_glyphs.h>\ndk_glyph_a_b;".to_string(),
        )
    };
    for skipped in [
        "build/gen/x.c",
        "tests/t.c",
        ".hidden/x.c",
        "src/readme.txt",
    ] {
        let u = uses_of_files(&[file(skipped)]);
        assert!(!u.includes && u.names.is_empty(), "{skipped}");
    }
    // `tests` is only the module's own top folder
    let u = uses_of_files(&[file("src/tests/t.c")]);
    assert!(u.includes);
    assert_eq!(u.names, ["dk_glyph_a_b"]);
}
