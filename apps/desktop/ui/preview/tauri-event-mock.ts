// The native event boundary of the browser preview: no native side emits by itself. A listener registers here and a script (an interaction
// test) can send an event the way the app's host would: `window.__emit('workbench-quit-requested')`.
type Handler = (event: { payload: any }) => void;
const handlers = new Map<string, Set<Handler>>();

export async function listen<T>(event: string, handler: (event: { payload: T }) => void): Promise<() => void> {
  const set = handlers.get(event) ?? new Set<Handler>();
  handlers.set(event, set);
  set.add(handler);
  return () => set.delete(handler);
}

(window as unknown as { __emit: (event: string, payload?: unknown) => void }).__emit = (event, payload = null) => {
  for (const handler of handlers.get(event) ?? []) handler({ payload });
};
