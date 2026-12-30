//! The starts of an effect over a memory that is not all clear. The device clears the declared state at each start. It
//! does not clear the reserved memory (`.PKBSS`) at all, and data (`.VAR`, `.PKDATA`) has its loaded values only until
//! the effect first runs. So a case plays on a new load, again after off and on, and on a load over the words of an
//! earlier module, and the three outputs must be equal. `packages/sharc-rig-kit/src/any-start.ts` has the same rule.

use super::{Case, SEED as CASE_SEED, Trace, run_case};
use crate::{
    fx::FxRig,
    py_random::PyRandom,
    rule::{BLOCKS_BEFORE, START_SEED},
};

#[derive(Clone, Copy)]
pub(super) enum Start {
    OffAndOn,
    OverLeftovers,
}

impl Start {
    fn name(self) -> &'static str {
        match self {
            Self::OffAndOn => "after off and on",
            Self::OverLeftovers => "over the words of an earlier module",
        }
    }
}

/// Play the case again on `rig`, which played it, after off and on; then on a rig that `open` gives, over leftover words.
pub(super) fn play(
    case: &Case,
    rig: &mut FxRig,
    open: &dyn Fn() -> Result<FxRig, String>,
    knobs: &[[f32; 2]],
    budget: u64,
) -> Result<Vec<(Start, Trace)>, String> {
    let input = case
        .signal
        .block(case.blocks, &mut PyRandom::new(CASE_SEED));
    let block = rig.switch_off_and_on(&input)?;
    let mut off = Trace::default();
    let again = if off.judge(case.blocks, &block, budget) {
        run_case(case, rig, knobs, budget, |_| {})?
    } else {
        off
    };
    let mut other = open()?;
    other.set_blocks_before(BLOCKS_BEFORE)?;
    other.fill_reserved(START_SEED)?;
    let over = run_case(case, &mut other, knobs, budget, |_| {})?;
    Ok(vec![(Start::OffAndOn, again), (Start::OverLeftovers, over)])
}

/// Add to `first` what the later starts broke and their worst block; where the output of one differs from it, if it does.
pub(super) fn judge(first: &mut Trace, later: Vec<(Start, Trace)>) -> Option<String> {
    let mut difference = None;
    for (start, trace) in later {
        let passed = trace.passed();
        let named = |why: String| format!("{}: {why}", start.name());
        first.steady = first.steady.max(trace.steady);
        first.health_blocks = first.health_blocks.min(trace.health_blocks);
        first.master_blocks = first.master_blocks.min(trace.master_blocks);
        first.budget_blocks = first.budget_blocks.min(trace.budget_blocks);
        if passed && difference.is_none() {
            difference = differs(&first.masters, &trace.masters, start);
        }
        first.hook_failure = first.hook_failure.take().or(trace.hook_failure.map(named));
        first.master_failure = first
            .master_failure
            .take()
            .or(trace.master_failure.map(named));
        first.budget_failure = first
            .budget_failure
            .take()
            .or(trace.budget_failure.map(named));
    }
    difference
}

fn differs(first: &[[f32; 64]], later: &[[f32; 64]], start: Start) -> Option<String> {
    first.iter().zip(later).enumerate().find_map(|(block, (a, b))| {
        let sample = (0..64).find(|&i| a[i].to_bits() != b[i].to_bits())?;
        Some(format!(
            "the output depends on what the memory held: block {block} sample {sample} is {} on the first start and {} {}; the device clears only the declared state at a start (keep what must start at zero there, and do not play what an earlier start or module left in .PKBSS or data)",
            a[sample],
            b[sample],
            start.name()
        ))
    })
}
