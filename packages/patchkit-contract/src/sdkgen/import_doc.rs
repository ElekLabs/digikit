//! The Doxygen comment above the prototype of a service import in `sdk/include/dk/gen/imports/<service>.h`: the brief (`doc`), one `@param` per
//! parameter (the text of `params`, or the bare name when undocumented), `@return`, `@since`, `@note` with the context and the need, and an `@code` example.

use super::*;

/// The width the comment text wraps at, counting the ` * ` margin.
const WIDTH: usize = 100;

/// Prose for a Doxygen comment: a `<` or `>` outside a backtick span is written `\<` or `\>`, so that `<dk/platform/ui.h>` and `DK_MACHINE_ID_<ID>` are not read as HTML tags. The
/// one rule for every prose field; the `@code` example is not prose.
fn prose(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut code = false;
    for c in text.chars() {
        match c {
            '`' => code = !code,
            '<' | '>' if !code => out.push('\\'),
            _ => {}
        }
        out.push(c);
    }
    out
}

/// `lead` (a tag and its name, or nothing) and `text` as comment lines of at most `WIDTH` columns.
fn wrapped(s: &mut String, lead: &str, text: &str) {
    let mut line = format!(" * {lead}");
    let mut fresh = lead.is_empty();
    for word in text.split_whitespace() {
        if line.len() + 1 + word.len() > WIDTH && line.trim() != "*" {
            s.push_str(line.trim_end());
            s.push('\n');
            line = String::from(" *");
            fresh = true;
        }
        if !fresh {
            line.push(' ');
        } else if line.len() == 2 {
            line.push(' ');
        }
        line.push_str(word);
        fresh = false;
    }
    s.push_str(line.trim_end());
    s.push('\n');
}

/// The comment of one import: `need` is the sentence that tells what happens without its provider (empty when there is none).
pub(super) fn comment(im: &Import, sig: &Sig, svc: &str, need: &str) -> String {
    let mut s = String::from("/**\n");
    wrapped(&mut s, "", &prose(&im.doc));
    s.push_str(" *\n");
    for (_, name) in &sig.args {
        match im.params.get(name) {
            Some(text) => wrapped(&mut s, &format!("@param {name}"), &prose(text)),
            None => {
                let _ = writeln!(s, " * @param {name}");
            }
        }
    }
    if let Some(r) = &im.returns {
        wrapped(&mut s, "@return", &prose(r));
    }
    let _ = writeln!(
        s,
        " * @since {svc} {}",
        im.since.as_deref().unwrap_or_default()
    );
    // one line: it is the fact a reader greps for
    let note = format!(
        "@note Context: {}.{need}",
        im.context.as_deref().unwrap_or_default()
    );
    let _ = writeln!(s, " * {}", prose(&note));
    if let Some(e) = &im.example {
        s.push_str(" * @code\n");
        for l in e.trim_end().lines() {
            s.push_str(format!(" * {l}").trim_end());
            s.push('\n');
        }
        s.push_str(" * @endcode\n");
    }
    s.push_str(" */\n");
    s
}
