// The saved log position of a command that prints the log itself (`wb log follow`, `wb log crash`): it moves over what the command showed, so
// that the next command does not report it again, and stops before the first finding the command did not show, so that the next command does.
// The findings are those of the log check (`classify`, packages/dk-session/src/log-check.ts).
import { classify, runtimeEvent } from '../../packages/dk-session/src/index.ts';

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
