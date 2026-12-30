// Sample mappings for the preview and the tests. The data is made up and is not what a device reports.
import { State } from './gen/midi_mappings_pb.js';
import type { SampleMapping } from './preview-device';

const knob = (slot: number, track: number, name: string, number: number): SampleMapping => ({
  slot,
  track,
  name,
  number,
  channel: 0,
  from: 0,
  to: 127,
});

export const sampleMappings: readonly SampleMapping[] = [
  knob(0, 0, 'FILTER FREQUENCY', 74),
  knob(1, 0, 'FILTER RESONANCE', 75),
  knob(2, 0, 'AMP DECAY', 76),
  knob(3, 0, 'AMP VOLUME', 7),
  { ...knob(4, 1, 'UNKNOWN KNOB', 21), state: State.MODULE_NOT_LOADED },
  knob(5, 1, 'FILTER ENV DEPTH', 11),
  knob(6, 16, 'DELAY TIME', 82),
  { ...knob(7, 0, 'UNKNOWN', 0), state: State.UNUSABLE },
];
