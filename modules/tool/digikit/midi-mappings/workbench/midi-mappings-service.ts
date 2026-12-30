import type { ServiceClient } from '@digi/module-ui';
import type { Mappings } from './gen/midi_mappings_pb.js';

/** The client of the device's mapping queries. */
export type MappingsService = ServiceClient<typeof Mappings>;
