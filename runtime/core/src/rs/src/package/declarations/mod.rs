//! What the loaded modules declare with tables (docs/design/parameter-table.md): the system package reads and checks a module's tables once, at its load and before `init`, and a
//! service gets finished entries through `CoreApi` (`declared_machine` and its siblings, the types of `dkrt_abi::declared`), and their counts with the module's commit.
//!
//! This folder is the whole of it, behind the functions of `instance`: nothing else in the package reaches in, and it reaches for nothing of the package but the core's log and
//! task check, so that it can move into a part that loads on demand. The loader calls `admit` (after placement, before `init`: a refusal is the load's `E_FORMAT`),
//! `would_admit` (a reload's check before the old module goes), `withdraw` (the load failed or the module is gone) and `counts`; the core's calls read `entry`.
//!
//! - `declarations`: [`Declarations`](declarations::Declarations), the owner of the view of each module record.
//! - `instance`: the device's one `Declarations` and the calls the loader and the core make on it.
//! - The view itself, what it checks and the decode of an entry are `module_tables::ModuleDeclaration`, which the tests of the services use too.
//!
//! It is not the directory of actions and bindings (`bindings`): that is what the live modules offer, in load order under a revision, read at any time after a module is
//! published. A declaration is read by the services while its module loads, before it is published, and has no order and no revision.
//!
//! The declarations are the UI task's alone, as the directory is: the loader writes them there and a service reads them there.

mod declarations;
mod instance;

#[cfg(test)]
pub(crate) use instance::reset;
pub(crate) use instance::{admit, counts, entry, withdraw, would_admit};
