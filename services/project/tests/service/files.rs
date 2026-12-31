//! Files and paths of the fake store.
use dkrt_svc_project::dkp::{self, Image};
use dkrt_svc_project::store_name;

pub(crate) const DEV: u16 = 0x1234;
pub(crate) const OWNER: &[u8] = b"test/owner";

pub(crate) fn n16(s: &[u8]) -> [u8; 16] {
    let mut n = [0u8; 16];
    n[..s.len()].copy_from_slice(s);
    n
}

/// A project file as a store holds it: the image bytes up to `used`.
pub(crate) fn file_bytes(
    slot: u8,
    name: &[u8],
    stamp: u32,
    counter: u32,
    data: &[(&[u8], &[u8])],
) -> Vec<u8> {
    let mut i = Box::new(Image::new());
    dkp::reset(&mut i.0, DEV, slot, &n16(name), stamp);
    for (k, v) in data {
        let bare = k.strip_prefix(b"test/owner/").unwrap_or(k);
        dkp::put(&mut i.0, dkp::Room::whole(), OWNER, bare, v).unwrap();
    }
    dkp::seal(&mut i.0, counter);
    let used = dkp::head_of(&i.0).used as usize;
    i.0[..used].to_vec()
}

/// A project file close to the size limit: as many settings of 1000 bytes as fit beside `k` = `v`.
pub(crate) fn large_file(slot: u8, name: &[u8], stamp: u32, counter: u32, v: &[u8]) -> Vec<u8> {
    let filler = [5u8; 1000];
    let keys: Vec<String> = (0..(dkp::AREA - 1024) / 1024)
        .map(|n| format!("test/owner/f{n:02}"))
        .collect();
    let mut data: Vec<(&[u8], &[u8])> = vec![(b"test/owner/k", v)];
    data.extend(keys.iter().map(|k| (k.as_bytes(), &filler[..])));
    file_bytes(slot, name, stamp, counter, &data)
}

pub(crate) fn path(slot: u32, name: &[u8]) -> Vec<u8> {
    store_name::file_path(slot, &n16(name)).as_bytes().to_vec()
}

/// A project file with record parts: `parts` are (tag, bytes), in order, after the module list and the data.
pub(crate) fn file_with_parts(
    slot: u8,
    name: &[u8],
    stamp: u32,
    counter: u32,
    data: &[(&[u8], &[u8])],
    parts: &[(u8, &[u8])],
) -> Vec<u8> {
    let mut i = Box::new(Image::new());
    dkp::reset(&mut i.0, DEV, slot, &n16(name), stamp);
    for (k, v) in data {
        let bare = k.strip_prefix(b"test/owner/").unwrap_or(k);
        dkp::put(&mut i.0, dkp::Room::whole(), OWNER, bare, v).unwrap();
    }
    for (tag, bytes) in parts {
        let window = dkp::part_splice(&mut i.0, *tag, 0, 0, bytes.len()).unwrap();
        i.0[window].copy_from_slice(bytes);
    }
    dkp::seal(&mut i.0, counter);
    let used = dkp::head_of(&i.0).used as usize;
    i.0[..used].to_vec()
}
