/** What the sequencer shows for each step. */
import { inMask, stepState, type StepState } from '../steps';
import type { Pass } from './preview-passes';

export interface ShownStep {
  state: StepState;
  /** the trig as the user set it now */
  trig: boolean;
  /** true when the user added or removed the trig after the pass was made, so it counts from the next pass */
  changed: boolean;
}

/** The steps of the pass as it was made. With no pass, each trig of a track of `length` steps plays. */
export function shownSteps(pass: Pass | undefined, length: number, trigs: readonly boolean[]): ShownStep[] {
  return Array.from({ length: pass?.length ?? length }, (_, step) => {
    const trig = !!trigs[step];
    const made = pass ? !!pass.trigs[step] : trig;
    return { state: stepState(made, !pass || inMask(pass.mask, step)), trig, changed: made !== trig };
  });
}
