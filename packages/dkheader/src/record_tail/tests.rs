use super::*;

#[test]
fn the_record_starts_at_the_next_aligned_byte_behind_the_bss() {
    assert_eq!(record_tail(64, 24, 0, 2).record_at, 64);
    assert_eq!(record_tail(65, 24, 0, 2).record_at, 66);
    assert_eq!(record_tail(65, 24, 0, 4).record_at, 68);
}

#[test]
fn a_block_without_a_part_ends_with_the_record() {
    let t = record_tail(65, 24, 0, 2);
    assert_eq!((t.ui_at, t.bytes), (0, 66 + 24));
}

#[test]
fn the_part_follows_the_record_aligned() {
    let t = record_tail(65, 25, 100, 2);
    assert_eq!((t.record_at, t.ui_at, t.bytes), (66, 92, 192));
}

#[test]
fn only_the_register_calls_ask_for_the_part() {
    assert!(imports_ui(b"dk_workbench_register"));
    assert!(imports_ui(b"dk_workbench_register_queries"));
    assert!(!imports_ui(b"dk_workbench"));
    assert!(!imports_ui(b"dk_machine_page_set_turn_scale"));
}
