//! The sampler of digikit/debug on the ColdFire decoder: its interrupt handler (`sampler-isr.s`) counts into a bank in RAM, and the compiled C
//! that closes the window reads what it wrote. The two agree on the layout, and the handler keeps to its instruction budget.
use coldfire::{Bus, BusError, Cpu, InterruptPolicy};
use patchkit::build::{cf, toolchain::Env};
use std::path::{Path, PathBuf};
use std::process::Command;

const CODE: u32 = 0x4700_0000;
const VBR: u32 = 0x4000_0000;
/// The interrupted code: a task, an idle loop and a handler's code.
const TASK: u32 = 0x4000_1000;
const IDLE: u32 = 0x4000_2000;
const BANK: u32 = 0x4710_0000;
const WINDOW: u32 = 0x4718_0000;
/// The bank that a window close takes into use again.
const SPARE: u32 = 0x4714_0000;
const STACK: u32 = 0x4720_0000;
const PCSR: u32 = 0xfc08_4000;
const PMR: u32 = 0xfc08_4002;
const VECTOR: u8 = 206;
/// `SampleBank`: three counters, then the slots.
const SLOTS: u32 = 12;
const CAPACITY: u32 = 2048 + 3;
const BANK_BYTES: usize = (SLOTS + CAPACITY * 8 + 4) as usize;
/// The instructions of one sample at most.
const BUDGET: u64 = 52;
/// `SAMPLE_CLOSE_STEP`, and the instructions that one step takes at most.
const STEP: u32 = 300;
const STEP_BUDGET: u64 = 36_000;

/// The handler and the close of a window as one image at [`CODE`], and the addresses of its symbols.
struct Built {
    image: Vec<u8>,
    handler: u32,
    shared: u32,
    close: u32,
}

fn build(env: &Env, dir: &Path) -> Built {
    let src = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../modules/tool/digikit/debug/src/c/sampler");
    // the close answers a struct, and reads code through a function: a wrapper gives it a plain call
    let wrapper = dir.join("wrapper.c");
    std::fs::write(
        &wrapper,
        "#include \"sample-bank.h\"\n\
         struct { void *bank; unsigned random, mask, base, left; } dk_sampler_shared;\n\
         static uint32_t word(uint32_t at) { return *(volatile uint16_t *)at; }\n\
         static SampleClose closing;\n\
         int test_window(SampleBank *spare, SampleBank *old, uint32_t *out) {\n\
         if (!closing.bank) { sample_bank_reuse(spare); sample_close_begin(&closing, old); }\n\
         int done = sample_close_step(&closing, word); SampleWindow w = closing.window;\n\
         out[0] = w.taken, out[1] = w.idle, out[2] = w.handler, out[3] = w.outside, out[4] = w.dropped, out[5] = w.rows; return done; }\n",
    )
    .unwrap();
    let mut objects = vec![];
    for source in [
        src.join("sampler-isr.s"),
        src.join("sample-bank.c"),
        wrapper,
    ] {
        let object = dir.join(source.file_name().unwrap()).with_extension("o");
        cf::compile_source(env, &source, &object, std::slice::from_ref(&src)).unwrap();
        objects.push(object);
    }
    let (elf, bin) = (dir.join("sampler.elf"), dir.join("sampler.bin"));
    let run = |tool: &str, args: &[&std::ffi::OsStr]| {
        let out = Command::new(env.m68k(tool).expect("the ColdFire binutils"))
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{tool}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    };
    let text = format!("-Ttext={CODE:#x}");
    let mut link: Vec<&std::ffi::OsStr> = vec![
        text.as_ref(),
        "--entry=dk_sampler_interrupt".as_ref(),
        "-o".as_ref(),
        elf.as_ref(),
    ];
    link.extend(objects.iter().map(|o: &PathBuf| o.as_os_str()));
    run("ld", &link);
    run(
        "objcopy",
        &["-O".as_ref(), "binary".as_ref(), elf.as_ref(), bin.as_ref()],
    );
    let symbols = run("nm", &[elf.as_ref()]);
    let symbol = |name: &str| {
        let line = symbols.lines().find(|l| l.ends_with(&format!(" {name}")));
        u32::from_str_radix(&line.expect(name)[..8], 16).unwrap()
    };
    Built {
        image: std::fs::read(&bin).unwrap(),
        handler: symbol("dk_sampler_interrupt"),
        shared: symbol("dk_sampler_shared"),
        close: symbol("test_window"),
    }
}

/// RAM regions and the PIT's modulus register; any other address is a bus error.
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
        if at == PMR || at == PCSR {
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
    let start = cpu.icount;
    while !(cpu.pc == pc && cpu.a[7] == STACK) {
        cpu.step(memory).unwrap();
        assert_eq!(cpu.last_exception, None);
        assert!(cpu.icount - start < 1000);
    }
    assert_eq!((cpu.d, cpu.a, cpu.sr), (before.0, before.1, sr));
    Run {
        instructions: cpu.icount - start,
    }
}

/// The count of each address in the table.
fn rows(memory: &mut Memory) -> Vec<(u32, u32)> {
    let mut rows: Vec<_> = (0..CAPACITY)
        .map(|i| BANK + SLOTS + i * 8)
        .map(|at| (memory.word(at), memory.word(at + 4)))
        .filter(|r| r.0 != 0)
        .collect();
    rows.sort_unstable();
    rows
}

#[test]
fn the_handler_counts_within_its_budget_and_the_close_reads_what_it_wrote() {
    let env = Env::new(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."));
    let dir = std::env::temp_dir().join(format!("sampler-handler-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let built = build(&env, &dir);
    std::fs::remove_dir_all(&dir).unwrap();

    let mut code = built.image.clone();
    code.resize(0x4000, 0);
    let mut memory = Memory {
        regions: vec![
            (CODE, code),
            (VBR, vec![0; 0x2_0000]), // and the interrupted code
            (BANK, vec![0; BANK_BYTES]),
            (SPARE, vec![0; BANK_BYTES]),
            (WINDOW, vec![0; 24]),
            (STACK - 0x200, vec![0; 0x200]),
        ],
        pit: vec![],
    };
    memory
        .put(VBR + u32::from(VECTOR) * 4, 4, built.handler)
        .unwrap();
    memory.put(IDLE, 2, 0x60fe).unwrap(); // bra.s to itself
    let (mask, base) = (63, 1000);
    for (at, value) in [(4, 0x9e37_79b9), (8, mask), (12, base), (16, 1000)] {
        memory.put(built.shared + at, 4, value).unwrap();
    }

    // no bank: the next period, which clears the flag, and nothing else
    interrupt(&mut memory, TASK, 0x2000);
    assert_eq!(rows(&mut memory), []);
    assert_eq!(memory.pit.len(), 1);
    memory.put(built.shared, 4, BANK).unwrap();

    // a task twice, an idle loop, an interrupted handler and an address outside RAM
    let outside = 0x8000_0000;
    let taken = [
        (TASK, 0x2000),
        (TASK, 0x2000),
        (IDLE, 0x2000),
        (TASK + 2, 0x2500),
        (outside, 0x2000),
    ];
    let mut periods = vec![];
    let mut most = 0;
    for (pc, sr) in taken {
        memory.pit.clear();
        most = most.max(interrupt(&mut memory, pc, sr).instructions);
        let &[(PMR, modulus)] = &memory.pit[..] else {
            panic!("one write of the period: {:?}", memory.pit);
        };
        assert!((base..=base + mask).contains(&modulus));
        periods.push(modulus);
    }
    assert!(periods.windows(2).any(|w| w[0] != w[1]), "{periods:?}");
    assert_eq!(
        rows(&mut memory),
        [(TASK, 2), (TASK + 2, 1), (IDLE, 1), (outside, 1)]
    );

    // the last sample that nobody asked for stops the timer, and no other
    memory.put(built.shared + 16, 4, 2).unwrap();
    for stopped in [false, true] {
        memory.pit.clear();
        most = most.max(interrupt(&mut memory, TASK, 0x2000).instructions);
        assert_eq!(memory.pit.contains(&(PCSR, 0)), stopped);
    }
    memory.put(built.shared + 16, 4, 1000).unwrap();

    // addresses with one home slot: the fifth finds none and is dropped; the last one taken is the longest path
    let slot = |pc: u32| ((pc ^ (pc >> 11)) >> 1) & 2047;
    let same: Vec<u32> = (0x4000_8000..)
        .step_by(2)
        .filter(|&pc| slot(pc) == slot(0x4000_8000))
        .take(5)
        .collect();
    for &pc in &same {
        most = most.max(interrupt(&mut memory, pc, 0x2500).instructions);
    }
    assert_eq!(memory.word(BANK + 8), 1, "dropped");
    println!("sample: at most {most} instructions");
    assert!(most <= BUDGET, "{most}");

    // the close of the window sorts out idle and outside, keeps the other rows and frees every other slot
    let (_, window, _) = close(&mut memory, built.close);
    // taken, idle, handler, outside, dropped, rows
    assert_eq!(window, [12, 1, 6, 1, 1, 6]);
    assert_eq!(rows(&mut memory).len(), 6);

    // what one step of a window close holds the MIDI task for, from a few rows to a full table behind a full one
    for count in [200, 500, CAPACITY] {
        for i in 0..count {
            memory
                .put(BANK + SLOTS + 8 * i, 4, VBR + 0x1_0000 + 2 * i)
                .unwrap();
            memory.put(BANK + SLOTS + 8 * i + 4, 4, 1).unwrap();
        }
        memory.put(SPARE + SLOTS + CAPACITY * 8, 4, count).unwrap();
        let mut steps = vec![];
        let window = loop {
            let (done, window, instructions) = close(&mut memory, built.close);
            steps.push(instructions);
            if done {
                break window;
            }
        };
        assert_eq!(window[5], count);
        assert_eq!(steps.len(), count.div_ceil(STEP) as usize);
        println!("window close of {count} rows: {steps:?} instructions");
        assert!(steps.iter().all(|&n| n <= STEP_BUDGET), "{steps:?}");
    }
}

/// Run one step of the window close over [`SPARE`] and [`BANK`]: whether it was the last, the window so far and the instructions it took.
fn close(memory: &mut Memory, entry: u32) -> (bool, Vec<u32>, u64) {
    let back = CODE + 0x3ff0;
    let mut cpu = Cpu::new();
    cpu.a[7] = STACK - 16;
    for (at, value) in [(16, back), (12, SPARE), (8, BANK), (4, WINDOW)] {
        memory.put(STACK - at, 4, value).unwrap();
    }
    (cpu.pc, cpu.sr) = (entry, 0x2700);
    while cpu.pc != back {
        cpu.step(memory).unwrap();
        assert_eq!(cpu.last_exception, None);
    }
    (
        cpu.d[0] != 0,
        (0..6).map(|i| memory.word(WINDOW + i * 4)).collect(),
        cpu.icount,
    )
}
