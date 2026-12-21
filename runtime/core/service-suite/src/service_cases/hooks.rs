//! A hook of the service runs in the context of the firmware code it replaces, which may be inside a part call of the same service: it must not enter the owner then.
use crate::service_run::ServiceRun;
use dkrt_test_support::contract::locked;
use dkrt_test_support::hook_context::HookContext;
use dkrt_test_support::Recipe;

/// Each `[[hook]]` of the manifest is fired inside a part call (the owner busy): the owner's guard refuses nothing, so the hook never went in.
// every case has the one signature of the list, so it takes the recipe it does not need
#[allow(clippy::extra_unused_type_parameters)]
pub fn a_hook_that_fires_inside_a_call_never_enters_the_owner<R: Recipe>(run: &ServiceRun) {
    let hooks = run.manifest.hooks();
    if hooks.is_empty() {
        run.not_applicable(
            "a hook that fires inside a call never enters the owner",
            "no [[hook]] in module.toml",
        );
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
            "{} ({}): the hook `{name}` is declared in module.toml and the fixture never fired it (its `fire_hook` answered false)",
            run.f.name,
            run.device()
        );
        assert_eq!(
            fired.refused,
            0,
            "{} ({}): the hook `{name}` entered the owner inside a part call",
            run.f.name,
            run.device()
        );
    }
}
