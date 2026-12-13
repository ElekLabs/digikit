use super::*;
use core::cell::Cell;

#[test]
fn a_hook_runs_with_the_owner_busy_in_every_context_but_the_idle_ui_task() {
    let busy = Cell::new(false);
    let hold = |f: &mut dyn FnMut()| {
        busy.set(true);
        f();
        busy.set(false);
    };
    for (ctx, expect) in [
        (HookContext::UiTask, false),
        (HookContext::InPartCall, true),
        (HookContext::Interrupt, true),
    ] {
        let seen = ctx.fire(&hold, &|| 0, &mut || busy.get());
        assert_eq!((ctx, seen.result, seen.refused), (ctx, expect, 0));
    }
}
