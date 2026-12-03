// When the open workspace is written without a Save: a few seconds after an edit, and on a slow tick (the card changes without edits). It
// only decides when to ask: `ready` says whether now is a good time (nothing holds the emulator), `save` does the work and knows whether
// anything changed.
import { createEffect, getOwner, on, onCleanup } from 'solid-js';

/** The tick: the card may have changed without an edit. */
export const AUTOSAVE_MS = 120_000;
/** How long after the last edit the document is written. */
export const AUTOSAVE_EDIT_MS = 4000;

/**
 * Starts the timers; the returned function stops them. `edited` is read reactively: every change of it is an edit. A save that is still
 * running is not started twice; an edit that comes meanwhile makes one more save when it is done.
 */
export function createAutosave(options: {
  ready(): boolean;
  /** `why`: an edit made a few seconds ago, or the tick. */
  save(why: 'edit' | 'tick'): Promise<void>;
  edited(): unknown;
}): () => void {
  let running = false;
  let again = false;
  const run = (why: 'edit' | 'tick') => {
    if (!options.ready()) return;
    if (running) {
      again = true;
      return;
    }
    running = true;
    void options
      .save(why)
      .catch(() => {})
      .finally(() => {
        running = false;
        if (again) {
          again = false;
          run('edit');
        }
      });
  };
  const tick = setInterval(() => {
    if (!running) run('tick');
  }, AUTOSAVE_MS);
  let soon: ReturnType<typeof setTimeout> | undefined;
  if (getOwner()) {
    createEffect(
      on(
        options.edited,
        () => {
          clearTimeout(soon);
          soon = setTimeout(() => run('edit'), AUTOSAVE_EDIT_MS);
        },
        { defer: true },
      ),
    );
    onCleanup(() => clearTimeout(soon));
  }
  return () => {
    clearInterval(tick);
    clearTimeout(soon);
  };
}
