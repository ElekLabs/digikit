//! The EMAC verbs of <dk/fixed/q31.h> against their C forms, both compiled for the ColdFire and run on the emulated CPU over edge values. Needs the m68k toolchain,
//! so it runs in `rust-tests-integration`.
use coldfire::{Bus, BusError, Cpu};
use patchkit::build::cf::compile_source;
use patchkit::build::toolchain::{Env, run};

const PROBE: &str = r#"
#include <dk/fixed/q31.h>
int32_t probe_mul(int32_t a, int32_t b)
{
    dk_q31_mode m = dk_q31_begin();
    int32_t p = dk_q31_mul(a, b);
    dk_q31_end(m);
    return p;
}
int32_t probe_mul_c(int32_t a, int32_t b) { return dk_q31_mul_c(a, b); }
void probe_floats(uint32_t *out, const int32_t *in, uint32_t gain, uint32_t step) { dk_q31_gain_to_floats(out, in, gain, step); }
void probe_floats_c(uint32_t *out, const int32_t *in, uint32_t gain, uint32_t step) { dk_q31_gain_to_floats_c(out, in, gain, step); }
"#;

const CODE: u32 = 0x1000;
const STACK: u32 = 0x8000;
const RET: u32 = 0x9000;
const IN: u32 = 0xa000;
const OUT: u32 = 0xb000;

struct Ram(Vec<u8>);

impl Ram {
    fn at(&mut self, addr: u32, n: usize) -> Result<&mut [u8], BusError> {
        self.0
            .get_mut(addr as usize..addr as usize + n)
            .ok_or(BusError { addr, write: false })
    }
}

impl Bus for Ram {
    fn read8(&mut self, a: u32) -> Result<u8, BusError> {
        Ok(self.at(a, 1)?[0])
    }
    fn read16(&mut self, a: u32) -> Result<u16, BusError> {
        Ok(u16::from_be_bytes(self.at(a, 2)?.try_into().unwrap()))
    }
    fn read32(&mut self, a: u32) -> Result<u32, BusError> {
        Ok(u32::from_be_bytes(self.at(a, 4)?.try_into().unwrap()))
    }
    fn write8(&mut self, a: u32, v: u8) -> Result<(), BusError> {
        self.at(a, 1)?[0] = v;
        Ok(())
    }
    fn write16(&mut self, a: u32, v: u16) -> Result<(), BusError> {
        self.at(a, 2)?.copy_from_slice(&v.to_be_bytes());
        Ok(())
    }
    fn write32(&mut self, a: u32, v: u32) -> Result<(), BusError> {
        self.at(a, 4)?.copy_from_slice(&v.to_be_bytes());
        Ok(())
    }
}

/// The linked probe on a CPU whose unit is in another mode, with a full accumulator 0.
struct Probe {
    ram: Ram,
    symbols: Vec<(String, u32)>,
}

impl Probe {
    fn call(&mut self, name: &str, args: &[u32]) -> u32 {
        let entry = self.symbols.iter().find(|s| s.0 == name).unwrap().1;
        let mut cpu = Cpu::new();
        cpu.emac.macsr = 0xb0; // saturation, fractions, rounding
        cpu.emac.acc[0] = 0x1234_5678;
        cpu.a[7] = STACK;
        for (i, v) in std::iter::once(&RET).chain(args).enumerate() {
            self.ram.write32(STACK + 4 * i as u32, *v).unwrap();
        }
        cpu.pc = entry;
        for _ in 0..100_000 {
            if cpu.pc == RET {
                assert_eq!(cpu.emac.macsr & 0xf0, 0xb0, "{name} left another mode");
                if !name.ends_with("_c") {
                    assert_eq!(cpu.emac.acc[0], 0, "{name} left accumulator 0 full");
                }
                return cpu.d[0];
            }
            cpu.step(&mut self.ram).unwrap();
        }
        panic!("{name} did not return");
    }

    fn floats(&mut self, name: &str, input: &[i32; 32], gain: u32, step: u32) -> [u32; 32] {
        for (i, v) in input.iter().enumerate() {
            self.ram.write32(IN + 4 * i as u32, *v as u32).unwrap();
        }
        self.call(name, &[OUT, IN, gain, step]);
        std::array::from_fn(|i| self.ram.read32(OUT + 4 * i as u32).unwrap())
    }
}

fn build(env: &Env, root: &std::path::Path) -> Probe {
    let dir = std::env::temp_dir().join(format!("dk-q31-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (c, o, elf, bin) = (
        dir.join("probe.c"),
        dir.join("probe.o"),
        dir.join("probe.elf"),
        dir.join("probe.bin"),
    );
    std::fs::write(&c, PROBE).unwrap();
    compile_source(env, &c, &o, &[root.join("sdk/include")]).unwrap();
    let text = |p: &std::path::Path| p.display().to_string();
    let script = dir.join("probe.ld");
    std::fs::write(
        &script,
        format!("SECTIONS {{ . = {CODE:#x}; .text : {{ *(.text*) *(.rodata*) }} }}\n"),
    )
    .unwrap();
    let link = [
        "-T".into(),
        text(&script),
        "-e".into(),
        "probe_mul".into(),
        "-o".into(),
        text(&elf),
        text(&o),
    ];
    run(&env.m68k("ld").unwrap(), &link, None).unwrap();
    let copy = [
        "-O".into(),
        "binary".into(),
        "-j".into(),
        ".text".into(),
        text(&elf),
        text(&bin),
    ];
    run(&env.m68k("objcopy").unwrap(), &copy, None).unwrap();
    let symbols = run(&env.m68k("nm").unwrap(), &[text(&elf)], None)
        .unwrap()
        .stdout
        .lines()
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            let addr = u32::from_str_radix(w.next()?, 16).ok()?;
            Some((w.nth(1)?.to_string(), addr))
        })
        .collect();
    let mut ram = Ram(vec![0; 0x10000]);
    let code = std::fs::read(&bin).unwrap();
    ram.0[CODE as usize..CODE as usize + code.len()].copy_from_slice(&code);
    std::fs::remove_dir_all(&dir).unwrap();
    Probe { ram, symbols }
}

fn values() -> Vec<i32> {
    let mut v = vec![
        i32::MIN,
        i32::MIN + 1,
        i32::MAX,
        i32::MAX - 1,
        0x4000_0000,
        -0x4000_0000,
    ];
    for small in [
        0,
        1,
        2,
        3,
        127,
        128,
        255,
        256,
        32767,
        32768,
        65535,
        65536,
        0x00ff_ffff,
        0x0100_0001,
    ] {
        v.extend([small, -small]);
    }
    let mut x = 0x2545_f491u32;
    for _ in 0..40 {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        v.push(x as i32);
    }
    v
}

#[test]
fn the_emac_verbs_give_the_numbers_of_their_c_forms() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let env = Env::new(&root);
    if !env.m68k_or_skip() {
        return;
    }
    let mut probe = build(&env, &root);
    let values = values();
    for &a in &values {
        for &b in &values {
            let want = ((i64::from(a) * i64::from(b)) >> 31) as u32;
            let args = [a as u32, b as u32];
            assert_eq!(probe.call("probe_mul", &args), want, "mul {a} {b}");
            assert_eq!(probe.call("probe_mul_c", &args), want, "mul_c {a} {b}");
        }
    }
    // the gain stays in 0 .. 2^31 over the block: 31 steps must not take it below 0
    let ramps = [
        (0, 0),
        (1, 0),
        (31, 1),
        (0x678d_5000, 0),
        (0x678d_5000, 0x0357_239c),
        (0x7fff_ffff, 0),
        (0x7fff_ffff, 0x7fff_ffff / 31),
    ];
    for (gain, step) in ramps {
        for start in 0..values.len() {
            let input: [i32; 32] = std::array::from_fn(|i| values[(start + i) % values.len()]);
            assert_eq!(
                probe.floats("probe_floats", &input, gain, step),
                probe.floats("probe_floats_c", &input, gain, step),
                "floats from {start}, gain {gain:#x} step {step:#x}"
            );
        }
    }
    // anchors of the format: 2^31 (the input -1) times a gain of one quarter is -0.25; a zero magnitude is +0.0
    let out = probe.floats("probe_floats", &[i32::MIN; 32], 0x4000_0000, 0);
    assert_eq!(out[0], (-0.25f32).to_bits());
    assert_eq!(
        probe.floats("probe_floats", &[-1; 32], 0x4000_0000, 0)[0],
        0
    );
}
