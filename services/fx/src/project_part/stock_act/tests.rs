use super::*;

/// The last act counts: a load, then a clear, is a build, and a build then a load is a load. Both in one pass are a load.
#[test]
fn the_last_stock_act_is_loaded_or_built() {
    let mut a = LastStockAct::new();
    assert!(!a.built(), "power-on counts as existing");
    a.note(false, 1);
    assert!(a.built());
    a.note(false, 1);
    assert!(a.built(), "a pass with no act changes nothing");
    a.note(true, 1);
    assert!(!a.built());
    a.note(true, 2);
    assert!(!a.built(), "both in one pass");
    a.note(false, 2);
    assert!(!a.built(), "the init of that pass was seen");
}
