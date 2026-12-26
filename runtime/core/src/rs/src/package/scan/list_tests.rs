//! `dkrt_scan` over a small store: what the list says of a file that loads, of one packed before the NAME entry, of one for an older runtime and of one
//! for another device. The files are the packed fixture `test/sine` of both devices (Nx `pack` outputs), the last two cases with a header word or
//! entry changed.
use super::*;
use crate::store_tests::{upload, Fixture};
use std::vec::Vec;

fn sine(device: &str) -> Vec<u8> {
    let p = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(std::format!("../../../../dist/modules/{device}/sine.dkm"));
    std::fs::read(&p).unwrap_or_else(|e| panic!("{}: {e} (nx run test/sine:pack)", p.display()))
}

fn word(f: &[u8], at: u32) -> u32 {
    let at = at as usize;
    u32::from_be_bytes([f[at], f[at + 1], f[at + 2], f[at + 3]])
}

fn set_word(f: &mut [u8], at: u32, v: u32) {
    f[at as usize..at as usize + 4].copy_from_slice(&v.to_be_bytes());
}

/// The sector buffer of the scan, which it else allocates in the firmware heap (a host test has none). Null again when it goes.
struct SectorBuf;

impl SectorBuf {
    fn install() -> SectorBuf {
        static mut BUF: [u32; 128] = [0; 128];
        // SAFETY: the fixture's lock is held, so no other test scans
        unsafe { *addr_of_mut!(SECT) = addr_of_mut!(BUF) as *mut u8 };
        SectorBuf
    }
}

impl Drop for SectorBuf {
    fn drop(&mut self) {
        unsafe { *addr_of_mut!(SECT) = core::ptr::null_mut() };
    }
}

/// `f` as a packer before the NAME entry wrote it: the same header table without that entry.
fn without_name(mut f: Vec<u8>) -> Vec<u8> {
    let (off, size) = (
        word(&f, dkheader::H_KEYS_OFF) as usize,
        word(&f, dkheader::H_KEYS_SIZE) as usize,
    );
    let entry = dkheader::table::ENTRY_HEAD + dkheader::DISPLAY_NAME_BYTES;
    // NAME is the highest tag, so it is the table's last entry
    let at = off + size - entry;
    assert_eq!(
        u16::from_be_bytes([f[at], f[at + 1]]),
        dkheader::tag::NAME,
        "test/sine has a NAME entry"
    );
    f[off + 7] -= 1; // the entry count's low byte
    set_word(&mut f, dkheader::H_KEYS_SIZE, (size - entry) as u32);
    f
}

fn text(b: &[u8]) -> &str {
    let n = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    core::str::from_utf8(&b[..n]).unwrap()
}

#[test]
fn the_list_keeps_name_and_kind_of_a_file_that_does_not_load() {
    let _f = Fixture::new();
    let _sect = SectorBuf::install();
    // the host's device is the DT2 (`Platform::profile` of a test)
    let named = sine("dt2");
    let mut older = named.clone();
    // 0.20.0: another MINOR than this runtime's
    set_word(&mut older, dkheader::H_RUNTIME, 20 << 8);
    let files = [
        ("modules/a.dkm", named.clone()),
        ("modules/b.dkm", without_name(named)),
        ("modules/c.dkm", older),
        ("modules/d.dkm", sine("dn2")),
    ];
    for (path, bytes) in &files {
        assert_eq!(upload(path, bytes), OK, "{path}");
    }

    let mut out: [DkrtScan; 4] = unsafe { core::mem::zeroed() };
    assert_eq!(unsafe { dkrt_scan(out.as_mut_ptr(), 4) }, 4);

    let rows: Vec<_> = out
        .iter()
        .map(|e| {
            (
                text(&e.path),
                e.flags & (SCAN_COMPAT | SCAN_NEEDS),
                text(&e.name),
                e.kind,
            )
        })
        .collect();
    let machine = dkheader::module_type::MACHINE;
    assert_eq!(
        rows,
        [
            ("modules/a.dkm", SCAN_COMPAT | SCAN_NEEDS, "SINE", machine),
            // no name: the menu shows the file name
            ("modules/b.dkm", SCAN_COMPAT | SCAN_NEEDS, "", machine),
            ("modules/c.dkm", SCAN_NEEDS, "SINE", machine),
            ("modules/d.dkm", SCAN_NEEDS, "SINE", machine),
        ]
    );
}
