// Sample mappings for the preview and the tests. The data is made up and is not what a device reports.
import { State } from './gen/midi_mappings_pb.js';
import type { SampleMapping } from './preview-device';

const knob = (slot: number, track: number, owner: string, name: string, number: number): SampleMapping => ({
  slot,
  track,
  owner,
  name,
  number,
  channel: 0,
  from: 0,
  to: 127,
});

export const sampleMappings: readonly SampleMapping[] = [
  knob(0, 0, 'Filter', 'Frequency', 74),
  knob(1, 0, 'Filter', 'Resonance', 75),
  knob(2, 0, 'Amp', 'Decay', 76),
  knob(3, 0, 'Amp', 'Volume', 7),
  { ...knob(4, 1, '', 'Unknown knob', 21), state: State.MODULE_NOT_LOADED },
  knob(5, 1, 'Filter', 'Env Depth', 11),
  knob(6, 16, 'Delay', 'Time', 82),
  { ...knob(7, 0, '', 'Unknown', 0), state: State.UNUSABLE },
];
