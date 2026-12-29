//! A Rust object whose panic handler reads nothing of the `PanicInfo` (`[package.metadata.patchkit] panic-info-unused`, which `dkrt-svc-rt`
//! sets for every service file): a failed check still reaches the handler with the return address of its site on the stack, which is what a
//! panic record keeps, and the object holds no formatting code. The code is run on the ColdFire interpreter. Skips without the toolchain.

use coldfire::{Bus, BusError, Cpu};
use patchkit::build::toolchain::{Env, TempDir};
use patchkit::build::{cf, rust};
use std::path::Path;

const LOAD: u32 = 0x1000;
/// The handler writes [`REACHED`] here.
const MARK: u32 = 0x8000;
const REACHED: u32 = 0x0000_dead;
const SP: u32 = 0xf000;

struct Ram(Vec<u8>);

impl Bus for Ram {
    fn read8(&mut self, addr: u32) -> Result<u8, BusError> {
        self.0
            .get(addr as usize)
            .copied()
            .ok_or(BusError { addr, write: false })
    }
    fn read16(&mut self, addr: u32) -> Result<u16, BusError> {
        Ok(u16::from_be_bytes([
            self.read8(addr)?,
            self.read8(addr + 1)?,
        ]))
    }
    fn read32(&mut self, addr: u32) -> Result<u32, BusError> {
        Ok(u32::from(self.read16(addr)?) << 16 | u32::from(self.read16(addr + 2)?))
    }
    fn write8(&mut self, addr: u32, value: u8) -> Result<(), BusError> {
        *self
            .0
            .get_mut(addr as usize)
            .ok_or(BusError { addr, write: true })? = value;
        Ok(())
    }
    fn write16(&mut self, addr: u32, value: u16) -> Result<(), BusError> {
        for (i, byte) in value.to_be_bytes().iter().enumerate() {
            self.write8(addr + i as u32, *byte)?;
        }
        Ok(())
    }
    fn write32(&mut self, addr: u32, value: u32) -> Result<(), BusError> {
        for (i, byte) in value.to_be_bytes().iter().enumerate() {
            self.write8(addr + i as u32, *byte)?;
        }
        Ok(())
    }
}

/// A panic handler as `service!` writes it: it reads nothing and goes through `dk_panic_without_info`.
const HANDLER: &str = r#"
#[no_mangle]
pub extern "C" fn dk_panic_without_info() -> ! {
    unsafe { core::ptr::write_volatile(MARK as *mut u32, REACHED) }
    loop {}
}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { dk_panic_without_info() }
"#;

fn crate_in(dir: &Path, body: &str) -> std::path::PathBuf {
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(
        dir.join("Cargo.lock"),
        "version = 4\n\n[[package]]\nname = \"cf-quiet-proof\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    let manifest = dir.join("Cargo.toml");
    std::fs::write(
        &manifest,
        "[package]\nname = \"cf-quiet-proof\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[package.metadata.patchkit]\npanic-info-unused = true\n\
         [lib]\ncrate-type = [\"staticlib\"]\n[workspace]\n[profile.release]\npanic = \"abort\"\nopt-level = \"s\"\n",
    )
    .unwrap();
    let lib =
        format!("#![no_std]\nconst MARK: u32 = {MARK};\nconst REACHED: u32 = {REACHED};\n{body}");
    std::fs::write(dir.join("src/lib.rs"), lib).unwrap();
    manifest
}

fn toolchain() -> Option<Env> {
    let env = Env::new(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."));
    (env.m68k_or_skip() && env.codegen_gcc_or_skip()).then_some(env)
}

/// One export for each kind of check that core reports: an index, `expect`, `assert_eq!`, and the length check of `copy_from_slice` (which
/// `core` calls from inside itself).
const CHECKS: &str = r#"
use core::hint::black_box;
#[no_mangle]
pub extern "C" fn index(i: u32) -> u32 {
    black_box([1u32, 2, 3, 4])[i as usize]
}
#[no_mangle]
pub extern "C" fn expect(i: u32) -> u32 {
    black_box((i == 0).then_some(i)).expect("not zero")
}
#[no_mangle]
pub extern "C" fn equal(i: u32) -> u32 {
    assert_eq!(black_box(i), 0);
    i
}
#[no_mangle]
pub extern "C" fn copy(n: u32) -> u32 {
    let mut to = [0u8; 8];
    black_box(&mut to[..])[..n as usize].copy_from_slice(&black_box([7u8; 8])[..4]);
    u32::from(to[0])
}
"#;

#[test]
fn a_failed_check_reaches_the_handler_with_its_site_on_the_stack() {
    let Some(env) = toolchain() else { return };
    let dir = TempDir::new("pk-rust-quiet-test-").unwrap();
    let manifest = crate_in(dir.path(), &format!("{HANDLER}{CHECKS}"));
    let (canonical, _, info) = rust::object_proto(&env, &manifest, &[]).unwrap();
    let proto = canonical.proto;
    let object = cf::dko_from_proto(&proto, info, None).unwrap();
    let linked = patchkit::link::link(&object, u64::from(LOAD), &Default::default()).unwrap();
    // the argument that fails each check
    for (entry, argument) in [("index", 4), ("expect", 1), ("equal", 1), ("copy", 5)] {
        let mut ram = Ram(vec![0; 0x10000]);
        let at = LOAD as usize;
        ram.0[at..at + linked.image.len()].copy_from_slice(&linked.image);
        ram.write32(SP + 4, argument).unwrap();
        let mut cpu = Cpu::new();
        cpu.pc = linked.symbols[entry] as u32;
        cpu.sr = 0x2700;
        cpu.a[7] = SP;
        for _ in 0..10_000 {
            if ram.read32(MARK).unwrap() == REACHED {
                break;
            }
            cpu.step(&mut ram).unwrap();
            assert_eq!(cpu.last_exception, None, "{entry}");
        }
        assert_eq!(ram.read32(MARK).unwrap(), REACHED, "{entry}");
        let start = linked.symbols[entry] as u32;
        let size = proto.symbols.iter().find(|s| s.name == entry).unwrap().size as u32;
        assert!(
            (cpu.a[7]..SP)
                .step_by(2)
                .any(|a| (start..=start + size).contains(&ram.read32(a).unwrap())),
            "{entry}: no return address into the site on the stack"
        );
    }
}

#[test]
fn an_object_that_formats_is_refused() {
    let Some(env) = toolchain() else { return };
    let dir = TempDir::new("pk-rust-quiet-test-").unwrap();
    let formats = r#"
struct Sink;
impl core::fmt::Write for Sink {
    fn write_str(&mut self, _: &str) -> core::fmt::Result { Ok(()) }
}
#[no_mangle]
pub extern "C" fn show(n: u32) {
    let _ = core::fmt::write(&mut Sink, format_args!("{n}"));
}
"#;
    let manifest = crate_in(dir.path(), &format!("{HANDLER}{formats}"));
    let e = rust::object_proto(&env, &manifest, &[])
        .map(|_| ())
        .unwrap_err()
        .to_string();
    assert!(e.contains("core::fmt"), "{e}");
}

/// A crate that inherits the flag through a dependency and has a handler of its own would get garbage as its `PanicInfo`.
#[test]
fn a_crate_with_a_handler_of_its_own_is_refused() {
    let Some(env) = toolchain() else { return };
    let dir = TempDir::new("pk-rust-quiet-test-").unwrap();
    let manifest = crate_in(
        dir.path(),
        "#[panic_handler]\nfn panic(_: &core::panic::PanicInfo) -> ! { loop {} }\n\
         #[no_mangle]\npub extern \"C\" fn one() -> u32 { 1 }\n",
    );
    let e = rust::object_proto(&env, &manifest, &[])
        .map(|_| ())
        .unwrap_err()
        .to_string();
    assert!(e.contains("service!"), "{e}");
}
