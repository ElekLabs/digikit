// The preview's answers to the shortcut queries, with no device. `?keys=dt2`, `dn2` or `st` in the address picks the instrument
// (dn2 without it); `?shortcuts=empty` gives one with no shortcuts. The module has no settings of its own, so this file also gives
// the preview the (empty) schema it needs to load the module and open its page.
import { memoryQueryService, type MemoryQueryService } from '@digi/module-ui';
import { Shortcuts } from './gen/shortcuts_pb.js';
import { instruments } from './preview-data';
import { SampleDevice } from './preview-device';

export const schema = {
  module: 'digikit/shortcut-manager',
  name: 'Shortcut Manager',
  version: 1,
  settings: [],
} as const;

export default function previewQueries(): MemoryQueryService {
  const address = new URLSearchParams(location.search);
  const name = address.get('keys') ?? '';
  const instrument = Object.hasOwn(instruments, name) ? instruments[name as keyof typeof instruments] : instruments.dn2;
  const device = new SampleDevice(instrument, address.get('shortcuts') === 'empty' ? [] : instrument.actions);
  return memoryQueryService(Shortcuts, device.handlers);
}
