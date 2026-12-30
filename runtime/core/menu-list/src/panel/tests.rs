use super::LeftPanel;
use crate::ModuleList;

/// C passes a row index it does not check: a row past the page is empty and unticked, never a panic.
#[test]
fn a_row_past_the_page_is_empty_and_unticked() {
    let (panel, list) = (LeftPanel::new(), ModuleList::new());
    let mut out = [b'x'; 16];
    assert_eq!(panel.item(&list, panel.count(), &mut out), 0);
    assert_eq!(panel.item(&list, usize::MAX, &mut out), 0);
    assert!(!panel.checked(&list, panel.count()));
    assert!(!panel.checked(&list, usize::MAX));
    assert!(panel.item(&list, 0, &mut out) > 0);
}
