//! [`id_change`]: the ids a module committed against the ids it declares. Saved projects and bindings name an entry by its id and its place, so a committed id is never removed, renamed
//! or reordered; a new one goes at the end of its group. The list has one id a line, in table order: `machine <id>`, `effect <id>`, `parameter <unit> <id>` (`-` for a setting of the
//! module). Empty lines and lines that start with `#` are not ids. A group is the machines, the effects, or the parameters of one unit.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum IdKind {
    Machine,
    Effect,
    Parameter,
}

/// One id as declared; `unit` is empty but for a parameter, and `-` for a setting.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct DeclaredId<'a> {
    pub kind: IdKind,
    pub unit: &'a str,
    pub id: &'a str,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum IdChange<'a> {
    /// A line that names no id.
    BadLine(&'a str),
    /// A committed id that the module no longer declares.
    Removed(DeclaredId<'a>),
    /// A committed id whose place holds an id the list does not have.
    Renamed(DeclaredId<'a>, DeclaredId<'a>),
    /// A committed id that is now at another place.
    Reordered(DeclaredId<'a>),
    /// A declared id that the list lacks: a line to add.
    Unlisted(DeclaredId<'a>),
}

fn lines<'a>(list: &'a str) -> impl Iterator<Item = Result<DeclaredId<'a>, &'a str>> + Clone {
    list.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| {
            let mut words = line.split_ascii_whitespace();
            let (kind, first, second, rest) =
                (words.next(), words.next(), words.next(), words.next());
            match (kind, first, second, rest) {
                (Some("machine"), Some(id), None, _) => Ok((IdKind::Machine, "", id)),
                (Some("effect"), Some(id), None, _) => Ok((IdKind::Effect, "", id)),
                (Some("parameter"), Some(unit), Some(id), None) => {
                    Ok((IdKind::Parameter, unit, id))
                }
                _ => Err(line),
            }
            .map(|(kind, unit, id)| DeclaredId { kind, unit, id })
        })
}

fn group<'a>(
    ids: impl Iterator<Item = DeclaredId<'a>>,
    of: DeclaredId<'a>,
) -> impl Iterator<Item = DeclaredId<'a>> {
    ids.filter(move |i| i.kind == of.kind && i.unit == of.unit)
}

/// The first change that breaks the committed `list`, then the first declared id it lacks. `declared` is in table order.
pub fn id_change<'a>(list: &'a str, declared: &[DeclaredId<'a>]) -> Option<IdChange<'a>> {
    if let Some(Err(bad)) = lines(list).find(Result::is_err) {
        return Some(IdChange::BadLine(bad));
    }
    let listed = || lines(list).filter_map(Result::ok);
    for (n, committed) in listed().enumerate() {
        let place = group(listed().take(n), committed).count();
        let now = group(declared.iter().copied(), committed).nth(place);
        match now {
            Some(now) if now.id == committed.id => continue,
            _ if group(declared.iter().copied(), committed).any(|d| d.id == committed.id) => {
                return Some(IdChange::Reordered(committed))
            }
            Some(now) if !group(listed(), committed).any(|l| l.id == now.id) => {
                return Some(IdChange::Renamed(committed, now))
            }
            _ => return Some(IdChange::Removed(committed)),
        }
    }
    declared
        .iter()
        .find(|d| !listed().any(|l| l == **d))
        .map(|d| IdChange::Unlisted(*d))
}

#[cfg(test)]
mod tests;
