//! A path of the card's module store (`digikit/` of a card folder), as the page names it.
/// `name` is a path inside the store: relative, `/`-separated, with no `.` or `..` and nothing empty, so it cannot leave the store.
pub(super) fn inside_store(name: &str) -> Result<&str, String> {
    let plain = name
        .split('/')
        .all(|part| !part.is_empty() && part != "." && part != "..")
        && !name.contains(['\\', ':']);
    if plain {
        Ok(name)
    } else {
        Err(format!("{name:?} is not a path inside the card's store"))
    }
}

#[cfg(test)]
mod tests;
