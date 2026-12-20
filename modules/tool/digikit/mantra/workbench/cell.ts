import { createSignal } from 'solid-js';

/** One reactive value: read with `get`, replaced with `set`. */
export function cell<T>(initial: T) {
  const [get, set] = createSignal<T>(initial);
  return { get, set };
}
