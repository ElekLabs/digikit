//! The words a generator declares (names, labels, the description) and the rules for them, in one place.

use crate::error::*;

/// The longest name of a generator or a parameter: it is part of the C names around it.
pub(super) const NAME_MAX_BYTES: usize = 24;
/// The longest label of a generator or a parameter.
pub(super) const LABEL_MAX_BYTES: usize = 24;
/// The longest description of a generator: one line of the device page.
pub(super) const DESCRIPTION_MAX_BYTES: usize = 96;

/// The words C reserves (to C23), which a name that becomes a struct member or a function name may not be.
const C_KEYWORDS: &[&str] = &[
    "alignas",
    "alignof",
    "auto",
    "bool",
    "break",
    "case",
    "char",
    "const",
    "constexpr",
    "continue",
    "default",
    "do",
    "double",
    "else",
    "enum",
    "extern",
    "false",
    "float",
    "for",
    "goto",
    "if",
    "inline",
    "int",
    "long",
    "nullptr",
    "register",
    "restrict",
    "return",
    "short",
    "signed",
    "sizeof",
    "static",
    "static_assert",
    "struct",
    "switch",
    "thread_local",
    "true",
    "typedef",
    "typeof",
    "typeof_unqual",
    "union",
    "unsigned",
    "void",
    "volatile",
    "while",
];

/// A name: a lower-case letter, then lower-case letters, digits and `_`, and not a C keyword.
pub(super) fn name(what: &str, text: &str) -> Result<()> {
    let mut chars = text.chars();
    let valid = chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    if !valid || text.len() > NAME_MAX_BYTES {
        return Err(err!(
            "{what} {text:?} must be 1 to {NAME_MAX_BYTES} characters: a lower-case letter, then lower-case letters, digits and _"
        ));
    }
    if C_KEYWORDS.contains(&text) {
        return Err(err!("{what} {text:?} is a C keyword"));
    }
    Ok(())
}

/// Text that goes into a C string and a TypeScript string as it is: printable ASCII without a quote or a backslash.
pub(super) fn plain(what: &str, text: &str, max_bytes: usize) -> Result<()> {
    let plain = text
        .bytes()
        .all(|b| (0x20..0x7f).contains(&b) && b != b'"' && b != b'\\' && b != b'\'');
    // `??/` and the other trigraphs are read by some C compilers inside a string
    if text.is_empty() || text.len() > max_bytes || !plain || text.contains("??") {
        return Err(err!(
            "{what} {text:?} must be 1 to {max_bytes} printable ASCII characters without a quote, a backslash or ??"
        ));
    }
    Ok(())
}

/// The C text of a number: the smallest `int32_t` has no literal (`-2147483648` is a minus sign and a number too big for `int`).
pub(super) fn c_int(n: i32) -> String {
    if n == i32::MIN {
        "(-2147483647 - 1)".to_string()
    } else {
        n.to_string()
    }
}
