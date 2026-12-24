//! `KeyBindings::refresh`: the table is read again from the core when the revision of its binding list moved. What does not fit is logged.
use super::{lacks_key, Added, Binding, KeyBindings, MAX_BINDINGS};
use crate::core_lists::{actions, key_bindings, key_source};
use dkrt_abi::binding::{ActionInfo, BindingRow, SourceKind};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::platform::DeviceProfile;
use dkrt_abi::provider::shortcuts_wire::{full, MAX_ACTIONS};
use dkrt_sdk::{logk, OK};

/// The warn level flag of a log record.
const LOG_WARN: u16 = logk::L_WARN << logk::LEVEL_SHIFT;

fn log<C: CoreApi>(core: &C, kind: u16, args: [u32; 5]) {
    // SAFETY: a plain log record of the core.
    unsafe { core.log(kind, LOG_WARN, args) };
}

impl KeyBindings {
    /// Read the table again when the core's revision is not the table's; `true` when it was. A list the core refuses leaves the table as it was, to be read at the next call.
    ///
    /// The rows are taken in the core's order (module load order), so the first owner of clashing keys keeps them. A row whose action is gone is no binding. A clash and a key the
    /// device lacks are logged when the binding is new to the table. Bindings past `MAX_BINDINGS`, and actions past what `Q_LIST` lists, are logged with their count. Work: one read
    /// of at most `MAX_BINDINGS` rows, one `action` and one search of the table for each, and past a full list the rows that are left, a few at a time.
    pub fn refresh<C: CoreApi>(&mut self, core: &C, profile: Option<&DeviceProfile>) -> bool {
        let revision = core.bindings_revision();
        if revision == self.revision {
            return false;
        }
        let mut rows = [BindingRow::EMPTY; MAX_BINDINGS];
        let Ok(n) = core.bindings(SourceKind::KEY.0, 0, &mut rows) else {
            return false;
        };
        let before = self.items;
        self.items = [Binding::free(); MAX_BINDINGS];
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
                target: row.target,
            };
            let added = self.bind(b);
            if before.iter().any(|old| old.owner != 0 && old.same_as(&b)) {
                continue;
            }
            let keys = [u32::from(keys.hold()), u32::from(keys.press().first())];
            match added {
                Added::Clashed { owner: keeper } => log(
                    core,
                    logk::SHORTCUT_CLASH,
                    [u32::from(owner), u32::from(keeper), keys[0], keys[1], 0],
                ),
                Added::Inactive => log(
                    core,
                    logk::SHORTCUT_INACTIVE,
                    [u32::from(owner), keys[0], keys[1], 0, 0],
                ),
                Added::Enabled | Added::Full => {}
            }
        }
        self.revision = revision;
        if n == MAX_BINDINGS {
            let mut left = key_bindings(core, MAX_BINDINGS as u32);
            if let Some(first) = left.next() {
                let count = 1 + left.count() as u32;
                log(
                    core,
                    logk::SHORTCUT_FULL,
                    [u32::from(first.owner.id()), full::BINDINGS, count, 0, 0],
                );
            }
        }
        let mut unlisted = actions(core, MAX_ACTIONS as u32);
        if let Some(first) = unlisted.next() {
            let count = 1 + unlisted.count() as u32;
            log(
                core,
                logk::SHORTCUT_FULL,
                [u32::from(first.owner.id()), full::ACTIONS, count, 0, 0],
            );
        }
        true
    }
}
