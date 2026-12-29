use super::same_record;
use dkrt_sdk::E_BUSY;

#[test]
fn a_track_object_is_written_only_when_its_data_is_the_record_the_tick_reads() {
    assert_eq!(same_record(0x4177_6cb8, 0x4177_6cb8), Ok(()));
    assert_eq!(same_record(0x4179_4844, 0x4177_6cb8), Err(E_BUSY));
    assert_eq!(
        same_record(0, 0x4177_6cb8),
        Err(E_BUSY),
        "an object with no data"
    );
}
