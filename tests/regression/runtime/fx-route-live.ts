import type { Device } from '@digi/test-support';
import { withPreparedFxSession, type PreparedFxSessionOptions } from './fx-session.ts';
import { SEND } from './fixtures.ts';
import { rootsOf } from './image-roots.ts';

const RT = rootsOf('rt-dynfx');
export const SENDONLY = 'test/dyn-fx-gain-sendonly';
export const SEND3 = `${SEND}-3`;

export interface RouteFxSessionOptions extends Omit<PreparedFxSessionOptions, 'image'> {
  image: 'routes' | 'track' | 'track-base';
  /** The inventory of every card, in file order (`modules/m0.dkm` is the first): the test names the modules it loads, machines included. */
  modules: string[];
}

/** Exact legacy image, inventory and startup-write policy for each route family. */
export function withRouteFxSession(device: Device, scope: string, config: RouteFxSessionOptions) {
  const { modules: inventory, ...rest } = config;
  return withPreparedFxSession(device, scope, {
    ...rest,
    image: {
      name: config.image,
      modules: [...RT, ...(config.image === 'routes' ? ['core/ui'] : [])],
      inventory,
      symbols: [
        'DKRT_BOOT',
        'fx.rows',
        '_dl_area',
        ...(config.image === 'track' || config.image === 'track-base' ? ['rows_info'] : []),
        ...(config.image === 'routes' ? ['DKRT_HOST_DIR'] : []),
      ],
      policy: 'fx-routes',
    },
  });
}
