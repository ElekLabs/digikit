//! The shared service contract. What this service brings is in `fixture/mod.rs`.
mod fixture;
dkrt_service_suite::service_contract!(fixture::MachinesFixture);

/// The suite builds the row from the parts it finds in it, so a part that the `service!` call drops would go unnoticed there.
#[test]
fn the_file_adopts_records_dsp_tick_and_describe_and_no_query() {
    let row = dkrt_service_suite::RowParts::of(fixture::file::dk_svc_row());
    assert!(row.records() && row.dsp() && row.tick() && row.describe());
    assert!(!row.query());
}
