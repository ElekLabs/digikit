//! The sampler's interrupt handler and its table on the ColdFire decoder: the shim (`services/sampler/tests/shim/handler.s`)
//! calls the compiled C function of the service file, which counts into a capture in RAM. The shim ends with `rte`, which card
//! code may not hold yet, so this test assembles and links it itself; the service's object is built as it ships.
use coldfire::{Bus, BusError, Cpu, InterruptPolicy};
use patchkit::build::{cf, rust, toolchain::Env};
use std::path::{Path, PathBuf};
use std::process::Command;

const CODE: u32 = 0x4700_0000;
const SHIM: u32 = 0x4700_8000;
const VBR: u32 = 0x4000_0000;
const INTERRUPTED: u32 = 0x4000_1000;
const CAPTURE: u32 = 0x4710_0000;
const STACK: u32 = 0x4720_0000;
const PCSR: u32 = 0xfc08_4000;
const PMR: u32 = 0xfc08_4002;
const VECTOR: u8 = 206;
/// The capture's words before its two banks: active, base, mask, random, lease.
const BANKS: u32 = CAPTURE + 20;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Assemble the shim and link it at [`SHIM`] against the sample function.
fn shim(env: &Env, sample: u32, dir: &Path) -> Vec<u8> {
    let source = root().join("services/sampler/tests/shim/handler.s");
    let (object, elf, bin) = (
        dir.join("shim.o"),
        dir.join("shim.elf"),
        dir.join("shim.bin"),
    );
    let run = |tool: &str, args: &[String]| {
        let status = Command::new(env.m68k(tool).expect("the ColdFire binutils"))
            .args(args)
            .status()
            .unwrap();
        assert!(status.success(), "{tool}");
    };
    let path = |p: &Path| p.to_string_lossy().into_owned();
    run(
        "as",
        &[
            "-mcpu=54418".into(),
            "-o".into(),
            path(&object),
            path(&source),
        ],
    );
    run(
        "ld",
        &[
            format!("-Ttext={SHIM:#x}"),
            format!("--defsym=dk_sampler_sample={sample:#x}"),
            "--entry=dk_sampler_interrupt".into(),
            "-o".into(),
            path(&elf),
            path(&object),
        ],
    );
    run(
        "objcopy",
        &[
            "-O".into(),
            "binary".into(),
            "-j".into(),
            ".text".into(),
            path(&elf),
            path(&bin),
        ],
    );
    std::fs::read(bin).unwrap()
}

/// RAM regions and the two PIT registers; any other address is a bus error.
struct Memory {
    regions: Vec<(u32, Vec<u8>)>,
    pit: Vec<(u32, u32)>,
}

impl Memory {
    fn at(&mut self, at: u32, len: usize) -> Result<&mut [u8], BusError> {
        self.regions
            .iter_mut()
            .find_map(|(base, data)| {
                let offset = at.checked_sub(*base)? as usize;
                data.get_mut(offset..offset.checked_add(len)?)
            })
            .ok_or(BusError {
                addr: at,
                write: false,
            })
    }
    fn get(&mut self, at: u32, len: usize) -> Result<u32, BusError> {
        Ok(self
            .at(at, len)?
            .iter()
            .fold(0, |v, &b| (v << 8) | u32::from(b)))
    }
    fn put(&mut self, at: u32, len: usize, value: u32) -> Result<(), BusError> {
        if at == PCSR || at == PMR {
            self.pit.push((at, value));
            return Ok(());
        }
        let bytes = value.to_be_bytes();
        self.at(at, len)?.copy_from_slice(&bytes[4 - len..]);
        Ok(())
    }
    fn word(&mut self, at: u32) -> u32 {
        self.get(at, 4).unwrap()
    }
}

impl Bus for Memory {
    fn read8(&mut self, a: u32) -> Result<u8, BusError> {
        Ok(self.get(a, 1)? as u8)
    }
    fn read16(&mut self, a: u32) -> Result<u16, BusError> {
        Ok(self.get(a, 2)? as u16)
    }
    fn read32(&mut self, a: u32) -> Result<u32, BusError> {
        self.get(a, 4)
    }
    fn write8(&mut self, a: u32, v: u8) -> Result<(), BusError> {
        self.put(a, 1, v.into())
    }
    fn write16(&mut self, a: u32, v: u16) -> Result<(), BusError> {
        self.put(a, 2, v.into())
    }
    fn write32(&mut self, a: u32, v: u32) -> Result<(), BusError> {
        self.put(a, 4, v)
    }
}

struct Run {
    instructions: u64,
    stack: u32,
}

/// One interrupt at `pc` with `sr`: run the handler to its return and check that nothing but the table changed.
fn interrupt(memory: &mut Memory, pc: u32, sr: u16) -> Run {
    let mut cpu = Cpu::new();
    cpu.ctrl.vbr = VBR;
    cpu.pc = pc;
    cpu.sr = sr;
    for i in 0..8 {
        cpu.d[i] = 0x1111_1111 * (i as u32 + 1);
        cpu.a[i] = 0x0101_0101 * (i as u32 + 1);
    }
    cpu.a[7] = STACK;
    let before = (cpu.d, cpu.a);
    assert!(
        cpu.take_interrupt(memory, VECTOR, Some(6), InterruptPolicy::Oracle)
            .unwrap()
    );
    let (start, mut lowest) = (cpu.icount, cpu.a[7]);
    while !(cpu.pc == pc && cpu.a[7] == STACK) {
        cpu.step(memory).unwrap();
        lowest = lowest.min(cpu.a[7]);
        assert_eq!(cpu.last_exception, None);
        assert!(cpu.icount - start < 1000);
    }
    assert_eq!((cpu.d, cpu.a, cpu.sr), (before.0, before.1, sr));
    Run {
        instructions: cpu.icount - start,
        stack: STACK - lowest,
    }
}

#[test]
fn the_handler_counts_the_interrupted_address_and_sets_the_next_period() {
    let root = root();
    let env = Env::new(&root);
    let crate_manifest = root.join("services/sampler/dks/Cargo.toml");
    let (built, ..) = rust::object_proto(&env, &crate_manifest, &[]).unwrap();
    // the imports of the file that no sample reaches
    let externs = built
        .proto
        .symbols
        .iter()
        .filter(|s| s.section.is_none())
        .map(|s| (s.name.clone(), 0x4730_0000))
        .collect();
    let linked = cf::link(&built.proto, CODE, &externs).unwrap();
    let symbol = |part: &str| {
        let found: Vec<_> = linked
            .symbols
            .iter()
            .filter(|(n, _)| n.as_str() == part)
            .collect();
        assert_eq!(found.len(), 1, "{part}: {found:?}");
        *found[0].1
    };
    let dir = std::env::temp_dir().join(format!("sampler-shim-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let shim = shim(&env, symbol("dk_sampler_sample"), &dir);
    std::fs::remove_dir_all(&dir).unwrap();

    let mut code = linked.image.clone();
    code.resize(code.len() + linked.bss_size as usize, 0);
    let mut memory = Memory {
        regions: vec![
            (CODE, code),
            (SHIM, shim),
            (VBR, vec![0; 0x2000]),
            (CAPTURE, vec![0; 20 + 2 * (20 + 2048 * 8)]),
            (STACK - 0x200, vec![0; 0x200]),
        ],
        pit: vec![],
    };
    memory.put(VBR + u32::from(VECTOR) * 4, 4, SHIM).unwrap();
    memory.put(INTERRUPTED, 2, 0x4e71).unwrap();
    memory
        .put(symbol("dk_sampler_capture"), 4, CAPTURE)
        .unwrap();
    let (base, mask, lease) = (1000, 63, 2);
    for (at, value) in [(4, base), (8, mask), (16, lease)] {
        memory.put(CAPTURE + at, 4, value).unwrap();
    }

    // a task: counted at its address, the next period written
    let run = interrupt(&mut memory, INTERRUPTED, 0x2000);
    assert_eq!(memory.word(BANKS), 1, "taken");
    assert_eq!(memory.word(BANKS + 8), 0, "in a handler");
    let row = (0..2048)
        .map(|i| BANKS + 20 + i * 8)
        .find(|&at| memory.word(at) != 0)
        .unwrap();
    assert_eq!((memory.word(row), memory.word(row + 4)), (INTERRUPTED, 1));
    let (register, modulus) = memory.pit[0];
    assert_eq!((memory.pit.len(), register), (1, PMR));
    assert!((base..=base + mask).contains(&modulus));
    println!(
        "sample: {} instructions, {} bytes of stack",
        run.instructions, run.stack
    );
    // 104 and 60 on 2026-12-29: room for a compiler update, none for another call or loop
    assert!(run.instructions <= 120, "{}", run.instructions);
    assert!(run.stack <= 72, "{}", run.stack);

    // an interrupted handler at the last sample of the lease: counted, then the timer stops
    memory.pit.clear();
    interrupt(&mut memory, INTERRUPTED, 0x2500);
    assert_eq!((memory.word(BANKS), memory.word(BANKS + 8)), (2, 1));
    assert_eq!(memory.pit, [(PCSR, 0)]);

    // no capture published: nothing is counted and the timer stops
    memory.pit.clear();
    memory.put(symbol("dk_sampler_capture"), 4, 0).unwrap();
    interrupt(&mut memory, INTERRUPTED, 0x2000);
    assert_eq!(memory.word(BANKS), 2);
    assert_eq!(memory.pit, [(PCSR, 0)]);
}
