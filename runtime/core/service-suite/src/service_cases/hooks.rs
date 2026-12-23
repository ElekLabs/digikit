//! A hook of the service runs in the context of the firmware code it replaces, which may be inside a part call of the same service: it must not enter the owner then.
use crate::service_run::ServiceRun;
use dkrt_test_support::address_map::AddressMap;
use dkrt_test_support::contract::locked;
use dkrt_test_support::hook_context::HookContext;
use dkrt_test_support::Recipe;

/// An entry of the fixture's `elsewhere` that is no `[[hook]]` of `module.toml`: a stale entry. So is a `fire` of one.
fn check_names(run: &ServiceRun) {
    let said = run
        .hooks
        .judged_elsewhere()
        .iter()
        .map(|(n, _)| *n)
        .chain(run.hooks.fired());
    for name in said {
        assert!(
            run.manifest.hooks().iter().any(|h| h == name),
            "{} ({}): the fixture's `hooks` names `{name}`, and module.toml has no such hook: remove it",
            run.f.name,
            run.device()
        );
    }
}

/// Each `[[hook]]` of the manifest that is for the device is fired inside a part call (the owner busy): the owner's guard refuses nothing, so the hook never went in. The hook
/// must be one the fixture fires: the suite counts the calls. A hook whose entry does not run on the host
/// (assembler) is written in the fixture with its reason (`elsewhere`) and is named as not judged here.
// every case has the one signature of the list, so it takes the recipe it does not need
#[allow(clippy::extra_unused_type_parameters)]
pub fn a_hook_that_fires_inside_a_call_never_enters_the_owner<R: Recipe>(run: &ServiceRun) {
    const WHAT: &str = "a hook that fires inside a call never enters the owner";
    check_names(run);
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
    // a service that publishes device addresses at its start (lfo's graph, fx's tables) asks the thread's address space for them
    let map = AddressMap::new();
    let _space = map.install();
    let (listed_hooks, judged): (Vec<&str>, Vec<&str>) = hooks
        .iter()
        .copied()
        .partition(|n| run.hooks.why_elsewhere(n).is_some());
    for name in listed_hooks {
        run.not_applicable(
            WHAT,
            &format!(
                "the hook `{name}` does not run on the host, the fixture says: {}",
                run.hooks.why_elsewhere(name).unwrap_or_default()
            ),
        );
    }
    if judged.is_empty() {
        return;
    }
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
    for name in judged {
        assert!(
            run.hooks.fires(name),
            "{} ({}): the hook `{name}` is declared in module.toml and the fixture's `hooks` does not say it: add `h.fire(\"{name}\", || ..)` that calls the entry, or, when the entry is assembler that the host cannot run, `h.elsewhere(&[\"{name}\"], reason)` with the reason and the tests that cover it",
            run.f.name,
            run.device()
        );
        let fired =
            HookContext::InPartCall.fire(&|f| (guard.hold)(f), &|| (guard.refused)(), &mut || {
                run.hooks.run(name)
            });
        assert!(
            run.hooks.calls(name) > 0 && fired.result,
            "{} ({}): the hook `{name}` was not fired",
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
