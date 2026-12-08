//! The block hook `_dv_block` of core/dsp-voice, run before every measured call as the frame consumer runs it before the voice loop.

use sharc_native::vectors;
use sharc_rig::{Call, CallResult};

/// What the frame consumer holds at the hook: R4, R8 and R12 are dead there, every other register is hostile. The same set as `BLOCK_REGS` of
/// the TypeScript kit (`sharc-rig-kit/src/context.ts`) and of `tests/support/dsp_voice_rig.py`.
const BLOCK_REGS: [(&str, u32); 29] = [
    ("R0", 0x7000),
    ("R1", 0x7001),
    ("R2", 0x7002),
    ("R3", 0x7003),
    ("R5", 0x7005),
    ("R6", 0x7006),
    ("R7", 0x7007),
    ("R9", 0x7009),
    ("R10", 0x700a),
    ("R11", 0x700b),
    ("R13", 0x700d),
    ("R14", 0x700e),
    ("R15", 0x700f),
    ("I0", 0x2000_0010),
    ("I1", 0x2000_0020),
    ("I2", 0x2000_0030),
    ("I3", 0x2000_0040),
    ("I4", 0x2000_0050),
    ("I5", 0x2000_0060),
    ("L4", 0x30),
    ("M1", 11),
    ("M2", 12),
    ("M3", 13),
    ("M5", 0),
    ("M6", 1),
    ("M7", u32::MAX),
    ("M8", 5),
    ("MODE1", 0x0101_1800),
    ("ASTATX", 0x5a5a_5a5a),
];

/// The flags the hook may change: it compares and shifts, and the flags are dead at the site (the arithmetic, multiplier and shifter conditions,
/// bits 0-13, and the compare accumulator, bits 24-31). The rest of ASTAT (the bit test flag and the flag pins) is kept, as is MODE1.
const ASTAT_DEAD: u32 = 0xff00_3fff;

pub(super) struct BlockHook {
    given: Vec<(usize, u32)>,
    kept: Vec<(String, usize, u32)>,
}

impl BlockHook {
    pub(super) fn new() -> Result<Self, String> {
        let code = |name: &str| {
            (0..128)
                .find(|&code| vectors::ureg_name(code) == name)
                .ok_or_else(|| format!("unknown block hook register {name}"))
        };
        Ok(Self {
            given: BLOCK_REGS
                .iter()
                .map(|&(name, value)| Ok((code(name)?, value)))
                .collect::<Result<_, String>>()?,
            kept: [("ASTATX", !ASTAT_DEAD), ("MODE1", u32::MAX)]
                .into_iter()
                .map(|(name, mask)| Ok((name.to_string(), code(name)?, mask)))
                .collect::<Result<_, String>>()?,
        })
    }

    /// The call of the hook; its result goes to `check`.
    pub(super) fn call(&self, pc: u32, max_steps: u64) -> Call {
        Call {
            pc,
            regs: self.given.clone(),
            max_steps,
            reads: Vec::new(),
            read_regs: self.kept.iter().map(|(n, c, _)| (n.clone(), *c)).collect(),
            profile: false,
            loads: false,
            stock_reads: Vec::new(),
            breaks: None,
            resume: false,
            specials: Vec::new(),
            read_specials: Vec::new(),
        }
    }

    /// The hook leaves ASTAT (but its dead flags), MODE1 and the depths of the PC, loop, status and call stacks as it found them.
    pub(super) fn check(&self, result: &CallResult) -> Result<(), String> {
        for (name, code, mask) in &self.kept {
            let given = self
                .given
                .iter()
                .find(|(c, _)| c == code)
                .map(|(_, v)| *v)
                .unwrap_or(0);
            let got = result
                .regs
                .iter()
                .find(|(n, _)| n == name)
                .and_then(|(_, v)| *v)
                .ok_or_else(|| format!("the rig did not report {name}"))?;
            if (got ^ given) & mask != 0 {
                return Err(format!(
                    "block hook changed {name}: {given:#x} -> {got:#x} (checked bits {mask:#x})"
                ));
            }
        }
        let (before, after) = result.stacks;
        if before != after {
            return Err(format!(
                "block hook changed the stack depths [pc, loop, status, call]: {before:?} -> {after:?}"
            ));
        }
        Ok(())
    }
}
