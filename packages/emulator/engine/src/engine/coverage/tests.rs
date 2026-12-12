use super::*;

const RANGE: &[(u32, u32)] = &[(0x1000, 0x9000)];

fn recording() -> Recording {
    let mut r = Recording::default();
    r.start(RANGE);
    r
}

#[test]
fn replaced_runtimes_keep_their_hits_apart_by_generation() {
    let mut r = recording();
    // two runtimes that placed the same module at different bases ran code at addresses that name different functions
    r.retire(vec![0x2000, 0x2004]);
    r.retire(vec![0x5000]);
    r.retire(Vec::new());
    let dump = r.dump(vec![0x2000], false);
    assert_eq!(dump.generation, 3);
    assert_eq!(dump.hits, vec![0x2000]);
    assert_eq!(
        dump.retired,
        vec![(0, vec![0x2000, 0x2004]), (1, vec![0x5000])]
    );
}

#[test]
fn a_reset_dump_drops_the_retired_hits_and_a_plain_dump_keeps_them() {
    let mut r = recording();
    r.retire(vec![0x3000]);
    assert_eq!(r.dump(Vec::new(), false).retired.len(), 1);
    assert_eq!(r.dump(Vec::new(), true).retired.len(), 1);
    assert!(r.dump(Vec::new(), false).retired.is_empty());
}

#[test]
fn start_and_stop_drop_every_carried_hit() {
    let mut r = recording();
    r.retire(vec![0x3000]);
    r.start(RANGE);
    assert!(r.dump(Vec::new(), false).retired.is_empty());
    r.retire(vec![0x3000]);
    r.start(&[]);
    assert!(r.dump(Vec::new(), false).retired.is_empty());
}

#[test]
fn a_recording_boots_cold_unless_only_the_snapshot_is_asked() {
    let mut r = Recording::default();
    assert_eq!(r.start_for(Start::Auto), Start::Auto);
    r.start(RANGE);
    assert_eq!(r.start_for(Start::Auto), Start::Cold);
    assert_eq!(r.start_for(Start::Snapshot), Start::Snapshot);
    r.start(&[]);
    assert_eq!(r.start_for(Start::Auto), Start::Auto);
}
