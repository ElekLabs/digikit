use super::*;
use super::super::bus::Format;
use super::super::site::Context;
use super::super::stage::Cpu;

const BUSES: [Bus<'static>; 2] = [
    Bus::new("lanes", Format::Q31, Layout::Lanes, 1),
    Bus::new("mix", Format::Q31, Layout::Interleaved, 2),
];
const STAGES: [Stage<'static>; 2] = [
    Stage::new("amp", Cpu::Peer, None, Some("lanes")),
    Stage::new("mixer", Cpu::Main, Some("lanes"), Some("mix")),
];

fn site(id: &'static str, stage: &'static str, serves: Route, bus: &'static str) -> Site<'static> {
    Site::new(id, stage, "anchor", serves, Context::Isr, bus, None)
}

fn build(
    buses: &[Bus<'static>],
    stages: &[Stage<'static>],
    sites: &[Site<'static>],
    slots: Slots,
) -> Result<Chain<'static>, BuildError<'static>> {
    Chain::build(32, buses, stages, sites, slots)
}

#[test]
fn a_consistent_table_builds() {
    let sites = [
        site("track", "amp", Route::Track, "lanes"),
        site("master", "mixer", Route::Master, "mix"),
    ];
    let c = build(&BUSES, &STAGES, &sites, Slots::new(2, 0)).unwrap();
    assert_eq!(c.routes(), Route::Master.bit() | Route::Track.bit());
    assert_eq!(c.site_for(Route::Track).unwrap().id(), "track");
    assert!(c.site_for(Route::Send).is_none());
}

#[test]
fn duplicate_ids_are_refused() {
    let dup = [BUSES[0], BUSES[0]];
    assert_eq!(
        build(&dup, &[], &[], Slots::new(0, 0)).unwrap_err(),
        BuildError::DuplicateId {
            kind: "bus",
            id: "lanes"
        }
    );
    let stages = [STAGES[0], STAGES[0]];
    assert_eq!(
        build(&BUSES, &stages, &[], Slots::new(0, 0)).unwrap_err(),
        BuildError::DuplicateId {
            kind: "stage",
            id: "amp"
        }
    );
    let sites = [
        site("s", "amp", Route::Track, "lanes"),
        site("s", "amp", Route::Track, "lanes"),
    ];
    assert_eq!(
        build(&BUSES, &STAGES, &sites, Slots::new(1, 0)).unwrap_err(),
        BuildError::DuplicateId {
            kind: "site",
            id: "s"
        }
    );
}

#[test]
fn a_site_on_a_missing_stage_is_refused() {
    let sites = [site("s", "nowhere", Route::Master, "mix")];
    assert_eq!(
        build(&BUSES, &STAGES, &sites, Slots::new(1, 0)).unwrap_err(),
        BuildError::UnknownStage {
            site: "s",
            stage: "nowhere"
        }
    );
}

#[test]
fn a_site_sees_a_bus_of_its_stage() {
    let sites = [site("s", "amp", Route::Master, "mix")];
    assert_eq!(
        build(&BUSES, &STAGES, &sites, Slots::new(1, 0)).unwrap_err(),
        BuildError::SiteBusNotOnStage {
            site: "s",
            bus: "mix"
        }
    );
}

#[test]
fn a_track_site_needs_a_lanes_bus() {
    let sites = [site("t", "mixer", Route::Track, "mix")];
    assert_eq!(
        build(&BUSES, &STAGES, &sites, Slots::new(1, 0)).unwrap_err(),
        BuildError::TrackSiteNotLanes { site: "t" }
    );
}

#[test]
fn send_rows_cannot_exceed_the_pool() {
    assert_eq!(
        build(&BUSES, &STAGES, &[], Slots::new(1, 2)).unwrap_err(),
        BuildError::SendExceedsTotal
    );
}

#[test]
fn a_stage_reads_only_what_an_earlier_stage_wrote() {
    let backwards = [STAGES[1], STAGES[0]];
    assert_eq!(
        build(&BUSES, &backwards, &[], Slots::new(0, 0)).unwrap_err(),
        BuildError::ReadsUnwritten {
            stage: "mixer",
            bus: "lanes"
        }
    );
    let unknown = [Stage::new("x", Cpu::Main, Some("ghost"), None)];
    assert_eq!(
        build(&BUSES, &unknown, &[], Slots::new(0, 0)).unwrap_err(),
        BuildError::UnknownBus {
            by: "x",
            bus: "ghost"
        }
    );
}
