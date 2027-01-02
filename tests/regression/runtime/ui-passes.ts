import type { TraceHit } from './pc-trace.ts';

/** The UI passes of a recording. All numbers are instructions, as the daemon counts them. */
export interface UiPasses {
  /** Each pass's own: without the block interrupts that ran in it. */
  instructions: number[];
  /** From the start of one pass to the start of the next. */
  gaps: number[];
  /** Each block interrupt, from its entry to its return. */
  blocks: number[];
}

/**
 * Reads the passes from hits in instruction order. The labels are `pass` and `pop` (the first and last instruction counted of a pass, on the same
 * task) and `block` and `end` (the entry and the `rte` of the DSP block handler). A nested entry is part of the outer interrupt. A recording can
 * begin inside an interrupt, whose return then has no entry, and can end inside one: a pass that the recording has no later return for is left
 * out, because the interrupts in it are not known.
 */
export function uiPasses(hits: readonly TraceHit[]): UiPasses {
  const blocks: { at: number; cost: number }[] = [];
  const entries: number[] = [];
  let traced = 0;
  for (const hit of hits) {
    if (hit.label === 'block') entries.push(hit.icount);
    else if (hit.label === 'end') {
      const at = entries.pop();
      if (entries.length > 0) continue;
      traced = hit.icount;
      if (at !== undefined) blocks.push({ at, cost: hit.icount - at });
    }
  }
  const passes = hits.flatMap((hit, i) => {
    if (hit.label !== 'pass') return [];
    const pop = hits.slice(i + 1).find((next) => next.label === 'pop' && next.task === hit.task);
    if (!pop || pop.icount > traced) return [];
    const inside = blocks.filter(({ at }) => at > hit.icount && at < pop.icount);
    return [
      {
        at: hit.icount,
        own: pop.icount - hit.icount - inside.reduce((sum, { cost }) => sum + cost, 0),
      },
    ];
  });
  return {
    instructions: passes.map((pass) => pass.own),
    gaps: passes.slice(1).map((pass, i) => pass.at - passes[i]!.at),
    blocks: blocks.map(({ cost }) => cost),
  };
}
