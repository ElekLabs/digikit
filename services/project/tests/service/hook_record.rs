//! The hooks' record that `dks/src/hooks.s` writes: the offsets the assembler uses are the offsets of `Pending`.
use core::mem::{offset_of, size_of};
use dkrt_svc_project::engine::Pending;

const HOOKS: &str = include_str!("../../dks/src/hooks.s");

/// The offsets from `DKRT_PROJECT_PENDING` that the routine `label` of `hooks.s` writes, in the order written.
fn written_by(label: &str) -> Vec<usize> {
    let from = HOOKS
        .find(&format!("\n{label}:"))
        .unwrap_or_else(|| panic!("no routine {label}"));
    let body = &HOOKS[from + 1..];
    let end = body.find("jmp").expect("a routine ends in a jump");
    body[..end]
        .lines()
        .filter_map(|line| line.split("DKRT_PROJECT_PENDING").nth(1))
        .map(|rest| {
            let digits = rest.strip_prefix('+').map(|d| {
                d.chars()
                    .take_while(char::is_ascii_digit)
                    .collect::<String>()
            });
            digits.map_or(0, |d| d.parse().unwrap())
        })
        .collect()
}

#[test]
fn the_offsets_the_hooks_write_are_the_fields_of_the_record() {
    assert_eq!(size_of::<Pending>(), 48);
    assert_eq!(
        written_by("project_hook_slot"),
        [
            offset_of!(Pending, slot_val),
            offset_of!(Pending, slot_flag)
        ]
    );
    assert_eq!(
        written_by("project_hook_save"),
        [
            offset_of!(Pending, save_slot),
            offset_of!(Pending, save_flag)
        ]
    );
    for routine in ["project_hook_clear_one", "project_hook_clear_many"] {
        assert_eq!(
            written_by(routine),
            [offset_of!(Pending, clear)],
            "{routine}"
        );
    }
    assert_eq!(
        written_by("project_hook_paste"),
        [offset_of!(Pending, paste)]
    );
}
