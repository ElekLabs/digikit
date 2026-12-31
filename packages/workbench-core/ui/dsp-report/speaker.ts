// The owner of what is heard when more than one player can play: one sound at a time. A player gives the call that stops
// its sound as it starts it, and the sound before it stops.

export function createSpeaker() {
  let held: { stop(): void; group: string } | undefined;

  /** Stops the sound that plays; with `group`, only one of that group. */
  function silence(group?: string) {
    if (!held || (group !== undefined && held.group !== group)) return;
    const { stop } = held;
    held = undefined;
    stop();
  }

  return {
    /** A sound starts: `stop` ends it. */
    play(stop: () => void, group = '') {
      if (held?.stop !== stop) silence();
      held = { stop, group };
    },
    silence,
  };
}

export type Speaker = ReturnType<typeof createSpeaker>;
