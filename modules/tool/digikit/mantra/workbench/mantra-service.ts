import type { ServiceClient } from '@digi/module-ui';
import type { Mantra } from './gen/mantra_pb.js';

/** The client of the device's Mantra queries. */
export type MantraService = Omit<ServiceClient<typeof Mantra>, 'preview'>;
