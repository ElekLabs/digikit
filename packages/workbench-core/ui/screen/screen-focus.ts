import { createComputed, createSignal, on, type Accessor } from 'solid-js';

export interface ScreenFocus {
  focused: Accessor<boolean>;
  enter(): void;
  exit(): void;
  toggle(): void;
}

/**
 * Whether the device screen is enlarged over the faceplate. `scope` names where the focus can hold (the device on the emulator
 * page; undefined when the page is somewhere else): when it changes, the focus ends.
 */
export function createScreenFocus(scope: Accessor<string | undefined>): ScreenFocus {
  const [focused, setFocused] = createSignal(false);
  createComputed(on(scope, () => setFocused(false)));
  const enter = () => {
    if (scope() !== undefined) setFocused(true);
  };
  const exit = () => setFocused(false);
  return { focused, enter, exit, toggle: () => (focused() ? exit() : enter()) };
}
