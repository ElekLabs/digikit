//! What a scanned slot needs. The planners are pure: they read the scan's result and a copy of the bound project's facts, push file operations into a [`TaskRun`] and say what the
//! bound project must do ([`Effect`]); they reach neither the store nor the log. UI task only.
use super::scan::{ScanFor, ScanResult, SlotFile, SLOT_FILES_MAX};
use super::task::{SaveEnd, Task, TaskRun};
use crate::bytes_equal::bytes_equal;
use crate::current_project::{BoundView, Effect, SourceFile, WriteLive};
use crate::dkp::Ignore;
use crate::env::SlotRecord;
use crate::store_name::{self, Path};

/// A plan: the tasks are in the run; `effect` is what the bound project does before they start (`None`: nothing).
pub struct Plan {
    pub effect: Option<Effect>,
}

/// The plan for what `result` found, by what the scan was for. `None`: there is nothing to run (the firmware has no record of the slot). `run` must be `begin`ned. `stale_bridge` is the
/// bridge of the bound project (`CurrentProject::stale_bridge`): it goes when another project becomes current. (If-let chain, not a `match`: see `Task::prepare`.)
pub fn plan(
    result: &ScanResult,
    bound: &BoundView,
    stale_bridge: Option<Path>,
    run: &mut TaskRun,
) -> Option<Plan> {
    let scan_for = result.scan_for();
    if scan_for == ScanFor::Load {
        plan_load(result, stale_bridge, run)
    } else if scan_for == ScanFor::Clear {
        plan_clear(result, bound, run)
    } else if scan_for == ScanFor::Save {
        plan_save(result, bound, stale_bridge, run)
    } else {
        plan_paste(result, run)
    }
}

/// The best usable file of the slot: passes the checks and has the slot's stamp; the highest write counter wins, and on a tie the first name wins over the second (a bridge keeps the
/// counter of the file it copies, a save writes a higher one).
pub(crate) fn pick_winner(files: &[SlotFile], record: &Option<SlotRecord>) -> Option<usize> {
    let mut best: Option<usize> = None;
    let mut at = 0;
    while at < files.len() {
        if let Ok(head) = files[at].head {
            let usable = match record {
                Some(record) => head.stamp == record.stamp,
                None => false,
            };
            if usable
                && best
                    .map(|b| {
                        files[b]
                            .head
                            .map(|best_head| {
                                head.counter > best_head.counter
                                    || (head.counter == best_head.counter
                                        && store_name::is_bridge(files[b].path.as_bytes())
                                        && !store_name::is_bridge(files[at].path.as_bytes()))
                            })
                            .unwrap_or(true)
                    })
                    .unwrap_or(true)
            {
                best = Some(at);
            }
        }
        at += 1;
    }
    best
}

/// A record for a slot the firmware does not list.
const NO_RECORD: SlotRecord = SlotRecord {
    name: [0; 16],
    stamp: 0,
};

/// A slot became current: the winner's file becomes the image, the other usable files are superseded copies and a second name that is not the winner goes. A second name that wins
/// (the stock save ended, our write did not) becomes the first name, so no slot has a second name for its only file. The bridge of the project that was current goes unless it is
/// the one file its slot's record matches. Without a usable file the slot is bound empty (and a refused file is reported).
fn plan_load(result: &ScanResult, stale_bridge: Option<Path>, run: &mut TaskRun) -> Option<Plan> {
    let slot = result.slot();
    let files = result.files();
    let record = result.record();
    if let Some(path) = stale_bridge {
        run.push(Task::Delete { path });
    }
    if let (Some(win), Some(record)) = (pick_winner(files, &record), record) {
        let Ok(head) = files[win].head else {
            return None;
        };
        // the other usable files of the slot with the record's stamp are superseded copies (the file keeps the name it has: a load matches the slot and the stamp, never the name);
        // a second name that is not the winner matches nothing of the project that is current
        let mut at = 0;
        while at < files.len() {
            if at != win
                && (store_name::is_bridge(files[at].path.as_bytes())
                    || files[at]
                        .head
                        .map(|other| other.stamp == record.stamp)
                        .unwrap_or(false))
            {
                run.push(Task::Delete {
                    path: files[at].path,
                });
            }
            at += 1;
        }
        let mut home = files[win].path;
        if store_name::is_bridge(home.as_bytes()) {
            home = store_name::file_path(slot, &record.name);
            run.push(Task::Copy {
                from: files[win].path,
                to: home,
                slot: slot as u8,
                record,
                counter: head.counter,
            });
            run.push(Task::Delete {
                path: files[win].path,
            });
        }
        run.set_data_after(slot, true);
        return Some(Plan {
            effect: Some(Effect::BindFile {
                slot,
                record,
                file: SourceFile {
                    head,
                    path: files[win].path,
                },
                home,
            }),
        });
    }
    // no usable file: stock project without digikit data, or a file that is not this project's (it stays in the store, but the loader does not use it)
    // the files stay in projects/ (the loader does not use them): the slot still has a file
    let mut at = 0;
    while at < files.len() {
        if store_name::is_bridge(files[at].path.as_bytes()) {
            run.push(Task::Delete {
                path: files[at].path,
            });
        }
        at += 1;
    }
    let first = files
        .iter()
        .find(|file| !store_name::is_bridge(file.path.as_bytes()));
    run.set_data_after(slot, first.is_some());
    let ignored = first.map(|file| match file.head {
        Err(why) => why,
        Ok(_) => Ignore::Stamp,
    });
    Some(Plan {
        effect: Some(Effect::BindEmpty {
            slot,
            record: record.unwrap_or(NO_RECORD),
            ignored,
        }),
    })
}

/// A cleared slot: every usable file of it goes to the archive (the clear keeps the stamp, so the old data would come back otherwise); a cleared current project is empty.
fn plan_clear(result: &ScanResult, bound: &BoundView, run: &mut TaskRun) -> Option<Plan> {
    let slot = result.slot();
    archive_usable(result.files(), run);
    run.set_data_after(slot, refused_left(result.files()));
    let effect = if bound.slot.as_i32() == slot as i32 {
        Some(Effect::EmptyCurrent {
            slot,
            record: result.record().unwrap_or(NO_RECORD),
        })
    } else {
        None
    };
    Some(Plan { effect })
}

/// A slot pasted over: its old files with another stamp go to the archive, then the source's file is copied to it (paste copies the stamp and the name of the project, so the
/// source is the usable file of another slot with the same name part and stamp; the scan chose it).
fn plan_paste(result: &ScanResult, run: &mut TaskRun) -> Option<Plan> {
    let record = result.record()?;
    archive_usable(result.files(), run);
    run.set_data_after(
        result.slot(),
        result.paste_source().is_some() || refused_left(result.files()),
    );
    if let Some(from) = result.paste_source() {
        run.push(Task::Copy {
            from,
            to: store_name::file_path(result.slot(), &record.name),
            slot: result.slot() as u8,
            record,
            counter: 1,
        });
    }
    Some(Plan { effect: None })
}

/// The files of the slot against the image: archive what no longer belongs to the slot, write the image when it or its header changed, remove superseded copies.
fn plan_save(
    result: &ScanResult,
    bound: &BoundView,
    stale_bridge: Option<Path>,
    run: &mut TaskRun,
) -> Option<Plan> {
    let slot = result.slot();
    let files = result.files();
    let record = result.record()?;
    if bound.slot.as_i32() != slot as i32 {
        // the image goes to another slot (save-as): the project that was current there is left, and so is its bridge
        if let Some(path) = stale_bridge {
            run.push(Task::Delete { path });
        }
    }
    let bound = bound.adopted_for_save(slot);
    let target = store_name::file_path(slot, &record.name);
    let mut max_counter = bound.file.map(|file| file.head.counter).unwrap_or(0);
    let mut extra = [Path::EMPTY; SLOT_FILES_MAX];
    let mut extra_count = 0;
    let mut at_target = false;
    let mut at = 0;
    while at < files.len() {
        if let Ok(head) = files[at].head {
            // the file the bound project came from or was last written to is a superseded copy of the same project, whatever its stamp (a stock rename of the current project
            // gives it a new stamp); every other file with another stamp is a slot reused
            let own = bound
                .file
                .map(|file| bytes_equal(file.path.as_bytes(), files[at].path.as_bytes()))
                .unwrap_or(false);
            if bound.has_data && (head.stamp == record.stamp || own) {
                if head.counter > max_counter {
                    max_counter = head.counter;
                }
                if bytes_equal(files[at].path.as_bytes(), target.as_bytes()) {
                    at_target = true;
                } else {
                    extra[extra_count] = files[at].path;
                    extra_count += 1;
                }
            } else {
                // another stamp (the slot was cleared, deleted, formatted or overwritten and a new project saved), or no data left: the old file leaves the slot
                run.push(retire(files[at].path));
            }
        } else if store_name::is_bridge(files[at].path.as_bytes()) {
            // a second name that fails the checks is nobody's file
            run.push(Task::Delete {
                path: files[at].path,
            });
        }
        at += 1;
    }
    let mut bytes = 0;
    let mut counter = 0;
    if bound.has_data {
        bytes = bound.used;
        let header_same = bound.record_matches_file(slot, &record);
        if bound.dirty || !at_target || !header_same {
            counter = max_counter.wrapping_add(1);
            let mut superseded = [Path::EMPTY; 3];
            let mut superseded_count = 0;
            while superseded_count < extra_count.min(3) {
                superseded[superseded_count] = extra[superseded_count];
                superseded_count += 1;
            }
            run.push(Task::WriteLive(WriteLive {
                to: target,
                slot: slot as u8,
                record,
                counter,
                superseded,
                superseded_count: superseded_count as u8,
            }));
        } else {
            counter = max_counter;
            let mut at_extra = 0;
            while at_extra < extra_count {
                run.push(Task::Delete {
                    path: extra[at_extra],
                });
                at_extra += 1;
            }
        }
    }
    run.set_data_after(slot, bound.has_data || refused_left(files));
    run.set_save_end(SaveEnd {
        slot,
        bytes,
        counter,
        since: result.since(),
    });
    Some(Plan {
        effect: Some(Effect::AdoptForSave {
            slot,
            live_stamp: record.stamp,
        }),
    })
}

/// Does a file stay in the slot after `archive_usable`? The files that fail the checks are not archived. The data bit means that a `.dkp` file of the slot's number exists.
fn refused_left(files: &[SlotFile]) -> bool {
    files
        .iter()
        .any(|file| file.head.is_err() && !store_name::is_bridge(file.path.as_bytes()))
}

/// A file that leaves its slot: to the archive, except the second name of a slot (the bridge), which is only a copy of a file that is still there (or of one that goes to the archive
/// with it) and is removed.
fn retire(path: Path) -> Task {
    if store_name::is_bridge(path.as_bytes()) {
        Task::Delete { path }
    } else {
        Task::Archive {
            from: path,
            to: None,
        }
    }
}

/// Every usable file of the slot goes to the archive.
fn archive_usable(files: &[SlotFile], run: &mut TaskRun) {
    let mut at = 0;
    while at < files.len() {
        if files[at].head.is_ok() {
            run.push(retire(files[at].path));
        } else if store_name::is_bridge(files[at].path.as_bytes()) {
            run.push(Task::Delete {
                path: files[at].path,
            });
        }
        at += 1;
    }
}

/// The bridge of a load (docs/design/digikit-project.md section 9, "Save order"): the project was loaded from `bound.file`, which still matches the slot's record (`slot_record`), and
/// the load gave the project the live stamp in `live`, which no file carries. A copy of the file under that stamp, at the other name of the slot, matches the record as soon as
/// the stock save of the slot ends, so a power cut between that save and our write finds the saved values and not none. The copy keeps the write counter of the file: a real save
/// writes a higher one. It is read from the card: the image may hold puts since the load, which are not saved. Nothing is planned when the file is not the project's, the project has
/// changed since, or the file carries the live stamp already.
pub(crate) fn plan_bridge(
    bound: &BoundView,
    (slot_record, live): (Option<SlotRecord>, Option<SlotRecord>),
    run: &mut TaskRun,
) {
    let (Some(slot), Some(file), Some(slot_record), Some(live)) =
        (bound.slot.index(), bound.file, slot_record, live)
    else {
        return;
    };
    if file.head.slot as u32 != slot
        || file.head.stamp != slot_record.stamp
        || file.head.stamp == live.stamp
    {
        return;
    }
    let record = SlotRecord {
        name: slot_record.name,
        stamp: live.stamp,
    };
    run.push(Task::Copy {
        from: file.path,
        to: store_name::bridge_path(slot, &record.name),
        slot: slot as u8,
        record,
        counter: file.head.counter,
    });
}
