//! The unit of a declaration file: a table header with the comment lines above it and the lines below it up to the next such unit.
//!
//! Both users of the folder `sdk/decl/` cut text this way: the loader (`decl.rs`) to put the `[[import]]` entries of the provider files in their declared
//! order, and the conversion command (`split.rs`) to route each unit to its file. A header is a line that starts in column 0 with `[` or `[[`, a dotted path and
//! the closing bracket(s), and nothing but a comment after them; no other line of the contract looks like one.

/// One table header with its comments and body.
pub(super) struct Chunk {
    /// The dotted path of the header (`protocol.bulk.flags`) as its segments.
    pub(super) path: Vec<String>,
    /// The text from the first comment line above the header to the line before the next unit; every line ends in a newline.
    pub(super) text: String,
}

impl Chunk {
    /// The first segment of the header: the contract section the unit belongs to.
    pub(super) fn top(&self) -> &str {
        &self.path[0]
    }

    /// The value of the unit's own `name = "..."` line, when it has one.
    pub(super) fn name(&self) -> Option<&str> {
        self.text.lines().find_map(|l| {
            let rest = l.strip_prefix("name")?.trim_start().strip_prefix('=')?;
            let rest = rest.trim_start().strip_prefix('"')?;
            Some(&rest[..rest.find('"')?])
        })
    }

    /// The value of the unit's own `key = "..."` line, when it has one.
    pub(super) fn string(&self, key: &str) -> Option<&str> {
        self.text.lines().find_map(|l| {
            let rest = l.strip_prefix(key)?.trim_start().strip_prefix('=')?;
            let rest = rest.trim_start().strip_prefix('"')?;
            Some(&rest[..rest.find('"')?])
        })
    }
}

/// The segments of a header line, or `None` when the line is not one.
fn header(line: &str) -> Option<Vec<String>> {
    let inner = line.strip_prefix('[')?;
    let (inner, double) = match inner.strip_prefix('[') {
        Some(i) => (i, true),
        None => (inner, false),
    };
    let close = inner.find(']')?;
    let (path, rest) = inner.split_at(close);
    let rest = rest.strip_prefix(']')?;
    let rest = if double {
        rest.strip_prefix(']')?
    } else {
        rest
    };
    let rest = rest.trim();
    if !(rest.is_empty() || rest.starts_with('#')) || path.is_empty() {
        return None;
    }
    if !path
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '"' | ' '))
    {
        return None;
    }
    Some(
        path.split('.')
            .map(|s| s.trim().trim_matches('"').to_string())
            .collect(),
    )
}

/// The units of `text`, in order. Lines before the first header (a file's opening comment) belong to the first unit.
pub(super) fn chunks(text: &str) -> Vec<Chunk> {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let heads: Vec<(usize, Vec<String>)> = lines
        .iter()
        .enumerate()
        .filter_map(|(i, l)| header(l.trim_end_matches(['\n', '\r'])).map(|p| (i, p)))
        .collect();
    let mut starts = vec![];
    for (n, (at, _)) in heads.iter().enumerate() {
        let floor = if n == 0 { 0 } else { heads[n - 1].0 + 1 };
        let mut s = *at;
        while s > floor && lines[s - 1].trim_start().starts_with('#') {
            s -= 1;
        }
        starts.push(if n == 0 { 0 } else { s });
    }
    heads
        .into_iter()
        .enumerate()
        .map(|(n, (_, path))| {
            let end = starts.get(n + 1).copied().unwrap_or(lines.len());
            let mut text: String = lines[starts[n]..end].concat();
            if !text.ends_with('\n') {
                text.push('\n');
            }
            Chunk { path, text }
        })
        .collect()
}

#[cfg(test)]
mod tests;
