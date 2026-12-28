//! The module list as the project's memory: a module that could not be loaded stays in the list and comes back when there is room, and only the user takes one out of it.
use crate::module_list::{file_with_modules, written_modules};
use crate::*;
use dkrt_sdk::{E_PLAN_FIT, OK};
use dkrt_svc_project::*;

const SONG: &[u8] = b"SONG";

/// A rig where project 7 lists `modules`, all on the card as effects. Nothing is loaded yet.
fn project_of(modules: &[&str]) -> Rig {
    let mut r = Rig::new();
    r.rec(7, SONG, 0x77);
    r.rec(8, b"OTHER", 0x88);
    let list: Vec<(&[u8], u32)> = modules.iter().map(|id| (id.as_bytes(), 1)).collect();
    r.f()
        .store
        .insert(path(7, SONG), file_with_modules(7, SONG, 0x77, 1, &list));
    for id in modules {
        r.f().card("fx", id);
    }
    r
}

fn file_of(id: &str) -> Vec<u8> {
    format!("modules/fx/{}.dkm", id.replace('/', "-")).into_bytes()
}

/// A module the user has loaded, on the card.
fn user_has(r: &mut Rig, id: &str) {
    r.f().card("fx", id);
    r.f().loaded.push((id.as_bytes().to_vec(), file_of(id)));
}

/// The passes in which a job ends and the service does what follows from it.
fn run(r: &mut Rig) {
    for _ in 0..3 {
        r.pass();
    }
    r.settle();
}

/// A job that is not the restore's runs to its end.
fn job(r: &mut Rig, work: Work) {
    r.f().queue_job(work);
    run(r);
}

fn unload(r: &mut Rig, id: &str) {
    job(r, Work::Unload(id.as_bytes().to_vec()));
}

fn save(r: &mut Rig) -> Vec<String> {
    r.hook_save(7);
    r.settle();
    written_modules(r, 7, SONG)
        .into_iter()
        .map(|(id, _)| String::from_utf8(id).unwrap())
        .collect()
}

fn loaded(r: &Rig) -> Vec<String> {
    r.fr()
        .loaded
        .iter()
        .map(|(id, _)| String::from_utf8(id.clone()).unwrap())
        .collect()
}

fn asked(r: &Rig, id: &str) -> usize {
    r.fr()
        .live_loads
        .iter()
        .filter(|path| **path == file_of(id))
        .count()
}

/// Project 7 lists `a/x` and `b/y`; the load of `b/y` is refused for want of room.
fn one_refused() -> Rig {
    let mut r = project_of(&["a/x", "b/y"]);
    r.f().job_results.extend([OK, E_PLAN_FIT]);
    r.load(7);
    assert_eq!(loaded(&r), ["a/x"]);
    assert_eq!(r.f().warnings, [(ModuleWarning::NoFit, b"b/y".to_vec())]);
    r
}

#[test]
fn a_module_the_restore_could_not_load_stays_in_the_saved_list_and_is_tried_at_the_next_load() {
    let mut r = one_refused();
    // something else changes, so that the save writes
    user_has(&mut r, "c/z");
    assert_eq!(save(&mut r), ["a/x", "b/y", "c/z"]);
    r.f().loaded.clear();
    r.load(8);
    r.load(7);
    assert_eq!(loaded(&r), ["a/x", "b/y", "c/z"]);
}

#[test]
fn a_module_whose_reload_was_refused_is_remembered_also_when_the_list_did_not_have_it() {
    let mut r = project_of(&[]);
    r.load(7);
    user_has(&mut r, "a/x");
    r.f().job_results.extend([E_PLAN_FIT, E_PLAN_FIT]);
    job(&mut r, Work::Reload(b"a/x".to_vec()));
    assert!(loaded(&r).is_empty());
    // the move was told by its own service; the try that follows is silent
    assert_eq!(asked(&r, "a/x"), 1);
    assert!(r.f().warnings.is_empty());
    assert_eq!(save(&mut r), ["a/x"]);
}

#[test]
fn a_module_the_user_unloads_leaves_the_list_and_does_not_come_back() {
    let mut r = project_of(&["a/x", "b/y"]);
    r.load(7);
    unload(&mut r, "a/x");
    assert_eq!(loaded(&r), ["b/y"]);
    assert_eq!(asked(&r, "a/x"), 1, "the restore's own load at the start");
    assert_eq!(save(&mut r), ["b/y"]);
}

/// The next job can be queued in the pass in which one ends, before the service's tick sees the end.
#[test]
fn an_unload_is_seen_when_another_job_is_queued_at_once() {
    let mut r = project_of(&["a/x", "b/y"]);
    r.load(7);
    r.f().queue_job(Work::Unload(b"a/x".to_vec()));
    r.pass();
    r.f().queue_job(Work::Reload(b"b/y".to_vec()));
    run(&mut r);
    assert_eq!(save(&mut r), ["b/y"]);
}

#[test]
fn a_file_the_user_deleted_leaves_the_list_at_the_save() {
    let mut r = one_refused();
    r.f().store.remove(&file_of("b/y"));
    assert_eq!(save(&mut r), ["a/x"]);
}

#[test]
fn a_remembered_module_comes_back_when_the_user_unloads_another() {
    let mut r = one_refused();
    unload(&mut r, "a/x");
    assert_eq!(loaded(&r), ["b/y"]);
    assert_eq!(r.f().warnings.len(), 1, "no second warning");
    assert!(r.f().selection.contains(&file_of("b/y")));
}

#[test]
fn a_reload_that_ends_well_lets_the_remembered_module_in() {
    let mut r = one_refused();
    job(&mut r, Work::Reload(b"a/x".to_vec()));
    assert_eq!(loaded(&r), ["a/x", "b/y"]);
}

#[test]
fn a_reload_that_waits_for_the_stop_starts_no_new_try() {
    let mut r = one_refused();
    r.f().playing = true;
    job(&mut r, Work::Reload(b"a/x".to_vec()));
    assert_eq!(asked(&r, "b/y"), 1);
}

/// Two modules that never fit: each job of another starts one try of each, and the restore's own loads start none.
#[test]
fn modules_that_never_fit_are_tried_once_per_job_of_another_and_warned_once() {
    let mut r = project_of(&["a/x", "b/y"]);
    user_has(&mut r, "c/z");
    r.f().job_results.extend([E_PLAN_FIT; 8]);
    r.load(7);
    for _ in 0..50 {
        r.pass();
    }
    assert_eq!((asked(&r, "a/x"), asked(&r, "b/y")), (1, 1));
    r.f().job_results.clear();
    r.f().job_results.extend([OK, E_PLAN_FIT, E_PLAN_FIT]);
    job(&mut r, Work::Reload(b"c/z".to_vec()));
    for _ in 0..50 {
        r.pass();
    }
    assert_eq!((asked(&r, "a/x"), asked(&r, "b/y")), (2, 2));
    assert_eq!(r.f().warnings.len(), 2, "one warning for each, at the load");
}

#[test]
fn another_project_in_between_replaces_what_is_waited_for() {
    let mut r = one_refused();
    r.f().store.insert(
        path(8, b"OTHER"),
        file_with_modules(8, b"OTHER", 0x88, 1, &[]),
    );
    r.load(8);
    unload(&mut r, "a/x");
    assert!(loaded(&r).is_empty());
    assert_eq!(asked(&r, "b/y"), 1);
}

/// DIGIKIT > MODULES swaps two modules: the unload, then the load. The restore's try waits behind the user's next job.
#[test]
fn a_swap_of_two_modules_is_not_taken_over_by_the_restore() {
    let mut r = one_refused();
    r.f().card("fx", "c/z");
    r.f().queue_job(Work::Unload(b"a/x".to_vec()));
    r.f().changes_pending = true;
    // the menu queues its next job some passes after the end: the runtime says that a change is pending for as long
    for _ in 0..10 {
        r.pass();
    }
    assert_eq!(asked(&r, "b/y"), 1, "no try in the gap");
    r.f().changes_pending = false;
    r.f().job_results.extend([OK, E_PLAN_FIT, E_PLAN_FIT]);
    r.f().queue_job(Work::Load(file_of("c/z")));
    run(&mut r);
    assert_eq!(loaded(&r), ["c/z"]);
    assert_eq!(save(&mut r), ["b/y", "c/z"]);
}

#[test]
fn a_list_past_the_module_limit_keeps_the_loaded_ones_and_tells_what_it_left_out() {
    let mut r = one_refused();
    for i in 0..dkrt_sdk::REC_CEIL - 1 {
        user_has(&mut r, &format!("u/m{i}"));
    }
    let list = save(&mut r);
    assert_eq!(list.len(), dkrt_sdk::REC_CEIL);
    assert!(!list.contains(&"b/y".to_string()));
    assert_eq!(
        r.f().warnings.last(),
        Some(&(ModuleWarning::NotKept, b"b/y".to_vec()))
    );
}

/// Three listed modules are refused, the image has room for two of them beside the loaded one.
#[test]
fn an_image_with_no_room_leaves_out_as_few_remembered_entries_as_needed_from_the_end() {
    let mut r = project_of(&["a/x", "b/y", "c/z"]);
    r.f().job_results.extend([E_PLAN_FIT; 3]);
    r.load(7);
    // a part that keeps the whole image: only a list that does not grow is written
    assert_eq!(r.p.part_register(3, crate::record_part::callback()), OK);
    assert_eq!(r.p.part_reserve(3, 65535), OK);
    user_has(&mut r, "d/w");
    r.f().warnings.clear();
    r.hook_save(7);
    r.settle_with(&mut crate::record_part::Part::default());
    let written: Vec<_> = written_modules(&mut r, 7, SONG)
        .into_iter()
        .map(|(id, _)| String::from_utf8(id).unwrap())
        .collect();
    assert_eq!(written, ["a/x", "b/y", "d/w"]);
    assert_eq!(r.f().warnings, [(ModuleWarning::NotKept, b"c/z".to_vec())]);
}

/// An untick in MODULES of a module that is not loaded runs no job: the runtime keeps it as a removal.
fn untick(r: &mut Rig, id: &str) {
    r.f().removed.remove(&file_of(id));
}

/// A restart: a service in its start state over the same card and the runtime's removals.
fn restart(mut before: Rig) -> Rig {
    let mut r = Rig::new();
    r.f().store = std::mem::take(&mut before.f().store);
    r.f().recs = std::mem::take(&mut before.f().recs);
    r.f().removed = std::mem::take(&mut before.f().removed);
    r
}

#[test]
fn a_module_that_is_not_loaded_and_is_unticked_leaves_the_list_and_is_not_tried_again() {
    let mut r = one_refused();
    untick(&mut r, "b/y");
    job(&mut r, Work::Reload(b"a/x".to_vec()));
    assert_eq!(asked(&r, "b/y"), 1);
    assert_eq!(save(&mut r), ["a/x"]);
}

#[test]
fn a_restart_before_the_save_does_not_bring_a_removed_module_back() {
    let mut r = project_of(&["a/x", "b/y"]);
    r.load(7);
    save(&mut r);
    untick(&mut r, "b/y");
    let mut r = restart(r);
    r.load(7);
    assert_eq!(loaded(&r), ["a/x"]);
    assert_eq!(save(&mut r), ["a/x"]);
}

/// Also from safe mode, where no service hears the untick: the runtime keeps it under the project that was open before.
#[test]
fn a_removal_is_not_taken_from_another_project_that_is_open_after_the_restart() {
    let mut r = project_of(&["a/x"]);
    r.f().store.insert(
        path(8, b"OTHER"),
        file_with_modules(8, b"OTHER", 0x88, 1, &[(b"a/x", 1)]),
    );
    r.load(7);
    untick(&mut r, "a/x");
    let mut r = restart(r);
    r.f().card("fx", "a/x");
    r.load(8);
    assert_eq!(loaded(&r), ["a/x"]);
}

/// The other project has no file, so it is not named to the runtime: the load itself must give the removal up.
#[test]
fn a_load_of_another_project_gives_up_the_removals_that_were_not_saved() {
    let mut r = project_of(&["a/x"]);
    r.load(7);
    unload(&mut r, "a/x");
    r.load(8);
    r.load(7);
    assert_eq!(loaded(&r), ["a/x"]);
}

#[test]
fn every_removal_between_two_passes_counts() {
    let mut r = project_of(&["a/x", "b/y"]);
    r.f().job_results.extend([E_PLAN_FIT, E_PLAN_FIT]);
    r.load(7);
    untick(&mut r, "a/x");
    untick(&mut r, "b/y");
    user_has(&mut r, "c/z");
    assert_eq!(save(&mut r), ["c/z"]);
}

/// The teardown of an unload comes some passes before the end of its job.
#[test]
fn a_save_while_the_unload_job_still_runs_does_not_keep_the_module() {
    let mut r = project_of(&["a/x", "b/y"]);
    r.load(7);
    r.f().hold_jobs = true;
    r.f().queue_job(Work::Unload(b"a/x".to_vec()));
    r.f().loaded.retain(|(id, _)| id != b"a/x");
    r.f().removed.remove(&file_of("a/x"));
    assert_eq!(save(&mut r), ["b/y"]);
}

#[test]
fn a_pass_at_rest_names_no_project_to_the_runtime() {
    let mut r = project_of(&["a/x"]);
    r.load(7);
    let named = r.f().namings;
    for _ in 0..20 {
        r.pass();
    }
    assert_eq!(r.f().namings, named);
}
