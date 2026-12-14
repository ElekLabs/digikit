use super::*;
use dkrt_abi::profiles;

#[test]
fn setup_takes_stock_and_run_time_machine_types_and_stock_filter_types() {
    for p in profiles::ALL {
        let first_dyn = p.dyn_type_first;
        assert!(setup_args_ok(&p, 1, 0, 0));
        assert!(setup_args_ok(&p, 1, p.tracks - 1, p.stock_machine_types - 1), "the last stock type");
        assert!(!setup_args_ok(&p, 1, 0, p.stock_machine_types), "the first row after the stock types is built-in or a gap");
        assert!(!setup_args_ok(&p, 1, 0, first_dyn - 1), "a gap row below the run-time range");
        assert!(setup_args_ok(&p, 1, 0, first_dyn), "the first run-time type: whether a module has it is the host's check");
        assert!(setup_args_ok(&p, 1, 0, first_dyn + p.dyn_types - 1), "the last run-time type");
        assert!(!setup_args_ok(&p, 1, 0, first_dyn + p.dyn_types), "past the run-time range");
        assert!(setup_args_ok(&p, 2, 1, 5));
        assert!(!setup_args_ok(&p, 2, 1, 6), "a filter type above the stock ones has no row");
        assert!(!setup_args_ok(&p, 1, p.tracks, 0), "the track after the last does not exist");
        assert!(!setup_args_ok(&p, 0, 0, 0) && !setup_args_ok(&p, 3, 0, 0), "op is 1 or 2");
    }
    assert_eq!((profiles::DT2.stock_machine_types, profiles::DN2.stock_machine_types), (7, 5));
}
