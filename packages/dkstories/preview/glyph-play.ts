import type { GlyphJson } from '../../dkglyph/src/json.ts';

/** How long a value glyph takes for its sweep min -> max -> min, and how long a states glyph stays in each state (the glyph model declares no frame rate). */
export const SWEEP_MS = 2000;
export const STATE_MS = 500;

/** The frame shown at rest: the middle value frame of a value glyph, else the first. */
export function restFrame(g: GlyphJson): number {
  if (g.kind === 'value' && g.valueMap) return g.valueMap[Math.round((g.valueMap.length - 1) / 2)]!;
  return 0;
}

/** What hover plays, by kind: a value glyph sweeps its frames min -> max -> min, a states glyph steps through every state; a static glyph does not play (empty). Frame indices and the time each shows. */
export function playback(g: GlyphJson): { frames: number[]; ms: number } {
  if (g.kind === 'value') {
    const up = g.valueMap ?? g.frames.map((_, i) => i);
    const frames = [...up, ...up.slice(1, -1).reverse()];
    return { frames, ms: Math.max(30, Math.min(150, SWEEP_MS / frames.length)) };
  }
  if (g.kind === 'states')
    return { frames: Array.from({ length: g.states?.length ?? g.frames.length }, (_, i) => i), ms: STATE_MS };
  return { frames: [], ms: 0 };
}
