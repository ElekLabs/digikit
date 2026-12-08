// The owner of the shortcut hints: the setting (kept in the app's preferences), the state machine of key-hints.ts and the window listeners
// that feed it. `held()` is what the overlay reads: the modifiers held while the hints show, or nothing. Made by the shell, not at module level.
import { createSignal, type Accessor } from 'solid-js';
import type { Platform } from '@digi/workbench-core/platform.ts';
import { createKeyHints, type HeldModifiers } from './key-hints';

export const KEY_HINTS_KEY = 'digikit.keyHints';

export interface KeyHintsOwner {
  /** The modifiers held while the hints show. */
  held: Accessor<HeldModifiers | undefined>;
  enabled: Accessor<boolean>;
  choose(on: boolean): void;
  /** Start listening; the returned function stops. */
  listen(): () => void;
}

export function createKeyHintsOwner(options: {
  platform: Platform;
  readPref(key: string): string | null;
  writePref(key: string, value: string | null): void;
  delayMs?: number;
}): KeyHintsOwner {
  const [held, setHeld] = createSignal<HeldModifiers | undefined>();
  const [enabled, setEnabled] = createSignal(options.readPref(KEY_HINTS_KEY) !== 'off');
  const machine = createKeyHints({
    platform: options.platform,
    enabled,
    onChange: setHeld,
    delayMs: options.delayMs,
  });
  return {
    held,
    enabled,
    choose(on) {
      setEnabled(on);
      options.writePref(KEY_HINTS_KEY, on ? null : 'off');
      if (!on) machine.cancel();
    },
    listen() {
      const down = (e: KeyboardEvent) => machine.keydown(e);
      const up = (e: KeyboardEvent) => machine.keyup(e);
      const cancel = () => machine.cancel();
      const focus = () => machine.focus();
      const hidden = () => document.visibilityState !== 'visible' && machine.cancel();
      // capture: a handler that stops the event must not keep the hints on screen
      window.addEventListener('keydown', down, true);
      window.addEventListener('keyup', up, true);
      window.addEventListener('mousedown', cancel, true);
      window.addEventListener('blur', cancel);
      window.addEventListener('focus', focus);
      document.addEventListener('visibilitychange', hidden);
      return () => {
        window.removeEventListener('keydown', down, true);
        window.removeEventListener('keyup', up, true);
        window.removeEventListener('mousedown', cancel, true);
        window.removeEventListener('blur', cancel);
        window.removeEventListener('focus', focus);
        document.removeEventListener('visibilitychange', hidden);
        machine.cancel();
      };
    },
  };
}
