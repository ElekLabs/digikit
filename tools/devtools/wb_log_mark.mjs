// The saved log position of a command that prints the log itself (`wb log follow`, `wb log crash`): it moves over what the command showed, so
// that the next command does not report it again, and stops before the first finding the command did not show, so that the next command does.
// The findings are those of the log check (`classify`, packages/dk-session/src/log-check.ts).
import { LogCursor, classify, reportLines, runtimeEvent } from '../../packages/dk-session/src/index.ts';

const QUIET = { restarted: false, lost: 0, events: 0, findings: [] };

/**
 * What happened between the saved position and this command that reading the log from its start does not show: a restart of the runtime, or
 * events the ring lost. The new position passes over both, so the command prints these lines, in the words of the log check.
 */
export async function missedLines(source, saved, probe) {
  if (!saved) return [];
  const cursor = new LogCursor(source, probe ? { probe } : {});
  cursor.resume(saved);
  const { newBoot, lost } = await cursor.read();
  const since = { ...QUIET, restarted: newBoot, lost };
  return reportLines({ debugModule: { loaded: true }, since, during: QUIET, failing: [], notes: [], full: [] });
}

const sameEvent = (a, b) =>
  a.seq === b.seq && a.time === b.time && a.kind === b.kind && a.args.every((v, i) => v === b.args[i]);

export class LogMark {
  #saved;
  /** The sequence number the saved position reached in the boot that is being read; 0: nothing of this boot was reported yet. */
  #reported = 0;
  #blocked = false;

  /** `saved`: the position the last command kept, or undefined. */
  constructor(saved) {
    this.#saved = saved;
  }

  /**
   * The next events of one boot, in order; `shown` says whether the command printed an event. Returns the position to save, or undefined
   * to keep the saved one.
   */
  see(events, boot, shown) {
    const anchor = this.#saved?.last;
    if (anchor && events.some((e) => sameEvent(e, anchor))) this.#reported = anchor.seq;
    let moved;
    for (const e of events) {
      if (!this.#blocked && e.seq > this.#reported && !shown(e) && classify(runtimeEvent(e))) this.#blocked = true;
      if (this.#blocked) break;
      if (e.seq > this.#reported) moved = e;
    }
    return moved ? { last: moved, boot } : undefined;
  }
}
