use super::*;
use crate::package::bindings::fixture::*;
use crate::package::bindings::saved_bindings::{Choice, SavedBindings};
use crate::package::bindings::source::Source;
use crate::package::bindings::testing::{FakeSettings, ONE, TWO};
use dkrt_sdk::module_owner::ModuleOwner;

const NONE: BindingRow = BindingRow::EMPTY;

fn rows(f: &FakeSettings, kind: SourceKind, from: usize, out: &mut [BindingRow]) -> usize {
    let settings = f.settings();
    let sources = f.sources(&settings);
    // SAFETY: fake ports.
    unsafe {
        BindingList::over(&sources, &UserBindings::new()).rows(kind, from, out, &mut |_, _, _| {})
    }
}

#[test]
fn the_rows_of_a_kind_come_in_load_order_with_their_owner_target_and_module_layer() {
    let f = FakeSettings::new();
    let mut out = [NONE; 8];
    assert_eq!(rows(&f, SourceKind::KEY, 0, &mut out), 2);
    assert_eq!(out[0].source, [0, 16, 0, 22]);
    assert_eq!(out[0].target, target(ONE, "open"));
    assert_eq!(
        (out[0].owner.id(), out[0].layer),
        (1, layer::MODULE_DEFAULT)
    );
    assert_eq!(out[1].source, [0, 17, 0, 23]);
    assert_eq!(rows(&f, SourceKind::CC, 0, &mut out), 2);
    assert_eq!((out[1].target, out[1].owner.id()), (target(TWO, "bake"), 2));
}

#[test]
fn from_and_a_short_buffer_page_through_the_rows() {
    let f = FakeSettings::new();
    let mut one = [NONE; 1];
    assert_eq!(rows(&f, SourceKind::CC, 0, &mut one), 1);
    assert_eq!(one[0].target, target(ONE, "solo"));
    assert_eq!(rows(&f, SourceKind::CC, 1, &mut one), 1);
    assert_eq!(one[0].target, target(TWO, "bake"));
    assert_eq!(rows(&f, SourceKind::CC, 2, &mut one), 0);
    assert_eq!(rows(&f, SourceKind::CC, 0, &mut []), 0);
}

/// The layers of one action (`open`, whose module declares key 22): the project's entry, then every project's, then the module's default. The user's rows come before every default.
#[test]
fn the_project_wins_over_every_project_which_wins_over_the_module() {
    let keys = |press| Choice::Keys(Source::new(SourceKind::KEY, [0, 16, 0, press]));
    let default = Choice::Default(SourceKind::KEY);
    let item = target(ONE, "open").item;
    for (project, device, expect) in [
        (None, None, (22, layer::MODULE_DEFAULT)),
        (None, Some(keys(31)), (31, layer::ALL_PROJECTS)),
        (Some(keys(30)), Some(keys(31)), (30, layer::PROJECT)),
        (Some(default), Some(keys(31)), (22, layer::MODULE_DEFAULT)),
        (None, Some(default), (22, layer::MODULE_DEFAULT)),
    ] {
        let f = FakeSettings::new();
        for (scope, choice) in [(Scope::Project, project), (Scope::Device, device)] {
            if let Some(choice) = choice {
                let mut saved = SavedBindings::new();
                saved.set(item, choice, |_| true).unwrap();
                f.set(scope, saved.bytes());
            }
        }
        let mut out = [NONE; 8];
        let n = rows(&f, SourceKind::KEY, 0, &mut out);
        let open: Vec<(u8, u8)> = out[..n]
            .iter()
            .filter(|r| r.target == target(ONE, "open"))
            .map(|r| (r.source[3], r.layer))
            .collect();
        assert_eq!(open, [expect], "{project:?} {device:?}");
        let first_default = out[..n]
            .iter()
            .position(|r| r.layer == layer::MODULE_DEFAULT);
        let last_user = out[..n]
            .iter()
            .rposition(|r| r.layer != layer::MODULE_DEFAULT);
        assert!(last_user.is_none_or(|u| first_default.is_none_or(|d| u < d)));
    }
}

#[test]
fn a_damaged_value_is_told_with_its_module_and_scope() {
    let f = FakeSettings::new();
    f.set(Scope::Device, &[1, 10]);
    let settings = f.settings();
    let sources = f.sources(&settings);
    let mut told = Vec::new();
    // SAFETY: fake ports.
    unsafe {
        let user = UserBindings::new();
        let list = BindingList::over(&sources, &user);
        let mut tell = |owner: ModuleOwner, scope, version| told.push((owner.id(), scope, version));
        // told once, when the list is read from its start, however few rows are asked for
        list.rows(SourceKind::KEY, 0, &mut [], &mut tell);
        list.rows(SourceKind::KEY, 1, &mut [NONE; 1], &mut tell);
    }
    assert_eq!(told, [(1, Scope::Device, 1)]);
}

#[test]
fn a_kind_nobody_declared_has_no_rows_and_a_withdrawn_module_has_none_left() {
    let mut f = FakeSettings::new();
    let mut out = [NONE; 8];
    assert_eq!(rows(&f, SourceKind::NRPN, 0, &mut out), 0);
    f.directory.withdraw(0);
    assert_eq!(rows(&f, SourceKind::KEY, 0, &mut out), 0);
    assert_eq!(rows(&f, SourceKind::CC, 0, &mut out), 1);
}
