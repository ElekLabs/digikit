//! The class that a symbol name says a function belongs to.

/// `elektron::MmcFs::open` is of `MmcFs`. Of the standard library only the shared pointers of a type
/// count, as of that type: the rest of it says nothing about which functions belong together.
pub(super) fn class_of(name: &str) -> Option<&str> {
    let parts = segments(name);
    let [.., class, _] = parts.as_slice() else {
        return None;
    };
    if parts[0] != "std" {
        return Some(bare(class)).filter(|class| !class.is_empty());
    }
    let pointer = parts
        .iter()
        .find(|part| part.starts_with("_Sp_counted_ptr"))?;
    let owned = first_argument(pointer)?.trim_end_matches('*');
    segments(owned)
        .last()
        .map(|class| bare(class))
        .filter(|class| !class.is_empty())
}

/// The parts between the `::` that are outside every `<…>` and `(…)`.
fn segments(name: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let (mut depth, mut start) = (0i32, 0);
    let bytes = name.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        match bytes[at] {
            b'<' | b'(' => depth += 1,
            b'>' | b')' => depth -= 1,
            b':' if depth == 0 && bytes.get(at + 1) == Some(&b':') => {
                parts.push(&name[start..at]);
                at += 1;
                start = at + 1;
            }
            _ => {}
        }
        at += 1;
    }
    parts.push(&name[start..]);
    parts
}

/// Without the template arguments and the `~` of a destructor.
fn bare(segment: &str) -> &str {
    let end = segment.find('<').unwrap_or(segment.len());
    segment[..end].trim_start_matches('~')
}

/// `T` of `X<T,_U>`.
fn first_argument(segment: &str) -> Option<&str> {
    let inner = &segment[segment.find('<')? + 1..];
    let mut depth = 0i32;
    for (at, byte) in inner.bytes().enumerate() {
        match byte {
            b'<' | b'(' => depth += 1,
            b'>' if depth == 0 => return Some(&inner[..at]),
            b'>' | b')' => depth -= 1,
            b',' if depth == 0 => return Some(&inner[..at]),
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests;
