//! A hook of the service runs in the context of the firmware code it replaces, which may be inside a part call of the same service: it must not enter the owner then.
use crate::service_run::ServiceRun;
use dkrt_test_support::contract::locked;
use dkrt_test_support::hook_context::HookContext;
use dkrt_test_support::Recipe;

/// Each `[[hook]]` of the manifest that is for the device is fired inside a part call (the owner busy): the owner's guard refuses nothing, so the hook never went in. The hook
/// must also have run: the fixture's `hook_calls` rises over `fire_hook`, so a `fire_hook` that answers `true` and calls nothing fails.
// every case has the one signature of the list, so it takes the recipe it does not need
#[allow(clippy::extra_unused_type_parameters)]
pub fn a_hook_that_fires_inside_a_call_never_enters_the_owner<R: Recipe>(run: &ServiceRun) {
    const WHAT: &str = "a hook that fires inside a call never enters the owner";
    if run.manifest.hooks().is_empty() {
        run.not_applicable(WHAT, "no [[hook]] in module.toml");
        return;
    }
    // a hook that is declared for other devices only is not judged here
    let hooks = run.manifest.hooks_on(run.f.device);
    if hooks.is_empty() {
        run.not_applicable(
            WHAT,
            &format!(
                "no [[hook]] of module.toml is for {}: {:?}",
                run.device(),
                run.manifest.hooks()
            ),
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
        let before = (run.hook_calls)(name);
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
        assert!(
            (run.hook_calls)(name) > before,
            "{} ({}): the hook `{name}` is declared in module.toml, and `fire_hook` answered true but the service's entry did not run (`hook_calls` did not rise): `fire_hook` must call the entry, and `hook_calls` must count its calls",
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
