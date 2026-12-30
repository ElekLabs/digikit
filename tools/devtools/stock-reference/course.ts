// The course of the rig, asked from `dsp-motion`, the one owner of how a knob moves in the baseline.
import { execFileSync } from 'node:child_process';

export interface Course {
  blocks: number;
  turns: { ms: number; detents: number }[];
  /** The knob value to send in each millisecond, 0 to 127, or null when unchanged. */
  midi: (number | null)[];
}

export const rigCourse = (dspMotion: string): Course =>
  JSON.parse(execFileSync(dspMotion, ['--course'], { encoding: 'utf8', maxBuffer: 1 << 26 })) as Course;
