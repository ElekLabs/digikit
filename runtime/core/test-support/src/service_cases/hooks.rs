//! A hook of the service runs in the context of the firmware code it replaces, which may be inside a part call of the same service: it must not enter the owner then.
use crate::contract::locked;
use crate::hook_context::HookContext;
use crate::provider_driver::Recipe;
use crate::service_run::ServiceRun;

/// Each `[[hook]]` of the manifest is fired inside a part call (the owner busy): the owner's guard refuses nothing, so the hook never went in.
pub fn a_hook_that_fires_inside_a_call_never_enters_the_owner<R: Recipe>(run: &ServiceRun) {
    let hooks = run.manifest.hooks();
    if hooks.is_empty() {
        return;
    }
    let _g = locked();
    let guard = run.owner.unwrap_or_else(|| {
        panic!(
            "{}: the manifest has hooks, and the fixture gives no `owner()`",
            run.f.name
        )
    });
    struct Stop(fn());
    impl Drop for Stop {
        fn drop(&mut self) {
            (self.0)()
        }
    }
    (guard.start)();
    let _stop = Stop(guard.stop);
    for name in hooks {
        let fired =
            HookContext::InPartCall.fire(&|f| (guard.hold)(f), &|| (guard.refused)(), &mut || {
                (run.fire_hook)(name)
            });
        assert!(
            fired.result,
            "{}: the fixture cannot fire the hook `{name}`",
            run.f.name
        );
        assert_eq!(
            fired.refused, 0,
            "{}: the hook `{name}` entered the owner inside a part call",
            run.f.name
        );
    }
}
