use super::*;

#[test]
fn safe_mode_adds_its_row_on_top_and_the_picks_follow() {
    let mut out = [RowText::EMPTY; ROWS];
    assert_eq!(rows("", &mut out), 5);
    assert_eq!(out[0].as_str(), "ABOUT");
    assert_eq!(out[3].as_str(), "MODULES");
    assert_eq!(out[4].as_str(), "SHORTCUTS");
    assert_eq!(action("", 0), RootAction::About);
    assert_eq!(action("", 3), RootAction::Modules);
    assert_eq!(action("", 4), RootAction::Shortcuts);
    assert_eq!(rows("KEY HELD", &mut out), 6);
    assert_eq!(out[0].as_str(), "SAFE: KEY HELD");
    assert_eq!(out[5].as_str(), "SHORTCUTS");
    assert_eq!(action("KEY HELD", 0), RootAction::Safe);
    assert_eq!(action("KEY HELD", 5), RootAction::Shortcuts);
}
