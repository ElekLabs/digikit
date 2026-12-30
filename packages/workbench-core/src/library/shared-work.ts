// Work in flight, shared by its key: who asks for a key that runs joins it. Each asker leaves by its own signal; the work goes on while one waits, and
// is aborted when the last has left.
import { unlessAborted } from '../unless-aborted.ts';

interface Running<T> {
  work: Promise<T>;
  stop: AbortController;
  askers: number;
}

export function createSharedWork<T>() {
  const running = new Map<string, Running<T>>();

  function begin(key: string, start: (signal: AbortSignal) => Promise<T>): Running<T> {
    const stop = new AbortController();
    const entry: Running<T> = { work: start(stop.signal), stop, askers: 0 };
    running.set(key, entry);
    const ended = () => {
      if (running.get(key) === entry) running.delete(key);
    };
    void entry.work.then(ended, ended);
    return entry;
  }

  return async function join(
    key: string,
    start: (signal: AbortSignal) => Promise<T>,
    signal?: AbortSignal,
  ): Promise<T> {
    signal?.throwIfAborted();
    const entry = running.get(key) ?? begin(key, start);
    entry.askers++;
    try {
      return await unlessAborted(entry.work, signal);
    } finally {
      // still listed with nobody waiting: the last asker left before the end
      if (--entry.askers === 0 && running.get(key) === entry) {
        running.delete(key);
        entry.stop.abort(signal?.reason);
      }
    }
  };
}
