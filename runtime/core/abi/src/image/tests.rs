use super::*;
use std::vec;
use std::vec::Vec;

const IMAGE_OFF: usize = 160;
const RELOC_OFF: usize = 176;
const IMPORT_OFF: usize = 192;
const LEN: usize = 224;

fn put(v: &mut [u8], off: u32, val: u32) {
    v[off as usize..off as usize + 4].copy_from_slice(&val.to_be_bytes());
}

/// Recompute the size field and the sha256 after a change.
fn seal(v: &mut [u8]) {
    let n = v.len() as u32;
    put(v, dkheader::H_SIZE, n);
    let mut sha = Sha::new();
    let mut got = [0u8; 32];
    unsafe {
        sha.update(v.as_ptr(), dkheader::H_SHA);
        sha.update_zeros(32);
        sha.update(
            v.as_ptr().add(dkheader::H_SHA as usize + 32),
            n - (dkheader::H_SHA + 32),
        );
        sha.finish(got.as_mut_ptr());
    }
    v[dkheader::H_SHA as usize..dkheader::H_SHA as usize + 32].copy_from_slice(&got);
}

/// One image: 16 bytes at 160, two relocations at 176 (image-relative, import 0), one import slot at 192.
fn good() -> Vec<u8> {
    let mut v = vec![0u8; LEN];
    put(&mut v, dkheader::H_MAGIC, MAGIC);
    put(&mut v, dkheader::H_FORMAT, dkheader::FORMAT);
    put(&mut v, dkheader::H_HDRSIZE, HEADER);
    v[dkheader::H_NAME as usize] = b'm';
    put(&mut v, dkheader::H_IMAGE_OFF, IMAGE_OFF as u32);
    put(&mut v, dkheader::H_IMAGE_SIZE, 16);
    put(&mut v, dkheader::H_ALIGN, 4);
    put(&mut v, dkheader::H_RELOC_OFF, RELOC_OFF as u32);
    put(&mut v, dkheader::H_RELOC_N, 2);
    put(&mut v, dkheader::H_IMPORT_OFF, IMPORT_OFF as u32);
    put(&mut v, dkheader::H_IMPORT_N, 1);
    put(&mut v, dkheader::H_INIT, NONE);
    put(&mut v, dkheader::H_FINI, NONE);
    put(&mut v, dkheader::H_MENU, NONE);
    put(&mut v, dkheader::H_TICK, NONE);
    put(&mut v, RELOC_OFF as u32, 0);
    put(&mut v, RELOC_OFF as u32 + 4, 0);
    put(&mut v, RELOC_OFF as u32 + 8, 12);
    put(&mut v, RELOC_OFF as u32 + 12, 1 << 24);
    seal(&mut v);
    v
}

fn run(v: &[u8]) -> Result<Head, i32> {
    unsafe { head(v.as_ptr(), v.len() as u32, dkrt_sdk::ARENA_BYTES as u32) }
}

/// Change one header word, seal, and expect `code` from `head`.
fn refuses(field: u32, val: u32, code: i32) {
    let mut v = good();
    put(&mut v, field, val);
    seal(&mut v);
    assert_eq!(run(&v).unwrap_err(), code, "field {field} = {val}");
}

#[test]
fn good_header_parses() {
    let v = good();
    let h = run(&v).unwrap();
    assert_eq!((h.image_off, h.image_size, h.bss), (160, 16, 0));
    assert_eq!(
        (h.reloc_off, h.reloc_n, h.import_off, h.import_n),
        (176, 2, 192, 1)
    );
    assert_eq!((h.init, h.fini, h.menu, h.tick), (NONE, NONE, NONE, NONE));
    assert_eq!(unsafe { sections(v.as_ptr(), &h) }, Ok(()));
}

#[test]
fn refuses_bad_magic_format_and_sizes() {
    let v = good();
    assert_eq!(run(&v[..100]).unwrap_err(), E_FORMAT);
    refuses(dkheader::H_MAGIC, 0, E_FORMAT);
    refuses(dkheader::H_FORMAT, dkheader::FORMAT + 1, E_FORMAT);
    refuses(dkheader::H_HDRSIZE, HEADER + 4, E_FORMAT);
    let mut v = good();
    put(&mut v, dkheader::H_SIZE, LEN as u32 + 1);
    assert_eq!(run(&v).unwrap_err(), E_FORMAT);
}

/// The format word, not word 0x30, versions the table encoding: a file of another format is refused with `E_FORMAT` even when it needs no runtime (word 0x30 = 0).
#[test]
fn another_format_is_refused_though_it_needs_no_runtime() {
    let mut v = good();
    put(&mut v, dkheader::H_RUNTIME, 0);
    put(&mut v, dkheader::H_FORMAT, dkheader::FORMAT + 1);
    seal(&mut v);
    assert_eq!(run(&v).unwrap_err(), E_FORMAT);
}

#[test]
fn refuses_bad_sha_and_contract() {
    let mut v = good();
    v[IMAGE_OFF] ^= 1;
    assert_eq!(run(&v).unwrap_err(), E_SHA);
    refuses(dkheader::H_RUNTIME, 0x7fff_ff00, E_CONTRACT);
}

/// The runtime version a module needs is E_CONTRACT for another major, another minor or a higher patch; the runtime's own version, a lower patch and none (0) load.
/// (The device test `entry` showed this once on the firmware before the rule had a host test.)
#[test]
fn a_need_of_another_major_or_minor_or_a_higher_patch_is_refused() {
    let v = dkrt_sdk::RUNTIME_VERSION;
    refuses(dkheader::H_RUNTIME, v.wrapping_add(0x1_0000), E_CONTRACT);
    refuses(dkheader::H_RUNTIME, v.wrapping_add(0x100), E_CONTRACT);
    if v & 255 != 255 {
        refuses(dkheader::H_RUNTIME, v | 255, E_CONTRACT);
    }
    for ok in [v, v & !255, 0] {
        let mut f = good();
        put(&mut f, dkheader::H_RUNTIME, ok);
        seal(&mut f);
        assert!(run(&f).is_ok(), "{ok:#x}");
    }
}

/// 0.11.3 was the last runtime that read the device mask of a `HOOKS` entry as an index in the order of the device files; since 0.12.0 it is the runtime id. A service file
/// packed for 0.11 (its need word names that minor) is E_CONTRACT, not a file whose hooks bind the wrong device.
#[test]
fn a_file_packed_for_the_runtime_before_the_hook_mask_changed_is_refused() {
    assert!(dkrt_sdk::RUNTIME_VERSION >= 0x000c00);
    for old in [0x000b00, 0x000b01, 0x000b02, 0x000b03] {
        refuses(dkheader::H_RUNTIME, old, E_CONTRACT);
    }
}

#[test]
fn refuses_bad_name() {
    let mut v = good();
    v[dkheader::H_NAME as usize] = 0;
    seal(&mut v);
    assert_eq!(run(&v).unwrap_err(), E_FORMAT);
    let mut v = good();
    let n = dkheader::H_NAME as usize;
    v[n..n + dkheader::NAME_LEN as usize].fill(b'a');
    seal(&mut v);
    assert_eq!(run(&v).unwrap_err(), E_FORMAT);
    // the bindings' settings keys start with `~b`: no module takes that name
    let mut v = good();
    v[n..n + 3].copy_from_slice(b"~b\0");
    seal(&mut v);
    assert_eq!(run(&v).unwrap_err(), E_FORMAT);
}

#[test]
fn refuses_bad_fields() {
    refuses(dkheader::H_ALIGN, 0, E_FORMAT);
    refuses(dkheader::H_ALIGN, 32, E_FORMAT);
    refuses(dkheader::H_ALIGN, 3, E_FORMAT);
    refuses(dkheader::H_IMAGE_SIZE, 0, E_FORMAT);
    refuses(dkheader::H_IMAGE_SIZE, LEN as u32 + 1, E_FORMAT);
    refuses(dkheader::H_BSS, dkrt_sdk::ARENA_BYTES as u32 + 1, E_FORMAT);
}

#[test]
fn refuses_out_of_bounds() {
    refuses(dkheader::H_IMAGE_OFF, LEN as u32 - 8, E_FORMAT);
    refuses(dkheader::H_IMAGE_OFF, IMAGE_OFF as u32 + 8, E_FORMAT);
    refuses(dkheader::H_RELOC_N, dkheader::MAX_RELOCS + 1, E_FORMAT);
    refuses(dkheader::H_IMPORT_N, dkheader::MAX_CF_IMPORTS + 1, E_FORMAT);
    refuses(dkheader::H_RELOC_OFF, LEN as u32 - 8, E_FORMAT);
    refuses(dkheader::H_IMPORT_OFF, LEN as u32 - 8, E_FORMAT);
}

#[test]
fn refuses_entry_points_outside_the_image() {
    refuses(dkheader::H_INIT, 16, E_FORMAT);
    refuses(dkheader::H_FINI, 16, E_FORMAT);
    refuses(dkheader::H_MENU, 16, E_FORMAT);
    refuses(dkheader::H_TICK, 16, E_FORMAT);
}

fn sections_of(edit: impl Fn(&mut [u8])) -> Result<(), i32> {
    let mut v = good();
    edit(&mut v);
    seal(&mut v);
    let h = run(&v).unwrap();
    unsafe { sections(v.as_ptr(), &h) }
}

#[test]
fn refuses_bad_relocations() {
    // offset past the last word of the image
    assert_eq!(sections_of(|v| put(v, RELOC_OFF as u32, 13)), Err(E_FORMAT));
    // unknown kind
    assert_eq!(
        sections_of(|v| put(v, RELOC_OFF as u32 + 4, 2 << 24)),
        Err(E_FORMAT)
    );
    // import index not below the import count
    assert_eq!(
        sections_of(|v| put(v, RELOC_OFF as u32 + 12, (1 << 24) | 1)),
        Err(E_FORMAT)
    );
    // the last valid offset and import index
    assert_eq!(sections_of(|v| put(v, RELOC_OFF as u32, 12)), Ok(()));
}

#[test]
fn a_bss_over_the_arena_the_caller_names_is_refused() {
    let mut v = good();
    let h = dkheader::H_BSS as usize;
    v[h..h + 4].copy_from_slice(&4097u32.to_be_bytes());
    seal(&mut v);
    let with = |arena| {
        unsafe { head(v.as_ptr(), v.len() as u32, arena) }
            .map(|_| ())
            .err()
    };
    assert_eq!(with(4096), Some(E_FORMAT));
    assert_eq!(with(8192), None);
}
