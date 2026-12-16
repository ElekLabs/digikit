import { found, glyphById, glyphSet } from '@digi/regression/runtime/glyph-screen.ts';

// The overlay of SHOT's controls page on the screen: the page draws its own glyphs into the stock knob grid, among them the slot glyph (`play/sample`, whose frame is the slot) of
// the SMP cell. The wave page and the stock pages draw none, so finding it is how a test reads "the controls page is drawn".
/** The encoders SHOT's controls page binds (src/module.c dk_machine_page_bind), the stock SRC knob layout of every device: TUNE A, PLAY B, SMP D, START E, END H. */
export const ENCODER = { tune: 0, play: 1, smp: 3, start: 4, end: 7 } as const;
export const enc = (position: number) => `ENC ${'ABCDEFGH'[position]}`;

export interface Spot {
  x: number;
  y: number;
}

/** The screen position of the slot glyph when the controls page is drawn. */
export function overlayAt(screen: boolean[][]): Spot | undefined {
  const hit = found(screen, glyphById(glyphSet(), 'play/sample'))[0];
  return hit && { x: hit.x, y: hit.y };
}
