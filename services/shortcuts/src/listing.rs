//! [`Listing`]: every action of every loaded module, in module load order, with the keys it has and what is wrong with them: what `dk_shortcuts_list` gives a module (`module_calls`).
use crate::bindings::{Binding, MAX_BINDINGS};
use crate::core_lists::{actions, key_bindings, key_source};
use crate::key_pair::KeyPair;
use crate::module_calls::{MARK_CLASH, MARK_INACTIVE, MARK_NO_ROOM};
use crate::shortcuts::Shortcuts;
use crate::subscription::KeyRoutine;
use dkrt_abi::binding::{ActionRow, BindingRow};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::platform::DeviceProfile;
use dkrt_sdk::limits::SHORTCUT_ACTIONS;

/// One listed action.
#[derive(Clone, Copy)]
pub(crate) struct Listed {
    pub(crate) action: ActionRow,
    /// The keys bound to it; `KeyPair::none()` when not `bound`.
    pub(crate) keys: KeyPair,
    pub(crate) bound: bool,
    /// The `MARK_*` the table knows: a clash, a key the device lacks, no room.
    pub(crate) marks: u8,
    /// The layer that decided the keys (`dkrt_abi::binding::layer`).
    pub(crate) layer: u8,
}

impl Listed {
    const EMPTY: Listed = Listed {
        action: ActionRow::EMPTY,
        keys: KeyPair::none(),
        bound: false,
        marks: 0,
        layer: 0,
    };

    fn of<R: KeyRoutine>(s: &Shortcuts<R>, action: ActionRow) -> Listed {
        let mut row = Listed {
            action,
            ..Listed::EMPTY
        };
        let (owner, id) = (action.owner.id(), action.target.item.0);
        if let Some((_, b)) = s.bindings().of_action(owner, id) {
            row.keys = b.keys;
            row.bound = true;
            row.marks = marks(b);
            row.layer = b.layer;
        }
        row
    }
}

fn marks(b: &Binding) -> u8 {
    (if b.clashed { MARK_CLASH } else { 0 }) | if b.inactive { MARK_INACTIVE } else { 0 }
}

/// The listed actions, at most `SHORTCUT_ACTIONS`.
pub(crate) struct Listing {
    rows: [Listed; SHORTCUT_ACTIONS],
    len: usize,
}

impl Listing {
    /// The list as the service's table has it now.
    pub(crate) fn of<C: CoreApi, R: KeyRoutine>(core: &C, s: &Shortcuts<R>) -> Listing {
        let mut listing = Listing {
            rows: [Listed::EMPTY; SHORTCUT_ACTIONS],
            len: 0,
        };
        for (slot, action) in listing.rows.iter_mut().zip(actions(core, 0)) {
            *slot = Listed::of(s, action);
            listing.len += 1;
        }
        let profile = DeviceProfile::by_id(core.device_id());
        for past in key_bindings(core, MAX_BINDINGS as u32) {
            listing.mark_past_table(s, profile.as_ref(), &past);
        }
        listing
    }

    pub(crate) fn rows(&self) -> &[Listed] {
        &self.rows[..self.len]
    }

    /// Flag the listed action a binding past the table is for, and give it its keys when the table holds none of its.
    fn mark_past_table<R: KeyRoutine>(
        &mut self,
        s: &Shortcuts<R>,
        profile: Option<&DeviceProfile>,
        past: &BindingRow,
    ) {
        let listed = self.rows[..self.len]
            .iter_mut()
            .find(|r| r.action.owner == past.owner && r.action.target.item == past.target.item);
        let Some(row) = listed else { return };
        if !row.bound {
            let (hold, press) = key_source(past.source);
            row.keys = s.bindings().declared(profile, hold, press);
            row.layer = past.layer;
        }
        row.bound = true;
        row.marks |= MARK_NO_ROOM;
    }
}
