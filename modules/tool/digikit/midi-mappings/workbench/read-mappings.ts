import { readPages, type QueryOutcome } from '@digi/module-ui';
import type { Mapping } from './gen/midi_mappings_pb.js';
import type { MappingsService } from './midi-mappings-service';

/** All mappings of the device, in the order of their slots. */
export const readMappings = (service: MappingsService): Promise<QueryOutcome<Mapping[]>> =>
  readPages(async (first) => {
    const out = await service.list({ first });
    if (!out.ok) return out;
    return { ok: true, value: { items: out.value.mappings, next: out.value.next, revision: out.value.revision } };
  });
