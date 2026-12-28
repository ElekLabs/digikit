import type { ServiceClient } from '@digi/module-ui';
import type { Shortcuts } from './gen/shortcuts_pb.js';

/** The client of the device's shortcut queries. */
export type ShortcutsService = ServiceClient<typeof Shortcuts>;
