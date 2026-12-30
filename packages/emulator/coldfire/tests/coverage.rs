//! Guest coverage rides on the decode cache: starting evicts the cached decodes of the ranges, so code that already ran records when it runs
//! again; a restart of a window (`coverage_start` again) re-arms the same way; stop drops everything; a guest reset keeps the recording.
use coldfire::{Bus, BusError, Cpu};

struct Ram(Vec<u8>);

impl Bus for Ram {
    fn read8(&mut self, a: u32) -> Result<u8, BusError> {
        self.0.get(a as usize).copied().ok_or(BusError {
            addr: a,
            write: false,
        })
    }
    fn read16(&mut self, a: u32) -> Result<u16, BusError> {
        let p = a as usize;
        let b = self.0.get(p..p + 2).ok_or(BusError {
            addr: a,
            write: false,
        })?;
        Ok(u16::from_be_bytes(b.try_into().unwrap()))
    }
    fn read32(&mut self, a: u32) -> Result<u32, BusError> {
        let p = a as usize;
        let b = self.0.get(p..p + 4).ok_or(BusError {
            addr: a,
            write: false,
        })?;
        Ok(u32::from_be_bytes(b.try_into().unwrap()))
    }
    fn write8(&mut self, a: u32, v: u8) -> Result<(), BusError> {
        *self.0.get_mut(a as usize).ok_or(BusError {
            addr: a,
            write: true,
        })? = v;
        Ok(())
    }
    fn write16(&mut self, a: u32, v: u16) -> Result<(), BusError> {
        let p = a as usize;
        self.0
            .get_mut(p..p + 2)
            .ok_or(BusError {
                addr: a,
                write: true,
            })?
            .copy_from_slice(&v.to_be_bytes());
        Ok(())
    }
    fn write32(&mut self, a: u32, v: u32) -> Result<(), BusError> {
        let p = a as usize;
        self.0
            .get_mut(p..p + 4)
            .ok_or(BusError {
                addr: a,
                write: true,
            })?
            .copy_from_slice(&v.to_be_bytes());
        Ok(())
    }
}

/// Two `moveq` at 0x3400 and 0x3402, and a bus holding the reset vectors (SP 0x8000, PC 0x3400).
fn machine() -> (Cpu, Ram) {
    let mut ram = Ram(vec![0; 0x10000]);
    ram.write32(0, 0x8000).unwrap();
    ram.write32(4, 0x3400).unwrap();
    ram.write16(0x3400, 0x7001).unwrap();
    ram.write16(0x3402, 0x7002).unwrap();
    let mut cpu = Cpu::new();
    cpu.pc = 0x3400;
    (cpu, ram)
}

fn run_two(cpu: &mut Cpu, ram: &mut Ram) {
    cpu.pc = 0x3400;
    cpu.step(ram).unwrap();
    cpu.step(ram).unwrap();
}

const RANGE: [(u32, u32); 1] = [(0x3400, 0x3500)];

#[test]
fn start_evicts_cached_decodes_so_code_that_already_ran_records() {
    let (mut cpu, mut ram) = machine();
    run_two(&mut cpu, &mut ram);
    assert!(cpu.decoded_at(0x3400));
    cpu.coverage_start(&RANGE);
    assert!(
        !cpu.decoded_at(0x3400),
        "the cached decode of the range was evicted"
    );
    run_two(&mut cpu, &mut ram);
    assert_eq!(cpu.coverage_hits(), vec![0x3400, 0x3402]);
}

#[test]
fn restarting_the_window_records_again_from_empty() {
    let (mut cpu, mut ram) = machine();
    cpu.coverage_start(&RANGE);
    run_two(&mut cpu, &mut ram);
    assert_eq!(cpu.coverage_hits().len(), 2);
    cpu.coverage_start(&RANGE);
    assert!(cpu.coverage_hits().is_empty());
    run_two(&mut cpu, &mut ram);
    assert_eq!(
        cpu.coverage_hits(),
        vec![0x3400, 0x3402],
        "the next window saw the cached code run"
    );
}

#[test]
fn stop_drops_the_hits_and_records_nothing_more() {
    let (mut cpu, mut ram) = machine();
    cpu.coverage_start(&RANGE);
    run_two(&mut cpu, &mut ram);
    cpu.coverage_stop();
    assert!(cpu.coverage_hits().is_empty());
    cpu.coverage_start(&[]);
    run_two(&mut cpu, &mut ram);
    assert!(cpu.coverage_hits().is_empty());
}

#[test]
fn a_guest_reset_keeps_the_recording_on_and_its_hits() {
    let (mut cpu, mut ram) = machine();
    cpu.coverage_start(&RANGE);
    run_two(&mut cpu, &mut ram);
    cpu.reset(&mut ram).unwrap();
    assert_eq!(cpu.pc, 0x3400);
    assert_eq!(cpu.coverage_hits(), vec![0x3400, 0x3402]);
    ram.write16(0x3404, 0x7003).unwrap();
    cpu.step(&mut ram).unwrap();
    cpu.step(&mut ram).unwrap();
    cpu.step(&mut ram).unwrap();
    assert_eq!(
        cpu.coverage_hits(),
        vec![0x3400, 0x3402, 0x3404],
        "the reset emptied the decode cache, and the code records again"
    );
}
