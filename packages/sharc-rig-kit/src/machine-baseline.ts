/** The shared machine conformance matrix, also read by the native quality runner. */
import { readFileSync } from 'node:fs';
import { parse } from 'smol-toml';

interface SampleRun {
  name: string;
  note: number;
  blocks: number;
  channels?: number;
  start?: number;
  end?: number;
  play?: number;
  /** where the loop begins and the length of its fade, for a machine that has them; a run that names them is left out for one that has not */
  loop?: number;
  xfd?: number;
  pitch_bound?: 'min' | 'max';
  /** the block from which the pitch word is `bend_to` */
  bend_at?: number;
  bend_to?: number;
}

interface MachineBaseline {
  limits: { notes: number[]; settle: number };
  corners: { notes: number[] };
  modulation: { notes: number[]; blocks: number; seed: number; step: number; square_note: number };
  long: { note: number; blocks: number };
  retrigger: { note: number; velocities: number[]; blocks: number; interval: number };
  poly: { notes: [number, number][]; blocks: number; second_voice_block: number; max_block: number; min_block: number };
  sample: { frames: number; source_rate: number; pitch: number; play_fwd: number; runs: SampleRun[] };
}

export const MACHINE_BASELINE = parse(
  readFileSync(new URL('./machine-baseline.toml', import.meta.url), 'utf8'),
) as unknown as MachineBaseline;
