//! `UserBindings` over fake ports: a directory of two modules, a project layer and a device record that can refuse.
use super::*;
use crate::package::bindings::fixture::*;
use crate::package::bindings::testing::{FakeSettings, Store, ONE, TWO};
use dkrt_abi::binding::BindingRow;
use dkrt_abi::written_stores::WrittenStores;

/// The effective key rows: (action, hold, press, layer).
fn rows(f: &FakeSettings, user: &UserBindings) -> Vec<(TargetId, u8, u8, u8)> {
    let settings = f.settings();
    let from = f.sources(&settings);
    let mut out = [BindingRow::EMPTY; 32];
    // SAFETY: fake ports.
    let n = unsafe {
        BindingList::over(&from, user).rows(SourceKind::KEY, 0, &mut out, &mut |_, _, _| {})
    };
    out[..n]
        .iter()
        .map(|r| (r.target, r.source[1], r.source[3], r.layer))
        .collect()
}

fn rebind(
    f: &FakeSettings,
    user: &UserBindings,
    target: TargetId,
    scope: Scope,
    press: u8,
) -> Result<WrittenStores, SaveRefusal> {
    let settings = f.settings();
    // SAFETY: fake ports.
    unsafe { user.rebind(&f.sources(&settings), target, scope, [0, 16, 0, press]) }
}

fn reset(
    f: &FakeSettings,
    user: &UserBindings,
    target: TargetId,
) -> Result<WrittenStores, SaveRefusal> {
    let settings = f.settings();
    // SAFETY: fake ports.
    unsafe { user.reset(&f.sources(&settings), target) }
}

fn open() -> TargetId {
    target(ONE, "open")
}

/// The keys and layer of `open` now.
fn of_open(f: &FakeSettings, user: &UserBindings) -> Vec<(u8, u8)> {
    rows(f, user)
        .into_iter()
        .filter(|r| r.0 == open())
        .map(|r| (r.2, r.3))
        .collect()
}

#[test]
fn a_change_for_every_project_is_the_device_value_and_drops_the_projects_entry() {
    let (f, user) = (FakeSettings::new(), UserBindings::new());
    assert_eq!(
        rebind(&f, &user, open(), Scope::Project, 30),
        Ok(in_project())
    );
    assert_eq!(of_open(&f, &user), [(30, layer::PROJECT)]);
    assert_eq!(
        rebind(&f, &user, open(), Scope::Device, 31),
        Ok(on_device().and(in_project()))
    );
    assert_eq!(of_open(&f, &user), [(31, layer::ALL_PROJECTS)]);
    assert_eq!(f.value(Scope::Project), None);
    assert!(f.value(Scope::Device).is_some());
}

fn in_project() -> WrittenStores {
    WrittenStores::of(Scope::Project)
}

fn on_device() -> WrittenStores {
    WrittenStores::of(Scope::Device)
}

#[test]
fn a_change_reports_the_stores_it_wrote() {
    let (f, user) = (FakeSettings::new(), UserBindings::new());
    let none = Ok(WrittenStores::NONE);
    // with no entry of the project's, a change for every project is the device's alone, and a repeat writes nothing
    assert_eq!(
        rebind(&f, &user, open(), Scope::Device, 31),
        Ok(on_device())
    );
    assert_eq!(rebind(&f, &user, open(), Scope::Device, 31), none);
    assert_eq!(reset(&f, &user, open()), Ok(on_device()));
    // a reset over every project's writes the project's "default", once
    rebind(&f, &user, open(), Scope::Device, 31).unwrap();
    rebind(&f, &user, open(), Scope::Project, 30).unwrap();
    assert_eq!(reset(&f, &user, open()), Ok(in_project()));
    assert_eq!(reset(&f, &user, open()), none);
    // every project has 31: only the project's entry is dropped
    assert_eq!(
        rebind(&f, &user, open(), Scope::Device, 31),
        Ok(in_project())
    );
}

#[test]
fn the_revision_moves_only_when_bytes_changed() {
    let (f, user) = (FakeSettings::new(), UserBindings::new());
    rebind(&f, &user, open(), Scope::Device, 30).unwrap();
    let after = user.revision();
    assert_ne!(after, 0);
    rebind(&f, &user, open(), Scope::Device, 30).unwrap();
    assert_eq!(user.revision(), after);
    user.project_changed();
    assert_ne!(user.revision(), after);
}

#[test]
fn a_reset_drops_the_entry_of_the_scope_that_decides_and_marks_default_only_over_every_projects() {
    let (f, user) = (FakeSettings::new(), UserBindings::new());
    let module = [(22, layer::MODULE_DEFAULT)];
    // nothing of the user's: nothing is written
    assert_eq!(reset(&f, &user, open()), Ok(WrittenStores::NONE));
    assert_eq!(
        (f.value(Scope::Project), f.value(Scope::Device)),
        (None, None)
    );
    // of this project alone: the key goes
    rebind(&f, &user, open(), Scope::Project, 30).unwrap();
    reset(&f, &user, open()).unwrap();
    assert_eq!(f.value(Scope::Project), None);
    assert_eq!(of_open(&f, &user), module);
    // over every project's: this project says "default", the others keep 31
    rebind(&f, &user, open(), Scope::Device, 31).unwrap();
    let device = f.value(Scope::Device);
    rebind(&f, &user, open(), Scope::Project, 30).unwrap();
    reset(&f, &user, open()).unwrap();
    assert_eq!(of_open(&f, &user), module);
    assert_eq!(f.value(Scope::Device), device);
    f.project_is(Store::Absent);
    assert_eq!(of_open(&f, &user), [(31, layer::ALL_PROJECTS)]);
    reset(&f, &user, open()).unwrap();
    assert_eq!(of_open(&f, &user), module);
    assert_eq!(f.value(Scope::Device), Some(std::vec![1]));
}

/// Changes and resets of the same action many times over leave one entry at most: the room of a module's value is never used up by its history.
#[test]
fn a_reset_gives_the_entrys_room_back() {
    let (f, user) = (FakeSettings::new(), UserBindings::new());
    for name in ["open", "solo", "idle"].iter().cycle().take(60) {
        let action = target(ONE, name);
        rebind(&f, &user, action, Scope::Device, 30).unwrap();
        reset(&f, &user, action).unwrap();
    }
    assert_eq!(f.value(Scope::Device), Some(std::vec![1]));
}

#[test]
fn each_refusal_changes_nothing_and_says_why() {
    let gone = target(ONE, "not-there");
    for (arrange, scope, target, why) in [
        (
            &(|f: &FakeSettings| f.project_is(Store::Absent)) as &dyn Fn(&FakeSettings),
            Scope::Project,
            open(),
            SaveRefusal::NoProject,
        ),
        (
            &|f| f.project_is(Store::NoCurrent),
            Scope::Project,
            open(),
            SaveRefusal::NoProject,
        ),
        (
            &|f| f.refuse_device(E_SET_FULL),
            Scope::Device,
            open(),
            SaveRefusal::NoRoom,
        ),
        (
            &|f| f.refuse_project(E_SET_FULL),
            Scope::Project,
            open(),
            SaveRefusal::NoRoom,
        ),
        (&|_| {}, Scope::Device, gone, SaveRefusal::ModuleGone),
        (
            &|f| f.set(Scope::Device, &[2, 1]),
            Scope::Device,
            open(),
            SaveRefusal::Newer,
        ),
        (
            &|f| f.set(Scope::Project, &[2, 1]),
            Scope::Device,
            open(),
            SaveRefusal::Newer,
        ),
        (
            &|f| f.refuse_device(-1000),
            Scope::Device,
            open(),
            SaveRefusal::Store,
        ),
    ] {
        let (f, user) = (FakeSettings::new(), UserBindings::new());
        arrange(&f);
        let before = (f.value(Scope::Project), f.value(Scope::Device));
        assert_eq!(rebind(&f, &user, target, scope, 30), Err(why));
        assert_eq!((f.value(Scope::Project), f.value(Scope::Device)), before);
        assert_eq!(user.revision(), 0, "{why:?}");
    }
}

#[test]
fn a_damaged_value_reads_as_unchanged_and_is_written_over() {
    let (f, user) = (FakeSettings::new(), UserBindings::new());
    f.set(Scope::Device, &[1, 10, 0]);
    assert_eq!(of_open(&f, &user), [(22, layer::MODULE_DEFAULT)]);
    rebind(&f, &user, open(), Scope::Device, 30).unwrap();
    assert_eq!(of_open(&f, &user), [(30, layer::ALL_PROJECTS)]);
}

/// The write that can fail for room comes first, so nothing is written back: when it fails the project keeps its entry and the device its value.
#[test]
fn a_device_write_that_fails_leaves_both_scopes_as_they_were() {
    let (f, user) = (FakeSettings::new(), UserBindings::new());
    rebind(&f, &user, open(), Scope::Project, 30).unwrap();
    let before = (f.value(Scope::Project), f.value(Scope::Device));
    f.refuse_device(E_SET_FULL);
    assert_eq!(
        rebind(&f, &user, open(), Scope::Device, 32),
        Err(SaveRefusal::NoRoom)
    );
    assert_eq!((f.value(Scope::Project), f.value(Scope::Device)), before);
}

#[test]
fn a_project_entry_that_cannot_be_dropped_is_said_to_be_kept_here() {
    let (f, user) = (FakeSettings::new(), UserBindings::new());
    rebind(&f, &user, open(), Scope::Device, 31).unwrap();
    rebind(&f, &user, open(), Scope::Project, 30).unwrap();
    f.refuse_project(-1000);
    // every project has 31 already: nothing changes
    let revision = user.revision();
    assert_eq!(
        rebind(&f, &user, open(), Scope::Device, 31),
        Err(SaveRefusal::Store)
    );
    assert_eq!(user.revision(), revision);
    assert_eq!(
        rebind(&f, &user, open(), Scope::Device, 32),
        Err(SaveRefusal::NotHere)
    );
    assert_eq!(of_open(&f, &user), [(30, layer::PROJECT)]);
    assert_ne!(user.revision(), revision);
    f.project_is(Store::Absent);
    assert_eq!(of_open(&f, &user), [(32, layer::ALL_PROJECTS)]);
}

#[test]
fn a_change_that_adds_a_binding_past_what_the_shortcuts_hold_is_refused() {
    let (f, user) = (FakeSettings::full(), UserBindings::new());
    // `open` has a binding: moving it adds none. `idle` has none
    assert_eq!(
        rebind(&f, &user, open(), Scope::Device, 30),
        Ok(on_device())
    );
    assert_eq!(
        rebind(&f, &user, target(ONE, "idle"), Scope::Device, 31),
        Err(SaveRefusal::ShortcutsFull)
    );
}

/// A module that comes back brings its saved keys, so the last default is past the table: a change may not move it back in at another's cost.
#[test]
fn a_change_that_would_cost_another_binding_its_place_is_refused_whatever_the_action_was() {
    let (f, user) = (FakeSettings::crowded(), UserBindings::new());
    let mut idle = SavedBindings::new();
    idle.set(
        target(ONE, "idle").item,
        Choice::Keys(Source::new(SourceKind::KEY, [0, 16, 0, 31])),
        |_| true,
    )
    .unwrap();
    f.set(Scope::Device, idle.bytes());
    let device = f.value(Scope::Device);
    assert_eq!(
        rebind(&f, &user, target(TWO, "tail"), Scope::Device, 30),
        Err(SaveRefusal::ShortcutsFull)
    );
    assert_eq!(f.value(Scope::Device), device);
    // one that has its place keeps it
    assert_eq!(
        rebind(&f, &user, open(), Scope::Device, 30),
        Ok(on_device())
    );
}

/// The last guard of the shape rule: an action whose default keys are one key takes no key group.
#[test]
fn an_action_of_one_key_takes_no_key_group() {
    let f = FakeSettings::new();
    let user = UserBindings::new();
    let settings = f.settings();
    let group = [0, 16, 1, 1];
    // SAFETY: fake ports.
    let got = unsafe { user.rebind(&f.sources(&settings), open(), Scope::Device, group) };
    assert_eq!(got, Err(SaveRefusal::Shape));
    assert_eq!(user.revision(), 0);
}

/// A module update can change the shape of an action: what was saved before it then reads as the module's own keys, the other entries stay, and a new save replaces it.
#[test]
fn a_saved_entry_of_the_other_shape_reads_as_the_default_until_a_new_save() {
    let (f, user) = (FakeSettings::new(), UserBindings::new());
    let defaults = of_open(&f, &user);
    let solo = target(ONE, "solo");
    let mut saved = SavedBindings::new();
    // `open` takes one key and has a key group saved; `solo` has keys of its own shape
    let keys = |code| Choice::Keys(Source::new(SourceKind::KEY, code));
    saved
        .set(open().item, keys([0, 16, 1, 1]), |_| true)
        .unwrap();
    saved
        .set(solo.item, keys([0, 16, 0, 33]), |_| true)
        .unwrap();
    f.set(Scope::Device, saved.bytes());
    assert_eq!(of_open(&f, &user), defaults);
    assert!(rows(&f, &user).contains(&(solo, 16, 33, layer::ALL_PROJECTS)));
    assert_eq!(reset(&f, &user, open()), Ok(WrittenStores::NONE));

    assert_eq!(
        rebind(&f, &user, open(), Scope::Device, 31),
        Ok(on_device())
    );
    assert_eq!(of_open(&f, &user), [(31, layer::ALL_PROJECTS)]);
    assert!(rows(&f, &user).contains(&(solo, 16, 33, layer::ALL_PROJECTS)));
    assert_eq!(
        f.value(Scope::Device).map(|v| v.len()),
        Some(saved.bytes().len())
    );
}
