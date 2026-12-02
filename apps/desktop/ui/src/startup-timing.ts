/** Where the window's start-up time goes: marks at the page head, the first line of the app's script, the resolved environment and the
 * shell's first render, and the one Log line they make. */
const MARKS = ['dk:html', 'dk:js', 'dk:env', 'dk:render'] as const;
export type StartupMark = (typeof MARKS)[number];

/** Marks `name` once (a repeat keeps the first). Never throws: timing is not worth a failed start. */
export function markStartup(name: StartupMark): void {
  try {
    if (performance.getEntriesByName(name).length === 0) performance.mark(name);
  } catch {
    // no performance timeline
  }
}

/** The marks' times in ms, by name. A mark that was not taken is absent. */
export function startupMarks(): Partial<Record<StartupMark, number>> {
  const times: Partial<Record<StartupMark, number>> = {};
  try {
    for (const name of MARKS) {
      const entry = performance.getEntriesByName(name)[0];
      if (entry) times[name] = entry.startTime;
    }
  } catch {
    // no performance timeline
  }
  return times;
}

/** `startup: html→js N ms, js→render M ms (environment K ms of it)`, or `undefined` when the marks needed are missing. */
export function startupLine(marks: Partial<Record<StartupMark, number>>): string | undefined {
  const { 'dk:html': html, 'dk:js': js, 'dk:env': env, 'dk:render': render } = marks;
  if (html === undefined || js === undefined || render === undefined) return undefined;
  const ms = (from: number, to: number) => `${Math.max(0, Math.round(to - from))} ms`;
  const environment = env === undefined ? '' : ` (environment ${ms(js, env)} of it)`;
  return `startup: html→js ${ms(html, js)}, js→render ${ms(js, render)}${environment}`;
}
