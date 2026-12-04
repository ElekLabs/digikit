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
