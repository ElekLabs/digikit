// The site's adapter of "may the app close now?" (close-guard.ts): leaving the page asks while a job warns, and no longer once none does.
import { createEffect, createMemo, onCleanup } from 'solid-js';
import type { OnPageLeave } from '../host/page-leave.ts';
import type { CloseGuard } from './close-guard.ts';

/** In a reactive owner, which ends it. */
export function askWhileWarned(guard: Pick<CloseGuard, 'warning'>, onPageLeave: OnPageLeave): void {
  const warns = createMemo(() => !!guard.warning());
  createEffect(() => {
    if (warns()) onCleanup(onPageLeave({ asks: true }));
  });
}
