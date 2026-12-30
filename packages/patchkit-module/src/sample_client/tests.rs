use super::*;

fn units(device: &str, track_table: bool, opens: bool) -> u32 {
    claim(crate::devdata::by_short(device), track_table, opens).map_or(0, |c| c.count)
}

#[test]
fn a_track_table_takes_one_client_where_a_dsp_plays() {
    for device in ["dt2", "dn2"] {
        assert_eq!(units(device, true, false), 1, "{device}");
        assert_eq!(
            units(device, true, true),
            1,
            "{device}: both take one, not two"
        );
    }
}

#[test]
fn an_open_without_a_table_takes_a_client_only_where_a_store_keeps_the_pools() {
    for device in ["dt2", "dn2"] {
        assert_eq!(units(device, false, true), 0, "{device}");
    }
    assert_eq!(units("st", false, true), 1);
}

#[test]
fn a_module_that_uses_no_pool_takes_none() {
    for device in ["dt2", "dn2", "st"] {
        assert_eq!(units(device, false, false), 0, "{device}");
    }
    assert_eq!(claim(None, false, true), None);
}
