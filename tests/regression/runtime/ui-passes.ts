import type { TraceHit } from './pc-trace.ts';

/**
 * The UI passes of a recording, in instructions: what each one ran, and the gap from its start to the next one's. A hit labelled `pass` or `pop`
 * is the first or last instruction counted of a pass (on the same task), and `block` the entry of the DSP block interrupt. That interrupt's
 * handler is the firmware's and runs for about three times as long as a pass, so a pass that one landed in has no `instructions`. A pass that
 * two landed in ran for more than a block and counts whole.
 */
export function uiPasses(hits: readonly TraceHit[]): { instructions: number[]; gaps: number[] } {
  const blocks = hits.filter((hit) => hit.label === 'block').map((hit) => hit.icount);
  const passes = hits.flatMap((hit, i) => {
    if (hit.label !== 'pass') return [];
    const pop = hits.slice(i + 1).find((next) => next.label === 'pop' && next.task === hit.task);
    // after the last block of the recording, whether one landed is not known
    if (!pop || pop.icount > (blocks.at(-1) ?? 0)) return [];
    const landed = blocks.filter((at) => at > hit.icount && at < pop.icount).length;
    return [{ at: hit.icount, ran: pop.icount - hit.icount, landed }];
  });
  return {
    instructions: passes.filter((pass) => pass.landed !== 1).map((pass) => pass.ran),
    gaps: passes.slice(1).map((pass, i) => pass.at - passes[i]!.at),
  };
}
