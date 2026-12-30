// The preview's answers to the mapping queries, with no device. `?mappings=empty` gives a device with none. The module has no
// settings of its own, so this file also gives the preview the (empty) schema it needs to load the module and open its page.
import { memoryQueryService, type MemoryQueryService } from '@digi/module-ui';
import { Mappings, Stage } from './gen/midi_mappings_pb.js';
import { sampleMappings } from './preview-data';
import { SampleDevice } from './preview-device';

export const schema = {
  module: 'digikit/midi-mappings',
  name: 'MIDI Mappings',
  version: 1,
  settings: [],
} as const;

export default function previewQueries(): MemoryQueryService {
  const empty = new URLSearchParams(location.search).get('mappings') === 'empty';
  const device = new SampleDevice(empty ? [] : sampleMappings);
  // between two knobs of LEARN: the page shows its step and the result of the last control
  if (!empty) device.learn = { ...device.learn, stage: Stage.KNOB, saved: true, number: 74, name: 'FILTER FREQUENCY' };
  return memoryQueryService(Mappings, device.handlers);
}
