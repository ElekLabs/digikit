//! The store names of the project files (docs/design/digikit-project.md section 5): `projects/<number>-<name>.dkp`, the number `001` to `128` (the slot the stock menus show: firmware slot + 1), and `projects/archive/<name>-<stamp>.dkp`.
//!
//! The name is the stock project name as the slot listing reads it: 16 bytes, zero padded, bytes of 0x80 and up stored as 0 by the firmware. A store path is 1 to 159 bytes of
//! 0x20 to 0x7e, so the bytes of the stock table that are not (`c5 c4 d6 dc df c6 d8 c7 d1`, stored as 0 or kept) and anything else outside that range become `_`, and so does `/`.
//! Trailing spaces and zeros are padding and go; a name that is nothing but padding gives an empty name part (`013-.dkp`).

/// The folder of the project files and the folder of the archive.
pub const DIR: &[u8] = b"projects";
pub const ARCHIVE_DIR: &[u8] = b"projects/archive";
/// The extension of a project file.
pub const EXT: &[u8] = b".dkp";
/// The most bytes of a path of this service: `projects/archive/` + 16 + `-` + 8 + `-N` + `.dkp`.
pub const PATH_MAX: usize = 48;
/// The most archive files of one name and stamp: the first has no suffix, the others `-2` to `-9` (one digit keeps the longest path within [`PATH_MAX`]).
pub const ARCHIVE_COPIES_MAX: u32 = 9;
/// The stock name length.
pub const NAME_MAX: usize = 16;

/// A path of this service (bytes of 0x20 to 0x7e, at most [`PATH_MAX`]).
#[derive(Clone, Copy)]
pub struct Path {
    pub b: [u8; PATH_MAX],
    pub n: usize,
}

impl Path {
    pub const EMPTY: Path = Path {
        b: [0; PATH_MAX],
        n: 0,
    };
    pub fn as_bytes(&self) -> &[u8] {
        &self.b[..self.n]
    }
    fn push(&mut self, s: &[u8]) {
        let mut i = 0;
        while i < s.len() {
            self.b[self.n + i] = s[i];
            i += 1;
        }
        self.n += s.len();
    }
    /// A path as the store holds it: bytes of 0x20 to 0x7e only (a carried path is checked with this).
    pub fn from_store_bytes(s: &[u8]) -> Option<Path> {
        if !s.iter().all(|b| (0x20..=0x7e).contains(b)) {
            return None;
        }
        Path::from_bytes(s)
    }
    pub fn from_bytes(s: &[u8]) -> Option<Path> {
        if s.len() > PATH_MAX {
            return None;
        }
        let mut p = Path::EMPTY;
        p.push(s);
        Some(p)
    }
}

/// The length of `name` without its trailing spaces and zeros.
pub fn trimmed_len(name: &[u8]) -> usize {
    let mut n = name.len().min(NAME_MAX);
    while n > 0 && (name[n - 1] == 0 || name[n - 1] == b' ') {
        n -= 1;
    }
    n
}

/// The length of `name` without its trailing zeros only (what the header's name length is: the name as read, spaces kept).
pub fn trimmed_len_raw(name: &[u8]) -> usize {
    let mut n = name.len().min(NAME_MAX);
    while n > 0 && name[n - 1] == 0 {
        n -= 1;
    }
    n
}

/// The name part of a file name: the trimmed stock name with each byte that a store path cannot hold (or `/`) as `_`.
pub fn clean(name: &[u8], out: &mut [u8; NAME_MAX]) -> usize {
    let n = trimmed_len(name);
    let mut i = 0;
    while i < n {
        let c = name[i];
        out[i] = if !(0x20..=0x7e).contains(&c) || c == b'/' {
            b'_'
        } else {
            c
        };
        i += 1;
    }
    n
}

/// The most firmware slots: 0 to 127.
pub const SLOTS: u32 = 128;

/// The file number of a firmware slot (0 to 127): the number the stock menus show, 1 to 128. The only place that maps between the two.
pub const fn file_number(slot: u32) -> u32 {
    slot + 1
}

/// The firmware slot of a file number (1 to 128); `None` for 0 and above 128.
pub const fn slot_of_number(number: u32) -> Option<u32> {
    if number >= 1 && number <= SLOTS {
        Some(number - 1)
    } else {
        None
    }
}

fn digits3(number: u32, out: &mut [u8; 3]) {
    out[0] = b'0' + (number / 100 % 10) as u8;
    out[1] = b'0' + (number / 10 % 10) as u8;
    out[2] = b'0' + (number % 10) as u8;
}

/// `projects/<number>-<name>.dkp` for the firmware `slot` 0 to 127 (number 001 to 128).
pub fn file_path(slot: u32, name: &[u8]) -> Path {
    numbered_path(slot, name, b"")
}

/// The second file name of a slot, `projects/<number>b-<name>.dkp`: the copy of a loaded file under the live stamp the load gave (the bridge). The mark `b` sits right after the
/// slot number, where no project name reaches (a name follows the `-`), so a name with a dot or a `b` in it is never taken for a bridge. A service without the mark does not
/// list the name as a project file of any slot: it neither loads, archives nor removes a bridge.
pub fn bridge_path(slot: u32, name: &[u8]) -> Path {
    numbered_path(slot, name, BRIDGE_MARK)
}

/// Which of the two names of a slot a file has.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FileKind {
    Normal,
    Bridge,
}

/// A listing row that is a project file of a slot, in parts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Row<'a> {
    pub slot: u32,
    pub kind: FileKind,
    /// The name part: the bytes between the `-` and `.dkp`.
    pub name: &'a [u8],
}

/// Is `path` the second name of a slot?
pub fn is_bridge(path: &[u8]) -> bool {
    matches!(
        parse_row(path),
        Some(Row {
            kind: FileKind::Bridge,
            ..
        })
    )
}

/// The mark of the second name, between the slot number and the `-`.
const BRIDGE_MARK: &[u8] = b"b";

fn numbered_path(slot: u32, name: &[u8], mark: &[u8]) -> Path {
    let mut p = Path::EMPTY;
    p.push(DIR);
    p.push(b"/");
    let mut d = [0u8; 3];
    digits3(file_number(slot), &mut d);
    p.push(&d);
    p.push(mark);
    p.push(b"-");
    let mut c = [0u8; NAME_MAX];
    let n = clean(name, &mut c);
    p.push(&c[..n]);
    p.push(EXT);
    p
}

fn hex8(v: u32, out: &mut [u8; 8]) {
    let mut i = 0;
    while i < 8 {
        let d = ((v >> (28 - 4 * i)) & 15) as u8;
        out[i] = if d < 10 { b'0' + d } else { b'a' + d - 10 };
        i += 1;
    }
}

/// `projects/archive/<name>-<stamp>.dkp`, the stamp as 8 lower case hex digits.
pub fn archive_path(name: &[u8], stamp: u32) -> Path {
    archive_path_copy(name, stamp, 1)
}

/// The `copy`-th archive path of a name and stamp (`copy` 1 to [`ARCHIVE_COPIES_MAX`]): copy 1 is [`archive_path`], copy `n` adds `-n` before the extension.
pub fn archive_path_copy(name: &[u8], stamp: u32, copy: u32) -> Path {
    let mut p = Path::EMPTY;
    p.push(ARCHIVE_DIR);
    p.push(b"/");
    let mut c = [0u8; NAME_MAX];
    let n = clean(name, &mut c);
    p.push(&c[..n]);
    p.push(b"-");
    let mut h = [0u8; 8];
    hex8(stamp, &mut h);
    p.push(&h);
    if copy > 1 && copy <= ARCHIVE_COPIES_MAX {
        p.push(&[b'-', b'0' + copy as u8]);
    }
    p.push(EXT);
    p
}

/// A listing row `projects/<number>[b]-<name>.dkp` (the row's whole path) in parts: `None` for any other row (the archive folder, a file of another shape, a number outside 1 to 128).
pub fn parse_row(row: &[u8]) -> Option<Row<'_>> {
    let pre = DIR.len() + 1;
    if row.len() < pre + 4 + EXT.len() || &row[..DIR.len()] != DIR || row[DIR.len()] != b'/' {
        return None;
    }
    let f = &row[pre..];
    if !f.ends_with(EXT) {
        return None;
    }
    let mut v = 0u32;
    let mut i = 0;
    while i < 3 {
        if !f[i].is_ascii_digit() {
            return None;
        }
        v = v * 10 + (f[i] - b'0') as u32;
        i += 1;
    }
    let (kind, dash) = if f[3] == BRIDGE_MARK[0] {
        (FileKind::Bridge, 4)
    } else {
        (FileKind::Normal, 3)
    };
    if f.len() < dash + 1 + EXT.len() || f[dash] != b'-' {
        return None;
    }
    Some(Row {
        slot: slot_of_number(v)?,
        kind,
        name: &f[dash + 1..f.len() - EXT.len()],
    })
}

#[cfg(test)]
mod tests;
