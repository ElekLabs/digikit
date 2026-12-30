// A full reload the dev server asks for waits until the user agrees. Vite's client awaits its `vite:beforeFullReload` listeners before it
// reloads, so a pending promise holds the reload. The client handles the server's messages one at a time: while a reload is held, later
// hot updates and reload requests wait behind it.
import { createSignal } from 'solid-js';

export function holdReload(on: (event: 'vite:beforeFullReload', listener: () => Promise<void>) => void) {
  const [held, setHeld] = createSignal(false);
  let reload!: () => void;
  const agreed = new Promise<void>((resolve) => {
    reload = resolve;
  });
  on('vite:beforeFullReload', () => {
    setHeld(true);
    return agreed;
  });
  return {
    /** A reload waits for the user. */
    held,
    /** The user agreed: every held request goes on. */
    reload,
  };
}
