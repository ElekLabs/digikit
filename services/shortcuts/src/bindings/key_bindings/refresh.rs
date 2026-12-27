//! `KeyBindings::refresh`: the table is read again from the core when the revision of its binding list moved.
use super::{lacks_key, Added, Binding, KeyBindings, MAX_BINDINGS};
use crate::core_lists::{key_bindings, key_source};
use dkrt_abi::binding::{ActionInfo, BindingRow, SourceKind};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::platform::DeviceProfile;
use dkrt_sdk::{logk, OK};

/// The warn level flag of a log record.
const LOG_WARN: u16 = logk::L_WARN << logk::LEVEL_SHIFT;

fn log<C: CoreApi>(core: &C, kind: u16, args: [u32; 5]) {
    // SAFETY: a plain log record of the core.
    unsafe { core.log(kind, LOG_WARN, args) };
}

impl KeyBindings {
    /// Has the core's list moved since the table was read?
    pub fn is_behind<C: CoreApi>(&self, core: &C) -> bool {
        core.bindings_revision() != self.revision
    }

    /// Read the table again when the core's revision is not the table's; `true` when it was. A list the core refuses leaves the table as it was, to be read at the next call.
    ///
    /// The rows are taken in the core's order (module load order), so the first owner of clashing keys keeps them. A row whose action is gone is no binding. A key the device lacks
    /// is logged when the binding is new to the table; a clash when it appears or its keeper changes, however long the losing binding has been in the table. The first `MAX_BINDINGS` rows are the table. The user's bindings come first in the core's order, so
    /// a module's default falls past it before them; the user's alone can be more too (the saved values of a module that comes back, or this project's beside every project's: a
    /// save is judged by the table of the moment). Each row past the table is logged, the user's as a default, and the list flags its action. Then one `action` and one search of the table for each.
    pub fn refresh<C: CoreApi>(&mut self, core: &C, profile: Option<&DeviceProfile>) -> bool {
        let revision = core.bindings_revision();
        if revision == self.revision {
            return false;
        }
        let mut rows = [BindingRow::EMPTY; MAX_BINDINGS];
        let Ok(n) = core.bindings(SourceKind::KEY.0, 0, &mut rows) else {
            return false;
        };
        let before = core::mem::take(self);
        for row in rows.iter().take(n) {
            let mut info = ActionInfo::EMPTY;
            if core.action(row.target, &mut info) != OK {
                continue;
            }
            let (hold, press) = key_source(row.source);
            let keys = self.declared(profile, hold, press);
            let owner = row.owner.id();
            let b = Binding {
                owner,
                generation: core.load_generation(owner),
                keys,
                clashed: false,
                inactive: lacks_key(profile, keys),
                scope: info.scope,
                layer: row.layer,
                target: row.target,
            };
            if self.bind(b) == Added::Inactive && before.position(&b).is_none() {
                let keys = [u32::from(keys.hold()), u32::from(keys.press().first())];
                log(
                    core,
                    logk::SHORTCUT_INACTIVE,
                    [u32::from(owner), keys[0], keys[1], 0, 0],
                );
            }
        }
        // over the whole new table, so that each clash is compared with the keeper it has now
        for index in 0..MAX_BINDINGS {
            let (Some(b), Some(keeper)) = (self.get(index), self.keeping(index)) else {
                continue;
            };
            let was = before.position(b).and_then(|i| before.keeping(i));
            if !was.is_some_and(|w| w.same_as(keeper)) {
                log(
                    core,
                    logk::SHORTCUT_CLASH,
                    [
                        u32::from(b.owner),
                        u32::from(keeper.owner),
                        u32::from(b.keys.hold()),
                        u32::from(b.keys.press().first()),
                        0,
                    ],
                );
            }
        }
        // the bindings past the table (more than the shortcuts hold, after a module came): the list marks them, the log names them
        for row in key_bindings(core, MAX_BINDINGS as u32) {
            let (hold, press) = key_source(row.source);
            log(
                core,
                logk::SHORTCUT_NO_ROOM,
                [
                    u32::from(row.owner.id()),
                    u32::from(hold),
                    u32::from(press),
                    0,
                    0,
                ],
            );
        }
        self.revision = revision;
        true
    }
}
