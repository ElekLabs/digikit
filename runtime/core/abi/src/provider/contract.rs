use super::{Consumer, ConsumerId, Declarations, Status, Step};
use crate::core_api::CoreApi;
use crate::service::SettleCtx;

/// One service: an owner object. The `service!` macro holds the one instance in a cell (`Owner<T>` of `dkrt-svc-rt`), starts it in the file's `init` and stops it in
/// `fini`; a host test constructs it directly over a fake core. Optional parts are separate traits (`provider::parts`) the service adopts by name.
///
/// This is the lifecycle part (tag 1, version 1; table `tables::LifecycleV1`). `start_in` and `stop` are not in the table: the file's own entry points run them.
pub trait Provider<C: CoreApi>: Sized {
    /// Declarations the core checks against the packed header: resources with an "init" limit, entries.
    fn declare(&self, _d: &mut Declarations) {}

    /// The file's `init`, before the declarations: make the state where it lives, in `slot` (a service with a large state writes it field by field, with no copy through the
    /// stack; a small one writes the value with `slot.write`). No consumer is attached yet. Started state must not move afterwards: self-pointers (strings, rows) made here stay
    /// valid until `stop`, so a caller never takes the value out of the slot. It must leave nothing that needs a drop when it fails.
    fn start_in(core: &C, slot: &mut core::mem::MaybeUninit<Self>) -> Result<(), Status>;

    /// A consumer came up: every provider it needs hears it once, in table order, also when the module has no records. The records of the service's kinds follow, one
    /// `Records::apply` each. A refusal is undone with `detach` for the same consumer.
    fn attach(&mut self, _core: &C, _consumer: &Consumer<'_>) -> Result<(), Status> {
        Ok(())
    }

    /// A consumer goes down (also one that was not attached, or only in part: it is idempotent). Free everything it owns here: rows, objects, routes.
    fn detach(&mut self, _core: &C, _consumer: ConsumerId) {}

    /// Whether this service and its consumers may go down now (for example not while the transport plays). `E_BUSY` is work in flight (a pointer into the
    /// service is held, a lease is out, data is being read or written): the live job asks again. A module's take-down asks `can_detach`, which is this answer
    /// unless the service says otherwise.
    fn can_stop(&self, _core: &C) -> Result<(), Status> {
        Ok(())
    }

    /// Whether this service may be taken down because no module needs it any more, asked once at the end of a live change (`can_stop` is asked too). `false` for a
    /// service that does something with no module loaded. A service file built before this question stays up.
    fn can_leave(&self, _core: &C) -> bool {
        true
    }

    /// Whether a module may be detached from this service now: a question, asked before a module's take-down of every service, and it changes nothing. The default
    /// is `can_stop`. A service answers yes while it is busy only when `detach` is safe then and is what ends the work (it cancels a load of the module).
    fn can_detach(&self, core: &C) -> Result<(), Status> {
        self.can_stop(core)
    }

    /// A module's rows are about to go: stop using what another task could reach them by. Asked of every service on every way out, whatever the others answer, right
    /// before the rows go (after `detach`) and again on each pass until the module stops. `Step::Pending`: another task is still inside them; the module's code and
    /// memory stay until `Done`, and a service that stays `Pending` past the take-down's bound leaves the module held until restart. It names no module, and
    /// repeating it is harmless.
    fn let_go(&mut self, _core: &C) -> Step {
        Step::Done
    }

    /// The file's `fini`: last call before the core restores entries and frees the package. The instance is dropped where it lives right after (it is not moved).
    fn stop(&mut self, _core: &C) {}

    /// The boot has loaded every service its selection needs and loads no module yet; `s` has the keys of each selected module. Once per boot. A service that keeps
    /// state across boots plans and saves it here.
    fn settle(&mut self, _core: &C, _s: &SettleCtx) {}

    /// A reload of a module ended, with the new version loaded or not: give back what this service kept for the module during the reload that the new version did not
    /// take over. Once per reload.
    fn reload_done(&mut self, _core: &C) {}
}
