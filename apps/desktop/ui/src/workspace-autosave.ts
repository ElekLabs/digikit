// The periodic checkpoint of the unsaved workspace. It only decides when to ask: `ready` says whether now is a good time (nothing holds the
// emulator), `save` does the work and knows whether anything changed.
export const AUTOSAVE_MS = 120_000;

/** Starts the timer; the returned function stops it. A save that is still running is not started twice. */
export function createAutosave(options: { ready(): boolean; save(): Promise<void> }): () => void {
  let running = false;
  const timer = setInterval(() => {
    if (running || !options.ready()) return;
    running = true;
    void options
      .save()
      .catch(() => {})
      .finally(() => (running = false));
  }, AUTOSAVE_MS);
  return () => clearInterval(timer);
}
