//! What the installer does for the hooks of a batch: the one plan that the check, the layout and the install all read.
use super::SITES_MAX;
use crate::package::loader::relay::EntryId;
use crate::package::loader::tail_build::TailBuild;
use dkheader::RelayPolicy;

/// The action for one hook, with what its execution needs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Step {
    /// A plain hook: the site is patched with `jmp.l` to the service's entry and restored to stock when the owner stops.
    Patch,
    /// A relay hook at a site the pool has no entry for: claim an entry with the relocated port tail `tail` and the site's `policy`, patch the site with `jmp.l` to its thunk for the session,
    /// add the row.
    Claim {
        tail: TailBuild,
        policy: RelayPolicy,
    },
    /// A relay hook at a site whose entry is claimed (and, for a `Single` site, has no other owner): the patch is in place, only the row is added to the entry's list.
    Join(EntryId),
}

impl Step {
    /// Whether this install writes the site: a join leaves the patch that is in place.
    pub(super) fn patches_site(&self) -> bool {
        !matches!(self, Step::Join(_))
    }

    /// Whether the live bytes of the site have to be the stock bytes: a join's site is patched already, its stock bytes were checked when its entry was claimed.
    pub(super) fn needs_stock_check(&self) -> bool {
        self.patches_site()
    }
}

/// The steps of the hooks of one batch, in the order of the hooks. The plan owns how many there are: only those steps exist.
pub(super) struct Plan {
    steps: [Step; SITES_MAX],
    len: usize,
}

impl Plan {
    /// The plan of `len` hooks (at most `SITES_MAX`), each a plain patch until [`Plan::set`] says otherwise.
    pub(super) fn new(len: usize) -> Plan {
        debug_assert!(len <= SITES_MAX);
        Plan {
            steps: [Step::Patch; SITES_MAX],
            len,
        }
    }

    /// The step of hook `i`.
    pub(super) fn set(&mut self, i: usize, step: Step) {
        debug_assert!(i < self.len);
        self.steps[i] = step;
    }

    /// The steps of the hooks, one for each.
    pub(super) fn steps(&self) -> &[Step] {
        &self.steps[..self.len]
    }

    /// How many hooks are plain patches, which take a place in the table of restorable sites.
    pub(super) fn plain(&self) -> usize {
        self.steps().iter().filter(|s| **s == Step::Patch).count()
    }

    /// Whether a step goes through the relay pool.
    pub(super) fn needs_pool(&self) -> bool {
        self.steps().iter().any(|s| *s != Step::Patch)
    }
}
