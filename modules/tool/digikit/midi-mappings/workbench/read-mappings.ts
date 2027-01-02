import { readPages, type QueryOutcome } from '@digi/module-ui';
import type { Mapping } from './gen/midi_mappings_pb.js';
import { fxTrackOf } from './mapping-text';
import type { MappingsService } from './midi-mappings-service';

export interface MappingList {
  /** In the order of their slots. */
  mappings: Mapping[];
  fxTrack: number;
}

/** All mappings of the device, and which track is its FX track. */
export async function readMappings(service: MappingsService): Promise<QueryOutcome<MappingList>> {
  let fxTrack = 0;
  const all = await readPages(async (first) => {
    const out = await service.list({ first });
    if (!out.ok) return out;
    fxTrack = fxTrackOf(out.value);
    return { ok: true, value: { items: out.value.mappings, next: out.value.next, revision: out.value.revision } };
  });
  return all.ok ? { ok: true, value: { mappings: all.value, fxTrack } } : all;
}
