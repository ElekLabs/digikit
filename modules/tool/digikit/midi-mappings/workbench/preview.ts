// The preview's answers to the mapping queries, with no device. `?mappings=empty` gives a device with none. The module has no
// settings of its own, so this file also gives the preview the (empty) schema it needs to load the module and open its page.
import { memoryQueryService, type MemoryQueryService } from '@digi/module-ui';
import { Mappings } from './gen/midi_mappings_pb.js';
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
  return memoryQueryService(Mappings, new SampleDevice(empty ? [] : sampleMappings).handlers);
}
