import { placeOf } from '@digi/regression/runtime/glyph-screen.ts';

// The overlay of SHOT's controls page on the screen: the page draws the slot icon (`play/slot`, pages.c shot_controls_draw) with the slot number beside it, in the stock knob grid, as on
// the other devices. The wave page and the stock pages draw none, so finding the icon is how a test reads "the controls page is drawn".
/** The encoders SHOT's controls page binds (src/module.c dk_machine_page_bind), the stock SRC knob layout of every device: TUNE A, PLAY B, SMP D, START E, END H. */
export const ENCODER = { tune: 0, play: 1, smp: 3, start: 4, end: 7 } as const;
export const enc = (position: number) => `ENC ${'ABCDEFGH'[position]}`;

export interface Spot {
  x: number;
  y: number;
}

/** The screen position of the slot icon when the controls page is drawn. */
export function overlayAt(screen: boolean[][]): Spot | undefined {
  return placeOf(screen, 'play/slot', true);
}
