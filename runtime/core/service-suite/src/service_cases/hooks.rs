//! A hook of the service runs in the context of the firmware code it replaces, which may be inside a part call of the same service: it must not enter the owner then.
use crate::service_run::ServiceRun;
use dkrt_test_support::contract::locked;
use dkrt_test_support::hook_context::HookContext;
use dkrt_test_support::Recipe;

/// The reason the fixture gives for the hook `name` not running on the host (`ServiceFixture::hooks_judged_elsewhere`).
fn listed(run: &ServiceRun, name: &str) -> Option<&'static str> {
    run.hooks_judged_elsewhere
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, why)| *why)
}

/// An entry of the fixture's list that is no `[[hook]]` of `module.toml`: a stale entry.
fn check_listing(run: &ServiceRun) {
    for (name, _) in run.hooks_judged_elsewhere {
        assert!(
            run.manifest.hooks().iter().any(|h| h == name),
            "{} ({}): the fixture lists the hook `{name}` in `hooks_judged_elsewhere`, and module.toml has no such hook: remove the entry",
            run.f.name,
            run.device()
        );
    }
}

/// Each `[[hook]]` of the manifest that is for the device is fired inside a part call (the owner busy): the owner's guard refuses nothing, so the hook never went in. The hook
/// must also have run: the fixture's `hook_calls` rises over `fire_hook`, so a `fire_hook` that answers `true` and calls nothing fails. A hook whose entry does not run on the host
/// (assembler) is written in the fixture with its reason (`hooks_judged_elsewhere`); it is then fired once to see that it still does not run, and a listed hook that runs fails.
// every case has the one signature of the list, so it takes the recipe it does not need
#[allow(clippy::extra_unused_type_parameters)]
pub fn a_hook_that_fires_inside_a_call_never_enters_the_owner<R: Recipe>(run: &ServiceRun) {
    const WHAT: &str = "a hook that fires inside a call never enters the owner";
    check_listing(run);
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
    let (listed_hooks, judged): (Vec<&str>, Vec<&str>) = hooks
        .iter()
        .copied()
        .partition(|n| listed(run, n).is_some());
    for name in listed_hooks {
        let before = (run.hook_calls)(name);
        (run.fire_hook)(name);
        assert!(
            (run.hook_calls)(name) == before,
            "{} ({}): the fixture lists the hook `{name}` in `hooks_judged_elsewhere`, and its entry runs on the host (`hook_calls` rose): remove the entry",
            run.f.name,
            run.device()
        );
        run.not_applicable(
            WHAT,
            &format!(
                "the hook `{name}` does not run on the host, the fixture says: {}",
                listed(run, name).unwrap_or_default()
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
        let before = (run.hook_calls)(name);
        let fired =
            HookContext::InPartCall.fire(&|f| (guard.hold)(f), &|| (guard.refused)(), &mut || {
                (run.fire_hook)(name)
            });
        assert!(
            (run.hook_calls)(name) > before,
            "{} ({}): the hook `{name}` is declared in module.toml and its entry did not run on the host (`fire_hook` answered {}, `hook_calls` did not rise): if the entry is assembler that the host cannot run, list it in `hooks_judged_elsewhere` of the fixture with the reason and the tests that cover it; otherwise `fire_hook` must call the entry and `hook_calls` must count its calls",
            run.f.name,
            run.device(),
            fired.result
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
