use super::*;

fn every(interval: u32) -> CfProf {
    CfProf::new(Sampling {
        interval,
        timing: false,
    })
}

#[test]
fn a_sample_stands_for_all_that_ran_since_the_last_one() {
    let mut prof = every(4);
    for pc in [10, 12, 14, 16, 18] {
        prof.tick(pc, 1);
    }
    // a fused loop that runs past an interval is one sample of its head
    prof.tick(20, 100);
    assert_eq!(prof.samples, HashMap::from([(16, 4), (20, 101)]));
}

#[test]
fn an_interval_of_one_counts_every_instruction() {
    let mut prof = every(1);
    prof.tick(10, 1);
    prof.tick(10, 1);
    assert_eq!(prof.samples, HashMap::from([(10, 2)]));
}
