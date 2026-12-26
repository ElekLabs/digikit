import { createContext, createReaction, createSignal, onCleanup, useContext, type Accessor } from 'solid-js';
import type { LiveOptions, LiveQueries } from './live-queries.ts';

/** The reads of the open page. `definePage` provides it to a module page; the host provides it to its own module views. */
export const LiveContext = createContext<LiveQueries>();

export function useLiveQueries(): LiveQueries {
  const live = useContext(LiveContext);
  if (!live) throw new Error('No open page: render the page through definePage.');
  return live;
}

/** The last answer of a read; undefined before the first. */
export interface Live<T> extends Accessor<T | undefined> {
  /** True while the device does not answer: the value is the last one it gave. */
  lost: Accessor<boolean>;
  refresh(): void;
}

/**
 * Reads at once and keeps the value as the device has it, while the page is open: `const tracks = useQuery(() => mantra.getTracks({}))`.
 * When a signal or a prop the call reads changes, the value is forgotten and asked for anew.
 */
export function useQuery<T>(read: () => Promise<T>, options: LiveOptions = {}): Live<T> {
  const [value, setValue] = createSignal<T>();
  const [lost, setLost] = createSignal(false);
  const track = createReaction(() => {
    setValue(undefined);
    handle.restart();
  });
  // oxlint-disable-next-line solid/reactivity -- the read is called on a timer and tracked there (createReaction)
  const handle = useLiveQueries().add(
    () => {
      let asked!: Promise<T>;
      track(() => {
        asked = read();
      });
      return asked;
    },
    { value: (next) => setValue(() => next), lost: setLost },
    options,
  );
  onCleanup(handle.stop);
  // oxlint-disable-next-line solid/reactivity -- `refresh` is a verb of the handle and reads nothing
  return Object.assign(() => value(), { lost, refresh: handle.refresh });
}

/** `useQuery` at its own rate, for a value that moves while it is watched. */
export function useLive<T>(read: () => Promise<T>, everyMs: number, options: LiveOptions = {}): Live<T> {
  return useQuery(read, { ...options, everyMs });
}
